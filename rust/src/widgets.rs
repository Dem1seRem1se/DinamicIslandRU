use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BuiltinWidget {
    pub id: &'static str,
    pub kind: WidgetKind,
    pub title: &'static str,
    pub description: &'static str,
    pub preview_value: &'static str,
    pub accent: [u8; 3],
    pub width_weight: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidgetKind { Tasks, Music, Focus, DateTime, Events }

pub const WIDGET_CONFIG_SCHEMA_VERSION: u32 = 3;
pub fn current_schema_version() -> u32 { WIDGET_CONFIG_SCHEMA_VERSION }

pub const BUILTIN_WIDGETS: [BuiltinWidget; 5] = [
    BuiltinWidget { id: "tasks", kind: WidgetKind::Tasks, title: "Задачи", description: "Следующая задача и прогресс выполнения",
        preview_value: "Следующая задача", accent: [255, 156, 92], width_weight: 1.0 },
    BuiltinWidget { id: "music", kind: WidgetKind::Music, title: "Музыка", description: "Активный трек и управление воспроизведением",
        preview_value: "Сейчас играет", accent: [98, 176, 255], width_weight: 1.5 },
    BuiltinWidget { id: "focus", kind: WidgetKind::Focus, title: "Фокус", description: "Таймер концентрации и управление сессией",
        preview_value: "25:00", accent: [170, 140, 255], width_weight: 1.2 },
    BuiltinWidget { id: "date_time", kind: WidgetKind::DateTime, title: "Дата и время", description: "Текущая системная дата, день недели и время",
        preview_value: "10 декабря · 12:45", accent: [105, 190, 255], width_weight: 1.0 },
    BuiltinWidget { id: "events", kind: WidgetKind::Events, title: "Планируемые события", description: "Ближайшее событие и список предстоящих записей календаря",
        preview_value: "Следующее событие", accent: [104, 205, 164], width_weight: 1.4 },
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

/// Immutable input snapshot for building widget-specific content, independent from UI rendering.
#[derive(Clone, Copy, Debug)]
pub struct WidgetDataSnapshot<'a> {
    pub next_task: &'a str,
    pub completed_tasks: usize,
    pub total_tasks: usize,
    pub has_media_session: bool,
    pub media_title: &'a str,
    pub media_artist: &'a str,
    pub media_source_app: &'a str,
    pub media_is_playing: bool,
    pub focus_remaining: &'a str,
    pub focus_running: bool,
    pub current_date: &'a str,
    pub current_weekday: &'a str,
    pub current_time: &'a str,
    pub next_event_title: &'a str,
    pub next_event_date: &'a str,
    pub next_event_time: &'a str,
    pub upcoming_events: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WidgetContent<'a> {
    Tasks { next_task: &'a str, completed: usize, total: usize },
    Music { has_session: bool, title: &'a str, artist: &'a str, source_app: &'a str, is_playing: bool },
    Focus { remaining: &'a str, running: bool },
    DateTime { date: &'a str, weekday: &'a str, time: &'a str },
    Events { next_title: &'a str, next_date: &'a str, next_time: &'a str, upcoming: usize },
}

pub fn widget_content<'a>(id: &str, data: &WidgetDataSnapshot<'a>) -> Option<WidgetContent<'a>> {
    let definition = widget_definition(id)?;
    Some(match definition.kind {
        WidgetKind::Tasks => WidgetContent::Tasks {
            next_task: data.next_task,
            completed: data.completed_tasks,
            total: data.total_tasks,
        },
        WidgetKind::Music => WidgetContent::Music {
            has_session: data.has_media_session,
            title: data.media_title,
            artist: data.media_artist,
            source_app: data.media_source_app,
            is_playing: data.media_is_playing,
        },
        WidgetKind::Focus => WidgetContent::Focus {
            remaining: data.focus_remaining,
            running: data.focus_running,
        },
        WidgetKind::DateTime => WidgetContent::DateTime {
            date: data.current_date,
            weekday: data.current_weekday,
            time: data.current_time,
        },
        WidgetKind::Events => WidgetContent::Events {
            next_title: data.next_event_title,
            next_date: data.next_event_date,
            next_time: data.next_event_time,
            upcoming: data.upcoming_events,
        },
    })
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
        "date_time" | "Дата и время" | "Календарь" => Some("date_time"),
        "events" | "События" | "Планируемые события" => Some("events"),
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
    fn sample_data<'a>() -> WidgetDataSnapshot<'a> {
        WidgetDataSnapshot {
            next_task: "Проверить сборку",
            completed_tasks: 2,
            total_tasks: 5,
            has_media_session: true,
            media_title: "Тестовый трек",
            media_artist: "Исполнитель",
            media_source_app: "Yandex Music",
            media_is_playing: true,
            focus_remaining: "12:30",
            focus_running: true,
            current_date: "10 декабря",
            current_weekday: "Четверг",
            current_time: "12:45",
            next_event_title: "Проверка версии",
            next_event_date: "11 декабря",
            next_event_time: "09:00",
            upcoming_events: 2,
        }
    }
    #[test]
    fn registry_has_unique_stable_ids_and_complete_metadata() {
        let mut ids = std::collections::BTreeSet::new();
        for widget in BUILTIN_WIDGETS {
            assert!(ids.insert(widget.id));
            assert!(!widget.title.is_empty() && !widget.description.is_empty());
            assert!(widget.width_weight.is_finite() && widget.width_weight > 0.0);
        }
        assert_eq!(ids.len(), BUILTIN_WIDGETS.len());
        assert_eq!(widget_definition("tasks").unwrap().kind, WidgetKind::Tasks);
        assert_eq!(widget_definition("music").unwrap().kind, WidgetKind::Music);
        assert_eq!(widget_definition("focus").unwrap().kind, WidgetKind::Focus);
        assert_eq!(widget_definition("date_time").unwrap().kind, WidgetKind::DateTime);
        assert_eq!(widget_definition("events").unwrap().kind, WidgetKind::Events);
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
    fn calendar_legacy_identifier_migrates_to_date_widget_and_events_stay_separate() {
        let mut version = 2;
        let mut active = vec!["Календарь".to_owned(), "События".to_owned()];
        let mut hidden = Vec::new();
        let mut compact_hidden = Vec::new();
        let mut full_hidden = Vec::new();
        let mut options = BTreeMap::new();
        normalize_config(&mut version, &mut active, &mut hidden, &mut compact_hidden, &mut full_hidden, &mut options);
        assert_eq!(version, 3);
        assert_eq!(active, vec!["date_time".to_owned(), "events".to_owned()]);
    }
    #[test]
    fn visible_widgets_keep_order_and_apply_global_and_mode_visibility() {
        let active = vec!["music".to_owned(), "tasks".to_owned(), "focus".to_owned()];
        let global = vec!["focus".to_owned()];
        let compact = vec!["tasks".to_owned()];
        assert_eq!(visible_widget_ids(&active, &global, &compact), vec!["music"]);
        assert_eq!(visible_widget_ids(&active, &[], &["focus".to_owned()]), vec!["music", "tasks"]);
    }
    #[test]
    fn widget_content_is_built_from_typed_registry_and_snapshot() {
        let data = sample_data();
        assert_eq!(widget_content("tasks", &data), Some(WidgetContent::Tasks {
            next_task: "Проверить сборку", completed: 2, total: 5,
        }));
        assert_eq!(widget_content("music", &data), Some(WidgetContent::Music {
            has_session: true, title: "Тестовый трек", artist: "Исполнитель",
            source_app: "Yandex Music", is_playing: true,
        }));
        assert_eq!(widget_content("focus", &data), Some(WidgetContent::Focus {
            remaining: "12:30", running: true,
        }));
        assert_eq!(widget_content("date_time", &data), Some(WidgetContent::DateTime {
            date: "10 декабря", weekday: "Четверг", time: "12:45",
        }));
        assert_eq!(widget_content("events", &data), Some(WidgetContent::Events {
            next_title: "Проверка версии", next_date: "11 декабря", next_time: "09:00", upcoming: 2,
        }));
        assert_eq!(widget_content("unknown", &data), None);
    }
    #[test]
    fn widget_options_round_trip_and_default_to_visible_content() {
        let options = WidgetSettings::default();
        let json = serde_json::to_string(&options).unwrap();
        assert_eq!(serde_json::from_str::<WidgetSettings>(&json).unwrap(), options);
        assert_eq!(serde_json::from_str::<WidgetSettings>("{}").unwrap(), WidgetSettings::default());
    }
}
