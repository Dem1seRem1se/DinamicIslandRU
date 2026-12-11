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
pub enum WidgetKind { Tasks, Music, Focus, Events, System, Network, Weather }

pub const WIDGET_CONFIG_SCHEMA_VERSION: u32 = 5;
pub fn current_schema_version() -> u32 { WIDGET_CONFIG_SCHEMA_VERSION }

pub const BUILTIN_WIDGETS: [BuiltinWidget; 7] = [
    BuiltinWidget { id: "tasks", kind: WidgetKind::Tasks, title: "Задачи", description: "Следующая задача и прогресс выполнения",
        preview_value: "Следующая задача", accent: [255, 156, 92], width_weight: 1.0 },
    BuiltinWidget { id: "music", kind: WidgetKind::Music, title: "Музыка", description: "Активный трек и управление воспроизведением",
        preview_value: "Сейчас играет", accent: [98, 176, 255], width_weight: 1.5 },
    BuiltinWidget { id: "focus", kind: WidgetKind::Focus, title: "Фокус", description: "Таймер концентрации и управление сессией",
        preview_value: "25:00", accent: [170, 140, 255], width_weight: 1.2 },
    BuiltinWidget { id: "events", kind: WidgetKind::Events, title: "Планируемые события", description: "Ближайшее событие и список предстоящих записей календаря",
        preview_value: "Следующее событие", accent: [104, 205, 164], width_weight: 1.4 },
    BuiltinWidget { id: "system", kind: WidgetKind::System, title: "Система", description: "Загрузка процессора, память, датчики температуры и GPU",
        preview_value: "CPU · RAM", accent: [255, 184, 96], width_weight: 1.2 },
    BuiltinWidget { id: "network", kind: WidgetKind::Network, title: "Сеть", description: "Скорость входящего и исходящего трафика",
        preview_value: "↓ 0 · ↑ 0", accent: [90, 205, 190], width_weight: 1.0 },
    BuiltinWidget { id: "weather", kind: WidgetKind::Weather, title: "Погода", description: "Текущая погода для выбранного города",
        preview_value: "Выберите город", accent: [110, 170, 255], width_weight: 1.2 },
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
    pub next_event_title: &'a str,
    pub next_event_date: &'a str,
    pub next_event_time: &'a str,
    pub upcoming_events: usize,
    pub system_cpu: &'a str,
    pub system_memory: &'a str,
    pub system_gpu: &'a str,
    pub system_temperature: &'a str,
    pub system_gpu_temperature: &'a str,
    pub network_status: &'a str,
    pub network_download: &'a str,
    pub network_upload: &'a str,
    pub weather_city: &'a str,
    pub weather_condition: &'a str,
    pub weather_temperature: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WidgetContent<'a> {
    Tasks { next_task: &'a str, completed: usize, total: usize },
    Music { has_session: bool, title: &'a str, artist: &'a str, source_app: &'a str, is_playing: bool },
    Focus { remaining: &'a str, running: bool },
    Events { next_title: &'a str, next_date: &'a str, next_time: &'a str, upcoming: usize },
    System { cpu: &'a str, memory: &'a str, gpu: &'a str, temperature: &'a str, gpu_temperature: &'a str },
    Network { status: &'a str, download: &'a str, upload: &'a str },
    Weather { city: &'a str, condition: &'a str, temperature: &'a str },
}

fn display_or<'a>(value: &'a str, fallback: &'static str) -> &'a str {
    if value.trim().is_empty() { fallback } else { value }
}

pub fn widget_content<'a>(id: &str, data: &WidgetDataSnapshot<'a>) -> Option<WidgetContent<'a>> {
    let definition = widget_definition(id)?;
    Some(match definition.kind {
        WidgetKind::Tasks => WidgetContent::Tasks {
            next_task: display_or(data.next_task, if data.total_tasks > data.completed_tasks { "Название задачи не указано" } else { "Нет активных задач" }),
            completed: data.completed_tasks,
            total: data.total_tasks,
        },
        WidgetKind::Music => WidgetContent::Music {
            has_session: data.has_media_session,
            title: display_or(data.media_title, if data.has_media_session { "Название недоступно" } else { "Нет воспроизведения" }),
            artist: display_or(data.media_artist, "Исполнитель не указан"),
            source_app: display_or(data.media_source_app, "Источник неизвестен"),
            is_playing: data.media_is_playing,
        },
        WidgetKind::Focus => WidgetContent::Focus {
            remaining: display_or(data.focus_remaining, "—"),
            running: data.focus_running,
        },
        WidgetKind::Events => WidgetContent::Events {
            next_title: display_or(
                data.next_event_title,
                if data.upcoming_events == 0 { "Нет запланированных событий" } else { "Название не указано" },
            ),
            next_date: display_or(data.next_event_date, "Дата не указана"),
            next_time: display_or(data.next_event_time, "Время не указано"),
            upcoming: data.upcoming_events,
        },
        WidgetKind::System => WidgetContent::System {
            cpu: display_or(data.system_cpu, "Недоступно"),
            memory: display_or(data.system_memory, "Недоступно"),
            gpu: display_or(data.system_gpu, "Недоступно"),
            temperature: display_or(data.system_temperature, "Недоступно"),
            gpu_temperature: display_or(data.system_gpu_temperature, "—"),
        },
        WidgetKind::Network => WidgetContent::Network {
            status: display_or(data.network_status, "Статус недоступен"),
            download: display_or(data.network_download, "Недоступно"),
            upload: display_or(data.network_upload, "Недоступно"),
        },
        WidgetKind::Weather => WidgetContent::Weather {
            city: display_or(data.weather_city, "Город не выбран"),
            condition: display_or(data.weather_condition, "Нет данных о погоде"),
            temperature: display_or(data.weather_temperature, "—"),
        },
    })
}

/// Music is the only widget enabled by default; all other cards are opt-in catalogue entries.
pub fn default_widget_ids() -> Vec<String> {
    ["music"].iter().map(|id| (*id).to_owned()).collect()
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
        "date_time" | "Дата и время" | "Дата" => None,
        "Календарь" | "events" | "События" | "Планируемые события" => Some("events"),
        "system" | "Система" => Some("system"),
        "network" | "Сеть" => Some("network"),
        "weather" | "Погода" => Some("weather"),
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
    globally_hidden.retain(|id| active_ids.contains(id.as_str()));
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
            next_task: "Проверить сборку", completed_tasks: 2, total_tasks: 5,
            has_media_session: true, media_title: "Тестовый трек", media_artist: "Исполнитель",
            media_source_app: "Yandex Music", media_is_playing: true,
            focus_remaining: "12:30", focus_running: true,
            next_event_title: "Проверка версии", next_event_date: "11 декабря",
            next_event_time: "09:00", upcoming_events: 2,
            system_cpu: "15%", system_memory: "8/16 ГБ", system_gpu: "Недоступно",
            system_temperature: "Недоступно", system_gpu_temperature: "—", network_status: "Интерфейсы: 2",
            network_download: "120 КБ/с", network_upload: "12 КБ/с",
            weather_city: "Ставрополь", weather_condition: "Облачно", weather_temperature: "+8 °C",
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
        assert_eq!(widget_definition("events").unwrap().kind, WidgetKind::Events);
        assert_eq!(widget_definition("system").unwrap().kind, WidgetKind::System);
        assert_eq!(widget_definition("network").unwrap().kind, WidgetKind::Network);
        assert_eq!(widget_definition("weather").unwrap().kind, WidgetKind::Weather);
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
    fn calendar_legacy_identifier_migrates_to_events_not_a_date_widget() {
        let mut version = 2;
        let mut active = vec!["Календарь".to_owned(), "События".to_owned()];
        let mut hidden = Vec::new();
        let mut compact_hidden = Vec::new();
        let mut full_hidden = Vec::new();
        let mut options = BTreeMap::new();
        normalize_config(&mut version, &mut active, &mut hidden, &mut compact_hidden, &mut full_hidden, &mut options);
        assert_eq!(version, WIDGET_CONFIG_SCHEMA_VERSION);
        assert_eq!(active, vec!["events".to_owned()]);
    }
    #[test]
    fn migration_preserves_an_intentionally_empty_widget_list() {
        let mut version = 3;
        let mut active = Vec::new();
        let mut hidden = Vec::new();
        let mut compact_hidden = Vec::new();
        let mut full_hidden = Vec::new();
        let mut options = BTreeMap::new();
        normalize_config(&mut version, &mut active, &mut hidden, &mut compact_hidden, &mut full_hidden, &mut options);
        assert_eq!(version, WIDGET_CONFIG_SCHEMA_VERSION);
        assert!(active.is_empty());
    }

    #[test]
    fn migration_preserves_global_and_mode_visibility_for_active_widgets() {
        let mut version = 4;
        let mut active = vec!["music".to_owned(), "tasks".to_owned(), "focus".to_owned()];
        let mut hidden = vec!["tasks".to_owned(), "weather".to_owned()];
        let mut compact_hidden = vec!["focus".to_owned(), "events".to_owned()];
        let mut full_hidden = vec!["music".to_owned(), "system".to_owned()];
        let mut options = BTreeMap::new();

        normalize_config(&mut version, &mut active, &mut hidden, &mut compact_hidden, &mut full_hidden, &mut options);

        assert_eq!(version, WIDGET_CONFIG_SCHEMA_VERSION);
        assert_eq!(hidden, vec!["tasks".to_owned()]);
        assert_eq!(compact_hidden, vec!["focus".to_owned()]);
        assert_eq!(full_hidden, vec!["music".to_owned()]);
        assert_eq!(visible_widget_ids(&active, &hidden, &[]), vec!["music", "focus"]);
        assert_eq!(visible_widget_ids(&active, &[], &compact_hidden), vec!["music", "tasks"]);
        assert_eq!(visible_widget_ids(&active, &[], &full_hidden), vec!["tasks", "focus"]);
    }

    #[test]
    fn only_music_is_enabled_by_default_and_all_other_cards_are_optional() {
        assert_eq!(default_widget_ids(), vec!["music".to_owned()]);
        for id in ["tasks", "focus", "events", "system", "network", "weather"] {
            assert!(widget_definition(id).is_some());
            assert!(!default_widget_ids().iter().any(|enabled| enabled == id));
        }
        assert!(widget_definition("date_time").is_none());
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
        assert_eq!(widget_content("tasks", &data), Some(WidgetContent::Tasks { next_task: "Проверить сборку", completed: 2, total: 5 }));
        assert_eq!(widget_content("music", &data), Some(WidgetContent::Music {
            has_session: true, title: "Тестовый трек", artist: "Исполнитель", source_app: "Yandex Music", is_playing: true,
        }));
        assert_eq!(widget_content("focus", &data), Some(WidgetContent::Focus { remaining: "12:30", running: true }));
        assert_eq!(widget_content("events", &data), Some(WidgetContent::Events {
            next_title: "Проверка версии", next_date: "11 декабря", next_time: "09:00", upcoming: 2,
        }));
        assert_eq!(widget_content("system", &data), Some(WidgetContent::System {
            cpu: "15%", memory: "8/16 ГБ", gpu: "Недоступно", temperature: "Недоступно", gpu_temperature: "—",
        }));
        assert_eq!(widget_content("network", &data), Some(WidgetContent::Network {
            status: "Интерфейсы: 2", download: "120 КБ/с", upload: "12 КБ/с",
        }));
        assert_eq!(widget_content("weather", &data), Some(WidgetContent::Weather {
            city: "Ставрополь", condition: "Облачно", temperature: "+8 °C",
        }));
        assert_eq!(widget_content("unknown", &data), None);
    }
    #[test]
    fn empty_widget_fields_use_explicit_fallbacks_instead_of_blank_text() {
        let empty = WidgetDataSnapshot {
            next_task: " ", completed_tasks: 0, total_tasks: 0,
            has_media_session: false, media_title: "", media_artist: " ", media_source_app: "",
            media_is_playing: false, focus_remaining: "", focus_running: false,
            next_event_title: "", next_event_date: "", next_event_time: "", upcoming_events: 0,
            system_cpu: "", system_memory: "", system_gpu: "", system_temperature: "", system_gpu_temperature: "",
            network_status: "", network_download: "", network_upload: "",
            weather_city: "", weather_condition: "", weather_temperature: "",
        };
        assert_eq!(widget_content("tasks", &empty), Some(WidgetContent::Tasks {
            next_task: "Нет активных задач", completed: 0, total: 0,
        }));
        assert_eq!(widget_content("music", &empty), Some(WidgetContent::Music {
            has_session: false, title: "Нет воспроизведения", artist: "Исполнитель не указан",
            source_app: "Источник неизвестен", is_playing: false,
        }));
        assert_eq!(widget_content("focus", &empty), Some(WidgetContent::Focus { remaining: "—", running: false }));
        assert_eq!(widget_content("events", &empty), Some(WidgetContent::Events {
            next_title: "Нет запланированных событий", next_date: "Дата не указана",
            next_time: "Время не указано", upcoming: 0,
        }));
        assert_eq!(widget_content("system", &empty), Some(WidgetContent::System {
            cpu: "Недоступно", memory: "Недоступно", gpu: "Недоступно", temperature: "Недоступно", gpu_temperature: "—",
        }));
        assert_eq!(widget_content("network", &empty), Some(WidgetContent::Network {
            status: "Статус недоступен", download: "Недоступно", upload: "Недоступно",
        }));
        assert_eq!(widget_content("weather", &empty), Some(WidgetContent::Weather {
            city: "Город не выбран", condition: "Нет данных о погоде", temperature: "—",
        }));
        let mut partial = empty;
        partial.total_tasks = 1;
        assert_eq!(widget_content("tasks", &partial), Some(WidgetContent::Tasks {
            next_task: "Название задачи не указано", completed: 0, total: 1,
        }));
        partial.has_media_session = true;
        assert_eq!(widget_content("music", &partial), Some(WidgetContent::Music {
            has_session: true, title: "Название недоступно", artist: "Исполнитель не указан",
            source_app: "Источник неизвестен", is_playing: false,
        }));
        partial.upcoming_events = 1;
        assert_eq!(widget_content("events", &partial), Some(WidgetContent::Events {
            next_title: "Название не указано", next_date: "Дата не указана",
            next_time: "Время не указано", upcoming: 1,
        }));
    }

    #[test]
    fn widget_options_round_trip_and_default_to_visible_content() {
        let options = WidgetSettings::default();
        let json = serde_json::to_string(&options).unwrap();
        assert_eq!(serde_json::from_str::<WidgetSettings>(&json).unwrap(), options);
        assert_eq!(serde_json::from_str::<WidgetSettings>("{}").unwrap(), WidgetSettings::default());
    }
}
