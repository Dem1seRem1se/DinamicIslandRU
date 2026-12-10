//! Windows GPU utilization sampling through the language-neutral GPU Engine
//! performance counters. The reported value is the busiest physical engine,
//! with per-process samples combined so parallel processes are not omitted.

use std::collections::HashMap;

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct EngineKey {
    adapter_luid: String,
    physical_engine: String,
    engine_index: String,
    engine_type: String,
}

fn engine_key_from_path(path: &str) -> Option<EngineKey> {
    let instance_start = path.find('(')? + 1;
    let instance_end = path[instance_start..].find(')')? + instance_start;
    let instance = &path[instance_start..instance_end];

    let luid_start = instance.find("luid_")?;
    let physical_start = instance.find("_phys_")?;
    if physical_start <= luid_start {
        return None;
    }
    let adapter_luid = instance[luid_start..physical_start].to_owned();

    fn field<'a>(value: &'a str, marker: &str) -> Option<&'a str> {
        let start = value.find(marker)? + marker.len();
        let tail = &value[start..];
        let end = tail.find('_').unwrap_or(tail.len());
        (end > 0).then_some(&tail[..end])
    }

    Some(EngineKey {
        adapter_luid,
        physical_engine: field(instance, "_phys_")?.to_owned(),
        engine_index: field(instance, "_eng_")?.to_owned(),
        engine_type: field(instance, "_engtype_")?.to_owned(),
    })
}

fn aggregate_engine_samples<I>(samples: I) -> Option<f32>
where
    I: IntoIterator<Item = (EngineKey, f64)>,
{
    let mut totals: HashMap<EngineKey, f64> = HashMap::new();
    for (key, value) in samples {
        if value.is_finite() && value >= 0.0 {
            *totals.entry(key).or_default() += value;
        }
    }

    totals
        .values()
        .copied()
        .map(|value| value.clamp(0.0, 100.0) as f32)
        .reduce(f32::max)
}

#[cfg(windows)]
mod platform {
    use super::{aggregate_engine_samples, engine_key_from_path, EngineKey};
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::ptr::{null, null_mut};

    type PdhQuery = *mut c_void;
    type PdhCounter = *mut c_void;

    const PDH_MORE_DATA: u32 = 0x8000_07D2;
    const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
    const PDH_CSTATUS_VALID_DATA: u32 = 0;
    const PDH_CSTATUS_NEW_DATA: u32 = 1;
    const GPU_ENGINE_COUNTER: &str = r"\GPU Engine(*)\Utilization Percentage";

    #[repr(C)]
    struct PdhCounterInfoW {
        length: u32,
        counter_type: u32,
        version: u32,
        status: u32,
        scale: i32,
        default_scale: i32,
        user_data: usize,
        query_user_data: usize,
        full_path: *mut u16,
    }

    #[repr(C)]
    union PdhFormattedValueUnion {
        long_value: i32,
        double_value: f64,
        large_value: i64,
        ansi_string: *const i8,
        wide_string: *const u16,
    }

    #[repr(C)]
    struct PdhFormattedCounterValue {
        status: u32,
        value: PdhFormattedValueUnion,
    }

    #[link(name = "pdh")]
    unsafe extern "system" {
        fn PdhOpenQueryW(data_source: *const u16, user_data: usize, query: *mut PdhQuery) -> u32;
        fn PdhCloseQuery(query: PdhQuery) -> u32;
        fn PdhAddEnglishCounterW(query: PdhQuery, path: *const u16, user_data: usize, counter: *mut PdhCounter) -> u32;
        fn PdhGetCounterInfoW(counter: PdhCounter, explain: u8, buffer_size: *mut u32, info: *mut PdhCounterInfoW) -> u32;
        fn PdhExpandWildCardPathW(data_source: *const u16, wildcard_path: *const u16, paths: *mut u16, path_chars: *mut u32, flags: u32) -> u32;
        fn PdhRemoveCounter(counter: PdhCounter) -> u32;
        fn PdhAddCounterW(query: PdhQuery, path: *const u16, user_data: usize, counter: *mut PdhCounter) -> u32;
        fn PdhCollectQueryData(query: PdhQuery) -> u32;
        fn PdhGetFormattedCounterValue(counter: PdhCounter, format: u32, counter_type: *mut u32, value: *mut PdhFormattedCounterValue) -> u32;
    }

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe fn wide_string(pointer: *const u16) -> Option<String> {
        if pointer.is_null() {
            return None;
        }
        let mut length = 0usize;
        while unsafe { *pointer.add(length) } != 0 {
            length += 1;
            if length > 32_768 {
                return None;
            }
        }
        let characters = unsafe { std::slice::from_raw_parts(pointer, length) };
        Some(String::from_utf16_lossy(characters))
    }

    pub struct GpuMonitor {
        query: PdhQuery,
        counters: Vec<(PdhCounter, EngineKey)>,
    }

