use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const REPORT_SCHEMA_VERSION: u32 = 1;
pub const MAX_DESCRIPTION_CHARS: usize = 4_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticReport {
    pub schema_version: u32,
    pub created_at_utc: String,
    pub app_version: String,
    pub operating_system: String,
    pub architecture: String,
    pub build_profile: String,
    pub uptime_seconds: u64,
    pub graphics_backend: String,
    pub user_description: String,
}

impl DiagnosticReport {
    pub fn create(
        app_version: &str,
        uptime: Duration,
        graphics_backend: &str,
        user_description: &str,
    ) -> Self {
        Self {
            schema_version: REPORT_SCHEMA_VERSION,
            created_at_utc: chrono::Utc::now().to_rfc3339(),
            app_version: app_version.to_owned(),
            operating_system: std::env::consts::OS.to_owned(),
            architecture: std::env::consts::ARCH.to_owned(),
            build_profile: if cfg!(debug_assertions) { "debug" } else { "release" }.to_owned(),
            uptime_seconds: uptime.as_secs(),
            graphics_backend: graphics_backend.split(" · ").next().unwrap_or(graphics_backend).trim().chars().take(32).collect(),
            user_description: user_description.chars().take(MAX_DESCRIPTION_CHARS).collect(),
        }
    }

    pub fn preview_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self)
            .map_err(|error| format!("Не удалось подготовить предпросмотр отчёта: {error}"))
    }

    pub fn save_local(&self, reports_dir: &Path) -> Result<PathBuf, String> {
        fs::create_dir_all(reports_dir)
            .map_err(|error| format!("Не удалось создать каталог отчётов: {error}"))?;

        let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S-%f");
        let file_name = format!("diagnostic-{stamp}.json");
        let destination = reports_dir.join(file_name);
        let mut temporary_name = destination.file_name().unwrap_or_default().to_os_string();
        temporary_name.push(".tmp");
        let temporary = destination.with_file_name(temporary_name);

        let bytes = serde_json::to_vec_pretty(self)
            .map_err(|error| format!("Не удалось сериализовать отчёт: {error}"))?;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|error| format!("Не удалось создать временный отчёт: {error}"))?;
        use std::io::Write;
        if let Err(error) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
            let _ = fs::remove_file(&temporary);
            return Err(format!("Не удалось записать отчёт: {error}"));
        }
        drop(file);

        if let Err(error) = fs::rename(&temporary, &destination) {
            let _ = fs::remove_file(&temporary);
            return Err(format!("Не удалось сохранить отчёт: {error}"));
        }
        Ok(destination)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_contains_only_allowlisted_diagnostic_fields() {
        let report = DiagnosticReport::create(
            "0.8.0-dev.1",
            Duration::from_secs(123),
            "DX12 · test adapter",
            "Приложение зависает",
        );
        let json = report.preview_json().unwrap();
        assert!(json.contains("Приложение зависает"));
        assert!(json.contains("operating_system"));
        assert!(!json.contains("tasks"));
        assert!(!json.contains("notes"));
        assert!(!json.contains("APPDATA"));
        assert!(!json.contains("github_token"));
        assert_eq!(report.uptime_seconds, 123);
        assert_eq!(report.graphics_backend, "DX12");
        assert!(!json.contains("test adapter"));
    }

    #[test]
    fn report_description_is_bounded() {
        let long = "x".repeat(MAX_DESCRIPTION_CHARS + 100);
        let report = DiagnosticReport::create("test", Duration::ZERO, "test", &long);
        assert_eq!(report.user_description.chars().count(), MAX_DESCRIPTION_CHARS);
    }

    #[test]
    fn report_is_saved_as_local_json() {
        let dir = std::env::temp_dir().join(format!(
            "dynamic-island-diagnostics-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        let report = DiagnosticReport::create("test", Duration::ZERO, "test", "описание");
        let saved = report.save_local(&dir).unwrap();
        assert!(saved.starts_with(&dir));
        let loaded: DiagnosticReport = serde_json::from_slice(&fs::read(&saved).unwrap()).unwrap();
        assert_eq!(loaded, report);
        let _ = fs::remove_dir_all(dir);
    }
}
