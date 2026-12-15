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


/// Longest issue-draft URL the app will hand to the browser. Windows shell/browser launching
/// fails for URLs of about 2 000+ characters, and every Cyrillic letter costs 6 characters once
/// percent-encoded, so the previous 1 000-character description produced links of ~7 700 characters
/// that never opened. The full text stays available via the clipboard button and the JSON file.
pub const MAX_ISSUE_URL_LEN: usize = 2_000;

const ISSUE_TRUNCATION_MARK: &str = "… (полный текст в приложенном JSON)";

/// Compact issue body used inside the URL.
fn compact_issue_body(report: &DiagnosticReport, description: &str, truncated: bool) -> String {
    let description = if description.trim().is_empty() {
        "Описание не добавлено, подробности в приложенном JSON.".to_owned()
    } else if truncated {
        format!("{}{}", description.trim_end(), ISSUE_TRUNCATION_MARK)
    } else {
        description.trim_end().to_owned()
    };
    format!(
        "## Описание\n{}\n\n## Среда\n{} | {} {} | {} | {} | {} с\n\nПриложите diagnostic-*.json.",
        description,
        report.app_version,
        report.operating_system,
        report.architecture,
        report.build_profile,
        report.graphics_backend,
        report.uptime_seconds,
    )
}

/// Full issue text (no length limit) for pasting into the issue form.
pub fn github_issue_full_text(report: &DiagnosticReport) -> String {
    format!(
        "## Описание проблемы\n{}\n\n## Среда\n- Версия: {}\n- ОС: {}\n- Архитектура: {}\n- Тип сборки: {}\n- Графический backend: {}\n- Время работы: {} сек.\n\n## Диагностический файл\nПриложите сохранённый файл `diagnostic-*.json` к этому обращению.\n\n---\nСоздано из Dynamic Island RU → Диагностика.",
        if report.user_description.trim().is_empty() { "Пользователь не добавил описание." } else { report.user_description.trim() },
        report.app_version,
        report.operating_system,
        report.architecture,
        report.build_profile,
        report.graphics_backend,
        report.uptime_seconds,
    )
}

/// Build a GitHub issue draft URL that is guaranteed to stay within [`MAX_ISSUE_URL_LEN`]:
/// the description is shortened (never the metadata) until the encoded URL fits.
pub fn github_issue_draft_url(report: &DiagnosticReport) -> String {
    let title = format!("Ошибка Dynamic Island RU {}", report.app_version);
    let prefix = format!(
        "https://github.com/{}/issues/new?title={}&body=",
        crate::GITHUB_REPO,
        encode_query_component(&title),
    );
    let description: Vec<char> = report.user_description.trim().chars().collect();
    let build = |count: usize| -> String {
        let text: String = description[..count].iter().collect();
        let body = compact_issue_body(report, &text, count < description.len());
        format!("{prefix}{}", encode_query_component(&body))
    };

    let full = build(description.len());
    if full.len() <= MAX_ISSUE_URL_LEN {
        return full;
    }
    // The URL grows monotonically with the number of kept characters: binary search the longest fit.
    let (mut low, mut high) = (0usize, description.len());
    while low < high {
        let middle = (low + high + 1) / 2;
        if build(middle).len() <= MAX_ISSUE_URL_LEN {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    build(low)
}

fn encode_query_component(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            use std::fmt::Write;
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

#[cfg(test)]
mod issue_url_tests {
    use super::*;

    #[test]
    fn github_issue_draft_url_contains_encoded_report_metadata_and_no_unescaped_text() {
        let report = DiagnosticReport::create(
            "0.8.0-dev.1",
            Duration::from_secs(42),
            "DX12",
            "Не открывается остров: пробелы & символы / кириллица",
        );
        let url = github_issue_draft_url(&report);
        assert!(url.starts_with("https://github.com/Dem1seRem1se/DinamicIslandRU/issues/new?title="));
        assert!(url.contains("%D0%9E%D1%88%D0%B8%D0%B1%D0%BA%D0%B0"));
        assert!(url.contains("%26"));
        assert!(!url.contains("пробелы"));
        assert!(url.contains("diagnostic-"));
        assert!(url.is_ascii());
    }

    #[test]
    fn github_issue_draft_url_always_fits_the_browser_limit() {
        for description in [
            String::new(),
            "коротко".to_owned(),
            "я".repeat(4_000),
            "x".repeat(4_000),
            "Ошибка & «кавычки» \n перенос строки ".repeat(120),
        ] {
            let report = DiagnosticReport::create("0.8.0-dev.1", Duration::from_secs(90), "DX12", &description);
            let url = github_issue_draft_url(&report);
            assert!(url.len() <= MAX_ISSUE_URL_LEN, "{} > {}", url.len(), MAX_ISSUE_URL_LEN);
            assert!(url.is_ascii());
            assert!(!url.contains(' ') && !url.contains('\n'));
        }
    }

    #[test]
    fn short_description_is_kept_whole_and_long_one_is_marked_as_truncated() {
        let short = DiagnosticReport::create("0.8.0-dev.1", Duration::ZERO, "DX12", "Приложение зависает");
        let short_url = github_issue_draft_url(&short);
        assert!(short_url.contains(&encode_query_component("Приложение зависает")));
        assert!(!short_url.contains(&encode_query_component("полный текст")));

        let long = DiagnosticReport::create("0.8.0-dev.1", Duration::ZERO, "DX12", &"я".repeat(2_000));
        let long_url = github_issue_draft_url(&long);
        assert!(long_url.contains(&encode_query_component("полный текст в приложенном JSON")));
        assert!(long_url.len() > MAX_ISSUE_URL_LEN - 120, "description should use the available room");
    }

    #[test]
    fn empty_description_has_a_placeholder_and_full_text_is_not_limited() {
        let empty = DiagnosticReport::create("0.8.0-dev.1", Duration::ZERO, "DX12", "  ");
        assert!(github_issue_draft_url(&empty).contains(&encode_query_component("Описание не добавлено")));

        let long = DiagnosticReport::create("0.8.0-dev.1", Duration::ZERO, "DX12", &"я".repeat(3_500));
        assert!(github_issue_full_text(&long).contains(&"я".repeat(3_500)));
    }
}