    impl GpuMonitor {
        pub fn new() -> Option<Self> {
            unsafe {
                let mut query = null_mut();
                if PdhOpenQueryW(null(), 0, &mut query) != 0 || query.is_null() {
                    return None;
                }
                let mut monitor = Self { query, counters: Vec::new() };

                // PdhAddEnglishCounterW localizes the object/counter names while
                // preserving a language-neutral path for Windows installations.
                let wildcard = wide(GPU_ENGINE_COUNTER);
                let mut wildcard_counter = null_mut();
                if PdhAddEnglishCounterW(query, wildcard.as_ptr(), 0, &mut wildcard_counter) != 0 {
                    return None;
                }

                let mut info_size = 0u32;
                let info_status = PdhGetCounterInfoW(wildcard_counter, 0, &mut info_size, null_mut());
                if info_status != PDH_MORE_DATA || info_size < size_of::<PdhCounterInfoW>() as u32 {
                    let _ = PdhRemoveCounter(wildcard_counter);
                    return None;
                }

                // usize-backed storage guarantees alignment for PDH_COUNTER_INFO.
                let words = (info_size as usize).div_ceil(size_of::<usize>());
                let mut info_storage = vec![0usize; words];
                let info = info_storage.as_mut_ptr() as *mut PdhCounterInfoW;
                if PdhGetCounterInfoW(wildcard_counter, 0, &mut info_size, info) != 0 {
                    let _ = PdhRemoveCounter(wildcard_counter);
                    return None;
                }
                let localized_path = wide_string((*info).full_path)?;
                let _ = PdhRemoveCounter(wildcard_counter);

                let wildcard_path = wide(&localized_path);
                let mut path_chars = 0u32;
                let expand_status = PdhExpandWildCardPathW(null(), wildcard_path.as_ptr(), null_mut(), &mut path_chars, 0);
                if expand_status != PDH_MORE_DATA || path_chars == 0 {
                    return None;
                }
                let mut expanded_paths = vec![0u16; path_chars as usize];
                if PdhExpandWildCardPathW(null(), wildcard_path.as_ptr(), expanded_paths.as_mut_ptr(), &mut path_chars, 0) != 0 {
                    return None;
                }

                let mut offset = 0usize;
                while offset < expanded_paths.len() && expanded_paths[offset] != 0 {
                    let Some(relative_end) = expanded_paths[offset..]
                        .iter()
                        .position(|character| *character == 0) else {
                            break;
                        };
                    let end = offset + relative_end;
                    let path = String::from_utf16_lossy(&expanded_paths[offset..end]);
                    if let Some(key) = engine_key_from_path(&path) {
                        let encoded_path = wide(&path);
                        let mut counter = null_mut();
                        if PdhAddCounterW(query, encoded_path.as_ptr(), 0, &mut counter) == 0 && !counter.is_null() {
                            monitor.counters.push((counter, key));
                        }
                    }
                    offset = end + 1;
                }

                if monitor.counters.is_empty() || PdhCollectQueryData(query) != 0 {
                    return None;
                }
                Some(monitor)
            }
        }

        pub fn sample(&mut self) -> Option<f32> {
            unsafe {
                if PdhCollectQueryData(self.query) != 0 {
                    return None;
                }
                let mut samples = Vec::with_capacity(self.counters.len());
                for (counter, key) in &self.counters {
                    let mut counter_type = 0u32;
                    let mut value = PdhFormattedCounterValue {
                        status: u32::MAX,
                        value: PdhFormattedValueUnion { double_value: 0.0 },
                    };
                    if PdhGetFormattedCounterValue(*counter, PDH_FMT_DOUBLE, &mut counter_type, &mut value) != 0 {
                        continue;
                    }
                    if value.status != PDH_CSTATUS_VALID_DATA && value.status != PDH_CSTATUS_NEW_DATA {
                        continue;
                    }
                    let utilization = value.value.double_value;
                    samples.push((key.clone(), utilization));
                }
                aggregate_engine_samples(samples)
            }
        }
    }

    impl Drop for GpuMonitor {
        fn drop(&mut self) {
            if !self.query.is_null() {
                unsafe { let _ = PdhCloseQuery(self.query); }
                self.query = null_mut();
            }
        }
    }
}

#[cfg(windows)]
pub use platform::GpuMonitor;

#[cfg(not(windows))]
pub struct GpuMonitor;

#[cfg(not(windows))]
impl GpuMonitor {
    pub fn new() -> Option<Self> { None }
    pub fn sample(&mut self) -> Option<f32> { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(engine: &str) -> EngineKey {
        EngineKey {
            adapter_luid: "luid_0x00000000_0x00001234".to_owned(),
            physical_engine: "0".to_owned(),
            engine_index: engine.to_owned(),
            engine_type: "3D".to_owned(),
        }
    }

    #[test]
    fn parses_windows_gpu_engine_counter_instances() {
        let path = r"\GPU Engine(pid_1234_luid_0x00000000_0x00001234_phys_0_eng_2_engtype_3D)\Utilization Percentage";
        let parsed = engine_key_from_path(path).unwrap();
        assert_eq!(parsed.adapter_luid, "luid_0x00000000_0x00001234");
        assert_eq!(parsed.physical_engine, "0");
        assert_eq!(parsed.engine_index, "2");
        assert_eq!(parsed.engine_type, "3D");
    }

    #[test]
    fn combines_process_samples_for_each_physical_engine_and_clamps_to_percent() {
        let value = aggregate_engine_samples([
            (key("0"), 31.0),
            (key("0"), 27.0),
            (key("1"), 45.0),
            (EngineKey { physical_engine: "1".to_owned(), ..key("0") }, 82.0),
        ]);
        assert_eq!(value, Some(82.0));
    }

    #[test]
    fn ignores_invalid_samples_and_returns_none_when_no_gpu_data_exists() {
        assert_eq!(aggregate_engine_samples(Vec::new()), None);
        assert_eq!(aggregate_engine_samples([(key("0"), f64::NAN), (key("1"), -5.0)]), None);
    }
}
