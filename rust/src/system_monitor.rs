//! Lightweight background sampling for CPU, memory, temperature sensors and network throughput.
//! The UI reads immutable snapshots; system polling never blocks the rendering thread.

use std::{
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use sysinfo::{Components, Networks, System};
use crate::gpu_monitor::GpuMonitor;

#[derive(Clone, Debug, Default)]
pub struct SystemSnapshot {
    pub cpu_usage_percent: Option<f32>,
    pub gpu_usage_percent: Option<f32>,
    pub gpu_temperature_c: Option<f32>,
    pub used_memory_bytes: u64,
    pub total_memory_bytes: u64,
    pub max_sensor_temperature_c: Option<f32>,
    pub network_interfaces: usize,
    pub internet_connected: Option<bool>,
    pub download_bytes_per_sec: u64,
    pub upload_bytes_per_sec: u64,
}

pub fn start_system_monitor() -> Arc<Mutex<SystemSnapshot>> {
    let shared = Arc::new(Mutex::new(SystemSnapshot::default()));
    let output = Arc::clone(&shared);

    thread::spawn(move || {
        let mut system = System::new();
        let mut networks = Networks::new_with_refreshed_list();
        let mut components = Components::new_with_refreshed_list();
        let mut gpu_monitor = GpuMonitor::new();
        let mut last_gpu_refresh = std::time::Instant::now();
        let mut gpu_temperature_c = None;
        let mut last_gpu_temperature_refresh = std::time::Instant::now() - Duration::from_secs(30);

        // CPU and network rates are calculated from differences between samples.
        thread::sleep(Duration::from_secs(1));
        let mut last_network_sample = std::time::Instant::now();
        loop {
            system.refresh_cpu_usage();
            system.refresh_memory();

            networks.refresh(true);
            let network_sample_time = std::time::Instant::now();
            let elapsed_seconds = network_sample_time
                .duration_since(last_network_sample)
                .as_secs_f64()
                .max(0.1);
            let download_bytes_per_sec = (networks
                .iter()
                .map(|(_, data)| data.received())
                .sum::<u64>() as f64 / elapsed_seconds).round() as u64;
            let upload_bytes_per_sec = (networks
                .iter()
                .map(|(_, data)| data.transmitted())
                .sum::<u64>() as f64 / elapsed_seconds).round() as u64;
            last_network_sample = network_sample_time;

            components.refresh(true);
            let max_sensor_temperature_c = components
                .iter()
                .filter_map(|component| component.temperature())
                .filter(|value| value.is_finite())
                .reduce(f32::max);

            let cpu_usage = system.global_cpu_usage();
            // Re-enumerate GPU Engine instances periodically so games and other
            // processes started after Dynamic Island RU are included in telemetry.
            if last_gpu_refresh.elapsed() >= Duration::from_secs(30) {
                gpu_monitor = GpuMonitor::new();
                last_gpu_refresh = std::time::Instant::now();
            }
            let gpu_usage_percent = gpu_monitor.as_mut().and_then(GpuMonitor::sample);
            // Windows has no universal GPU-temperature API. Read optional sensor data
            // from LibreHardwareMonitor/OpenHardwareMonitor and otherwise report unavailable.
            if last_gpu_temperature_refresh.elapsed() >= Duration::from_secs(30) {
                gpu_temperature_c = read_gpu_temperature_c();
                last_gpu_temperature_refresh = std::time::Instant::now();
            }
            let snapshot = SystemSnapshot {
                cpu_usage_percent: cpu_usage.is_finite().then_some(cpu_usage.clamp(0.0, 100.0)),
                gpu_usage_percent,
                gpu_temperature_c,
                used_memory_bytes: system.used_memory(),
                total_memory_bytes: system.total_memory(),
                max_sensor_temperature_c,
                network_interfaces: networks.len(),
                internet_connected: internet_connected(),
                download_bytes_per_sec,
                upload_bytes_per_sec,
            };

            if let Ok(mut current) = output.lock() {
                *current = snapshot;
            }
            thread::sleep(Duration::from_secs(2));
        }
    });

    shared
}

#[cfg(windows)]
fn read_gpu_temperature_c() -> Option<f32> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const SCRIPT: &str = r#"
$values = foreach ($namespace in @('root/LibreHardwareMonitor', 'root/OpenHardwareMonitor')) {
    try {
        Get-CimInstance -Namespace $namespace -ClassName Sensor -ErrorAction Stop |
            Where-Object { $_.SensorType -eq 'Temperature' -and (($_.Identifier -match '/gpu') -or ($_.Name -match 'GPU')) } |
            ForEach-Object { [double]$_.Value }
    } catch { }
}
if ($values) { [Console]::Write([string]([math]::Round(($values | Measure-Object -Maximum).Maximum, 1))) }
"#;
    let output = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", SCRIPT])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !output.status.success() { return None; }
    let value = String::from_utf8_lossy(&output.stdout).trim().parse::<f32>().ok()?;
    (value.is_finite() && (0.0..=150.0).contains(&value)).then_some(value)
}

#[cfg(not(windows))]
fn read_gpu_temperature_c() -> Option<f32> { None }

#[cfg(windows)]
fn internet_connected() -> Option<bool> {
    #[link(name = "wininet")]
    unsafe extern "system" {
        #[link_name = "InternetGetConnectedState"]
        fn internet_get_connected_state(flags: *mut u32, reserved: u32) -> i32;
    }
    let mut flags = 0u32;
    Some(unsafe { internet_get_connected_state(&mut flags, 0) != 0 })
}

#[cfg(not(windows))]
fn internet_connected() -> Option<bool> { None }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_snapshot_does_not_invent_sensor_values() {
        let snapshot = SystemSnapshot::default();
        assert_eq!(snapshot.cpu_usage_percent, None);
        assert_eq!(snapshot.gpu_usage_percent, None);
        assert_eq!(snapshot.gpu_temperature_c, None);
        assert_eq!(snapshot.max_sensor_temperature_c, None);
        assert_eq!(snapshot.network_interfaces, 0);
        assert_eq!(snapshot.internet_connected, None);
        assert_eq!(snapshot.total_memory_bytes, 0);
    }
}
