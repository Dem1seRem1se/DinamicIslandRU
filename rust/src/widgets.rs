use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BuiltinWidget {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub preview_value: &'static str,
    pub accent: [u8; 3],
    pub width_weight: f32,
}

pub const WIDGET_CONFIG_SCHEMA_VERSION: u32 = 2;
pub fn current_schema_version() -> u32 { WIDGET_CONFIG_SCHEMA_VERSION }

pub const BUILTIN_WIDGETS: [BuiltinWidget; 3] = [
    BuiltinWidget { id: "tasks", title: "Задачи", description: "Следующая задача и прогресс выполнения",
        preview_value: "Следующая задача", accent: [255, 156, 92], width_weight: 1.0 },
    BuiltinWidget { id: "music", title: "Музыка", description: "Активный трек и управление воспроизведением",
        preview_value: "Сейчас играет", accent: [98, 176, 255], width_weight: 1.5 },
    BuiltinWidget { id: "focus", title: "Фокус", description: "Таймер концентрации и управление сессией",
        preview_value: "25:00", accent: [170, 140, 255], width_weight: 1.2 },
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct WidgetSettings {
    pub show_title: bool,
    pub show_details: bool,
}
impl Default for WidgetSettings {
    fn default() -> Self { Self { show_title: true, show_details: true } }
}

pub fn default_widget_ids() -> Vec<String> {
    BUILTIN_WIDGETS.iter().map(|widget| widget.id.to_owned()).collect()
}
pub fn default_widget_settings() -> BTreeMap<String, WidgetSettings> {
    BUILTIN_WIDGETS.iter().map(|widget| (widget.id.to_owned(), WidgetSettings::default())).collect()
}
pub fn widget_definition(id: &str) -> Option<&'static BuiltinWidget> {
    BUILTIN_WIDGETS.iter().find(|widget| widget.id == id)
}
fn canonical_widget_id(value: &str) -> Option<&'static str> {
    match value {
        "tasks" | "Задачи" => Some("tasks"),
        "music" | "Музыка" => Some("music"),
        "focus" | "Фокус" => Some("focus"),
        _ => None,
    }
}
fn normalize_ids(values: &mut Vec<String>) {
    let mut normalized: Vec<String> = Vec::with_capacity(values.len());
    for value in values.iter() {
        if let Some(id) = canonical_widget_id(value) {
            if !normalized.iter().any(|existing| existing.as_str() == id) { normalized.push(id.to_owned()); }
        }
    }
    *values = normalized;
}
pub fn normalize_config(
    schema_version: &mut u32,
    active: &mut Vec<String>,
    globally_hidden: &mut Vec<String>,
    compact_hidden: &mut Vec<String>,
    full_hidden: &mut Vec<String>,
    options: &mut BTreeMap<String, WidgetSettings>,
) {
    normalize_ids(active);
    normalize_ids(globally_hidden);
    normalize_ids(compact_hidden);
    normalize_ids(full_hidden);
    let active_ids: std::collections::BTreeSet<&str> = active.iter().map(String::as_str).collect();
    globally_hidden.retain(|id| !active_ids.contains(id.as_str()));
    compact_hidden.retain(|id| active_ids.contains(id.as_str()));
    full_hidden.retain(|id| active_ids.contains(id.as_str()));
    options.retain(|id, _| widget_definition(id.as_str()).is_some());
    for widget in BUILTIN_WIDGETS { options.entry(widget.id.to_owned()).or_default(); }
    *schema_version = WIDGET_CONFIG_SCHEMA_VERSION;
}
pub fn visible_widget_ids(active: &[String], globally_hidden: &[String], mode_hidden: &[String]) -> Vec<String> {
    active.iter()
        .filter(|id| widget_definition(id.as_str()).is_some())
        .filter(|id| !globally_hidden.iter().any(|hidden| hidden.as_str() == (*id).as_str())
            && !mode_hidden.iter().any(|hidden| hidden.as_str() == (*id).as_str()))
        .cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registry_has_unique_stable_ids_and_complete_metadata() {
        let mut ids = std::collections::BTreeSet::new();
        for widget in BUILTIN_WIDGETS {
            assert!(ids.insert(widget.id));
            assert!(!widget.title.is_empty() && !widget.description.is_empty());
            assert!(widget.width_weight.is_finite() && widget.width_weight > 0.0);
        }
        assert_eq!(ids.len(), BUILTIN_WIDGETS.len());
    }
    #[test]
    fn legacy_russian_names_migrate_to_stable_ids_and_current_schema() {
        let mut version = 1;
        let mut active = vec!["Задачи".to_owned(), "Музыка".to_owned(), "Фокус".to_owned()];
        let mut hidden = Vec::new();
        let mut compact_hidden = Vec::new();
        let mut full_hidden = Vec::new();
        let mut options = BTreeMap::new();
        normalize_config(&mut version, &mut active, &mut hidden, &mut compact_hidden, &mut full_hidden, &mut options);
        assert_eq!(version, WIDGET_CONFIG_SCHEMA_VERSION);
        assert_eq!(active, vec!["tasks".to_owned(), "music".to_owned(), "focus".to_owned()]);
        assert_eq!(options.len(), BUILTIN_WIDGETS.len());
    }
    #[test]
    fn visible_widgets_keep_order_and_apply_global_and_mode_visibility() {
        let active = vec!["music".to_owned(), "tasks".to_owned(), "focus".to_owned()];
        let global = vec!["focus".to_owned()];
        let compact = vec!["tasks".to_owned()];
        assert_eq!(visible_widget_ids(&active, &global, &compact), vec!["music"]);
    }
    #[test]
    fn widget_options_round_trip_and_default_to_visible_content() {
        let options = WidgetSettings::default();
        let json = serde_json::to_string(&options).unwrap();
        assert_eq!(serde_json::from_str::<WidgetSettings>(&json).unwrap(), options);
        assert_eq!(serde_json::from_str::<WidgetSettings>("{}").unwrap(), WidgetSettings::default());
    }
}
