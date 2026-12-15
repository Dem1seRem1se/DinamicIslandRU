use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

pub const AUTOMATION_SCHEMA_VERSION: u32 = 1;
const MAX_REMEMBERED_EVENT_IDS: usize = 512;
const MAX_RULES_PER_EVENT: usize = 16;
const MAX_CHAIN_DEPTH: u8 = 4;
const MAX_COOLDOWN_SECONDS: u64 = 86_400;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppEventKind {
    NotificationReceived,
    FocusCompleted,
    MediaPlaybackChanged { is_playing: bool },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventOrigin {
    #[default]
    Application,
    Automation { rule_id: String, depth: u8 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppEvent {
    pub id: String,
    pub occurred_at_ms: u64,
    pub origin: EventOrigin,
    pub kind: AppEventKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutomationTrigger {
    NotificationReceived,
    FocusCompleted,
    MediaStarted,
    MediaPaused,
}

impl AutomationTrigger {
    fn matches(&self, event: &AppEventKind) -> bool {
        match (self, event) {
            (Self::NotificationReceived, AppEventKind::NotificationReceived) => true,
            (Self::FocusCompleted, AppEventKind::FocusCompleted) => true,
            (Self::MediaStarted, AppEventKind::MediaPlaybackChanged { is_playing: true }) => true,
            (Self::MediaPaused, AppEventKind::MediaPlaybackChanged { is_playing: false }) => true,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutomationAction {
    ShowIsland,
    HideIsland,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutomationRule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub trigger: AutomationTrigger,
    pub action: AutomationAction,
    pub cooldown_seconds: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutomationStore {
    pub schema_version: u32,
    pub rules: Vec<AutomationRule>,
}

impl Default for AutomationStore {
    fn default() -> Self {
        Self {
            schema_version: AUTOMATION_SCHEMA_VERSION,
            rules: Vec::new(),
        }
    }
}

impl AutomationStore {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != AUTOMATION_SCHEMA_VERSION {
            return Err(format!(
                "Неподдерживаемая версия схемы автоматизаций: {}",
                self.schema_version
            ));
        }
        if self.rules.len() > 128 {
            return Err("Превышено допустимое количество правил автоматизации (128)".to_owned());
        }

        let mut ids = HashSet::new();
        for rule in &self.rules {
            if rule.id.trim().is_empty() || rule.id.len() > 128 {
                return Err("У правила автоматизации некорректный идентификатор".to_owned());
            }
            if !ids.insert(rule.id.as_str()) {
                return Err(format!("Повторяется идентификатор правила: {}", rule.id));
            }
            if rule.name.trim().is_empty() || rule.name.chars().count() > 80 {
                return Err(format!("У правила {} некорректное название", rule.id));
            }
            if rule.cooldown_seconds > MAX_COOLDOWN_SECONDS {
                return Err(format!("У правила {} слишком большой интервал повтора", rule.id));
            }
        }
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::default());
        }

        let bytes = fs::read(path)
            .map_err(|error| format!("Не удалось прочитать правила автоматизации: {error}"))?;
        let store: Self = serde_json::from_slice(&bytes)
            .map_err(|error| format!("Файл автоматизаций повреждён; исходник сохранён без изменений: {error}"))?;
        store.validate()?;
        Ok(store)
    }

    pub fn save_atomic(&self, path: &Path) -> Result<(), String> {
        self.validate()?;
        let parent = path.parent().ok_or("Не указан каталог правил автоматизации")?;
        fs::create_dir_all(parent)
            .map_err(|error| format!("Не удалось создать каталог автоматизаций: {error}"))?;

        let bytes = serde_json::to_vec_pretty(self)
            .map_err(|error| format!("Не удалось сериализовать правила автоматизации: {error}"))?;
        let temp_path = sibling_path(path, "tmp");
        let backup_path = sibling_path(path, "bak");
        let corrupt_path = sibling_path(path, "corrupt");

        fs::write(&temp_path, bytes)
            .map_err(|error| format!("Не удалось записать временный файл автоматизаций: {error}"))?;
        if let Err(error) = fs::OpenOptions::new().write(true).open(&temp_path).and_then(|file| file.sync_all()) {
            let _ = fs::remove_file(&temp_path);
            return Err(format!("Не удалось завершить запись автоматизаций: {error}"));
        }

        let mut previous_location: Option<PathBuf> = None;
        if path.exists() {
            if Self::load(path).is_ok() {
                if backup_path.exists() {
                    if let Err(error) = fs::remove_file(&backup_path) {
                        let _ = fs::remove_file(&temp_path);
                        return Err(format!("Не удалось подготовить резервную копию автоматизаций: {error}"));
                    }
                }
                if let Err(error) = fs::rename(path, &backup_path) {
                    let _ = fs::remove_file(&temp_path);
                    return Err(format!("Не удалось создать резервную копию автоматизаций: {error}"));
                }
                previous_location = Some(backup_path.clone());
            } else {
                if corrupt_path.exists() {
                    let _ = fs::remove_file(&temp_path);
                    return Err("Повреждённый файл автоматизаций сохранён; файл .corrupt уже существует, автоматическая перезапись отменена".to_owned());
                }
                if let Err(error) = fs::rename(path, &corrupt_path) {
                    let _ = fs::remove_file(&temp_path);
                    return Err(format!("Не удалось сохранить повреждённый файл автоматизаций: {error}"));
                }
                previous_location = Some(corrupt_path.clone());
            }
        }

        if let Err(error) = fs::rename(&temp_path, path) {
            let _ = fs::remove_file(&temp_path);
            if let Some(previous) = previous_location {
                let _ = fs::rename(previous, path);
            }
            return Err(format!("Не удалось применить новые правила автоматизации: {error}"));
        }
        Ok(())
    }

    pub fn load_with_backup(path: &Path) -> Result<Self, String> {
        let backup = sibling_path(path, "bak");
        if !path.exists() {
            return if backup.exists() { Self::load(&backup) } else { Ok(Self::default()) };
        }
        match Self::load(path) {
            Ok(store) => Ok(store),
            Err(primary_error) => {
                if backup.exists() {
                    match Self::load(&backup) {
                        Ok(store) => Ok(store),
                        Err(_) => Err(primary_error),
                    }
                } else {
                    Err(primary_error)
                }
            }
        }
    }
}

fn sibling_path(path: &Path, extension: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{extension}"));
    path.with_file_name(name)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutomationExecution {
    pub rule_id: String,
    pub action: AutomationAction,
    pub event_id: String,
    pub occurred_at_ms: u64,
    pub chain_depth: u8,
}

pub const MAX_JOURNAL_ENTRIES: usize = 100;

/// Bounded in-memory history of actions actually executed during this app session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutomationJournalEntry {
    pub rule_id: String,
    pub rule_name: String,
    pub trigger_label: String,
    pub action_label: String,
    pub executed_at: String,
    pub result_label: String,
}

#[derive(Default)]
pub struct AutomationJournal {
    entries: VecDeque<AutomationJournalEntry>,
}

impl AutomationJournal {
    pub fn record(&mut self, entry: AutomationJournalEntry) {
        self.entries.push_back(entry);
        while self.entries.len() > MAX_JOURNAL_ENTRIES {
            self.entries.pop_front();
        }
    }

    pub fn newest_first(&self) -> impl Iterator<Item = &AutomationJournalEntry> {
        self.entries.iter().rev()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Default)]
pub struct AutomationEngine {
    seen_event_ids: HashSet<String>,
    event_order: VecDeque<String>,
    last_fired_at: HashMap<String, u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutomationSkipReason {
    InvalidEventId,
    DuplicateEvent,
    ChainDepthLimit,
    DisabledRule,
    SelfTrigger,
    Cooldown,
    ExecutionLimit,
}

impl AutomationSkipReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::InvalidEventId => "пустой ID события",
            Self::DuplicateEvent => "повторное событие",
            Self::ChainDepthLimit => "превышена глубина цепочки",
            Self::DisabledRule => "правило отключено",
            Self::SelfTrigger => "защита от самозапуска",
            Self::Cooldown => "действует пауза между запусками",
            Self::ExecutionLimit => "достигнут лимит действий на событие",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutomationSkip {
    pub rule_id: Option<String>,
    pub reason: AutomationSkipReason,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AutomationEvaluation {
    pub executions: Vec<AutomationExecution>,
    pub skipped: Vec<AutomationSkip>,
}

impl AutomationEngine {
    /// Compatibility wrapper for callers that only need executable actions.
    pub fn evaluate(
        &mut self,
        store: &AutomationStore,
        event: &AppEvent,
    ) -> Vec<AutomationExecution> {
        self.evaluate_detailed(store, event).executions
    }

    /// Explains why matching rules were skipped; non-matching rules are omitted.
    pub fn evaluate_detailed(
        &mut self,
        store: &AutomationStore,
        event: &AppEvent,
    ) -> AutomationEvaluation {
        let mut evaluation = AutomationEvaluation::default();
        if event.id.trim().is_empty() {
            evaluation.skipped.push(AutomationSkip {
                rule_id: None,
                reason: AutomationSkipReason::InvalidEventId,
            });
            return evaluation;
        }
        if !self.remember_event(&event.id) {
            evaluation.skipped.push(AutomationSkip {
                rule_id: None,
                reason: AutomationSkipReason::DuplicateEvent,
            });
            return evaluation;
        }

        let origin_depth = match &event.origin {
            EventOrigin::Application => 0,
            EventOrigin::Automation { depth, .. } => *depth,
        };
        if origin_depth >= MAX_CHAIN_DEPTH {
            evaluation.skipped.push(AutomationSkip {
                rule_id: None,
                reason: AutomationSkipReason::ChainDepthLimit,
            });
            return evaluation;
        }

        for rule in &store.rules {
            if !rule.trigger.matches(&event.kind) {
                continue;
            }
            if !rule.enabled {
                evaluation.skipped.push(AutomationSkip {
                    rule_id: Some(rule.id.clone()),
                    reason: AutomationSkipReason::DisabledRule,
                });
                continue;
            }
            if matches!(
                &event.origin,
                EventOrigin::Automation { rule_id, .. } if rule_id == &rule.id
            ) {
                evaluation.skipped.push(AutomationSkip {
                    rule_id: Some(rule.id.clone()),
                    reason: AutomationSkipReason::SelfTrigger,
                });
                continue;
            }

            let cooldown_ms = rule.cooldown_seconds.saturating_mul(1_000);
            if self.last_fired_at.get(&rule.id).is_some_and(|last| {
                event.occurred_at_ms.saturating_sub(*last) < cooldown_ms
            }) {
                evaluation.skipped.push(AutomationSkip {
                    rule_id: Some(rule.id.clone()),
                    reason: AutomationSkipReason::Cooldown,
                });
                continue;
            }
            if evaluation.executions.len() >= MAX_RULES_PER_EVENT {
                evaluation.skipped.push(AutomationSkip {
                    rule_id: Some(rule.id.clone()),
                    reason: AutomationSkipReason::ExecutionLimit,
                });
                continue;
            }

            self.last_fired_at
                .insert(rule.id.clone(), event.occurred_at_ms);
            evaluation.executions.push(AutomationExecution {
                rule_id: rule.id.clone(),
                action: rule.action.clone(),
                event_id: event.id.clone(),
                occurred_at_ms: event.occurred_at_ms,
                chain_depth: origin_depth.saturating_add(1),
            });
        }
        evaluation
    }

    fn remember_event(&mut self, event_id: &str) -> bool {
        if !self.seen_event_ids.insert(event_id.to_owned()) {
            return false;
        }
        self.event_order.push_back(event_id.to_owned());
        while self.event_order.len() > MAX_REMEMBERED_EVENT_IDS {
            if let Some(expired) = self.event_order.pop_front() {
                self.seen_event_ids.remove(&expired);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn rule(id: &str, trigger: AutomationTrigger, cooldown_seconds: u64) -> AutomationRule {
        AutomationRule {
            id: id.to_owned(),
            name: format!("Правило {id}"),
            enabled: true,
            trigger,
            action: AutomationAction::ShowIsland,
            cooldown_seconds,
        }
    }

    fn event(id: &str, occurred_at_ms: u64, kind: AppEventKind) -> AppEvent {
        AppEvent {
            id: id.to_owned(),
            occurred_at_ms,
            origin: EventOrigin::Application,
            kind,
        }
    }

    fn store(rules: Vec<AutomationRule>) -> AutomationStore {
        AutomationStore { schema_version: AUTOMATION_SCHEMA_VERSION, rules }
    }

    fn temp_file(label: &str) -> PathBuf {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        std::env::temp_dir()
            .join(format!("dynamic-island-automation-{label}-{}-{nonce}", std::process::id()))
            .join("automations.json")
    }

    #[test]
    fn detailed_evaluation_explains_disabled_and_cooldown_skips() {
        let mut disabled = rule("disabled", AutomationTrigger::FocusCompleted, 0);
        disabled.enabled = false;
        let rules = store(vec![
            disabled,
            rule("active", AutomationTrigger::FocusCompleted, 60),
        ]);
        let mut engine = AutomationEngine::default();

        let first = engine.evaluate_detailed(
            &rules,
            &event("evt-detailed-1", 10_000, AppEventKind::FocusCompleted),
        );
        assert_eq!(first.executions.len(), 1);
        assert_eq!(first.skipped.len(), 1);
        assert_eq!(first.skipped[0].rule_id.as_deref(), Some("disabled"));
        assert_eq!(
            first.skipped[0].reason,
            AutomationSkipReason::DisabledRule
        );

        let second = engine.evaluate_detailed(
            &rules,
            &event("evt-detailed-2", 20_000, AppEventKind::FocusCompleted),
        );
        assert!(second.executions.is_empty());
        assert_eq!(second.skipped.len(), 2);
        assert!(second
            .skipped
            .iter()
            .any(|skip| skip.reason == AutomationSkipReason::Cooldown));
    }

    #[test]
    fn detailed_evaluation_explains_duplicate_and_chain_limit() {
        let rules = store(vec![rule(
            "focus",
            AutomationTrigger::FocusCompleted,
            0,
        )]);
        let mut engine = AutomationEngine::default();
        let input = event(
            "evt-detailed-duplicate",
            10_000,
            AppEventKind::FocusCompleted,
        );
        assert_eq!(engine.evaluate_detailed(&rules, &input).executions.len(), 1);
        assert_eq!(
            engine.evaluate_detailed(&rules, &input).skipped[0].reason,
            AutomationSkipReason::DuplicateEvent
        );

        let mut deep = event(
            "evt-detailed-deep",
            11_000,
            AppEventKind::FocusCompleted,
        );
        deep.origin = EventOrigin::Automation {
            rule_id: "external".to_owned(),
            depth: MAX_CHAIN_DEPTH,
        };
        assert_eq!(
            engine.evaluate_detailed(&rules, &deep).skipped[0].reason,
            AutomationSkipReason::ChainDepthLimit
        );
    }

    #[test]
    fn detailed_evaluation_explains_self_trigger_and_execution_cap() {
        let mut engine = AutomationEngine::default();
        let mut self_event = event("evt-self", 10_000, AppEventKind::FocusCompleted);
        self_event.origin = EventOrigin::Automation {
            rule_id: "same".to_owned(),
            depth: 1,
        };
        let self_result = engine.evaluate_detailed(
            &store(vec![rule(
                "same",
                AutomationTrigger::FocusCompleted,
                0,
            )]),
            &self_event,
        );
        assert_eq!(
            self_result.skipped[0].reason,
            AutomationSkipReason::SelfTrigger
        );

        let many_rules = store(
            (0..(MAX_RULES_PER_EVENT + 2))
                .map(|index| {
                    rule(
                        &format!("rule-{index}"),
                        AutomationTrigger::FocusCompleted,
                        0,
                    )
                })
                .collect(),
        );
        let capped = engine.evaluate_detailed(
            &many_rules,
            &event("evt-cap", 20_000, AppEventKind::FocusCompleted),
        );
        assert_eq!(capped.executions.len(), MAX_RULES_PER_EVENT);
        assert_eq!(capped.skipped.len(), 2);
        assert!(capped
            .skipped
            .iter()
            .all(|skip| skip.reason == AutomationSkipReason::ExecutionLimit));
    }

    #[test]
    fn matching_event_runs_only_its_triggered_rule() {
        let rules = store(vec![
            rule("focus", AutomationTrigger::FocusCompleted, 0),
            rule("media", AutomationTrigger::MediaStarted, 0),
        ]);
        let mut engine = AutomationEngine::default();

        let result = engine.evaluate(
            &rules,
            &event("evt-1", 1_000, AppEventKind::FocusCompleted),
        );

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].rule_id, "focus");
        assert_eq!(result[0].action, AutomationAction::ShowIsland);
    }

    #[test]
    fn duplicate_event_is_never_executed_twice() {
        let rules = store(vec![rule("focus", AutomationTrigger::FocusCompleted, 0)]);
        let input = event("evt-duplicate", 1_000, AppEventKind::FocusCompleted);
        let mut engine = AutomationEngine::default();

        assert_eq!(engine.evaluate(&rules, &input).len(), 1);
        assert!(engine.evaluate(&rules, &input).is_empty());
    }

    #[test]
    fn journal_is_bounded_and_returns_newest_entries_first() {
        let mut journal = AutomationJournal::default();
        for index in 0..(MAX_JOURNAL_ENTRIES + 3) {
            journal.record(AutomationJournalEntry {
                rule_id: format!("rule-{index}"),
                rule_name: format!("Rule {index}"),
                trigger_label: "Фокус завершён".to_owned(),
                action_label: "Показать остров".to_owned(),
                executed_at: format!("00:00:{index:02}"),
                result_label: "Выполнено".to_owned(),
            });
        }

        assert_eq!(journal.len(), MAX_JOURNAL_ENTRIES);
        assert_eq!(journal.newest_first().next().unwrap().rule_id, "rule-102");
        assert_eq!(journal.newest_first().last().unwrap().rule_id, "rule-3");
        journal.clear();
        assert!(journal.is_empty());
    }

    #[test]
    fn cooldown_prevents_repeated_execution() {
        let rules = store(vec![rule("focus", AutomationTrigger::FocusCompleted, 60)]);
        let mut engine = AutomationEngine::default();

        assert_eq!(
            engine.evaluate(&rules, &event("evt-1", 10_000, AppEventKind::FocusCompleted)).len(),
            1
        );
        assert!(engine.evaluate(
            &rules,
            &event("evt-2", 30_000, AppEventKind::FocusCompleted),
        ).is_empty());
        assert_eq!(
            engine.evaluate(&rules, &event("evt-3", 70_000, AppEventKind::FocusCompleted)).len(),
            1
        );
    }

    #[test]
    fn rule_cannot_trigger_itself_from_its_own_action_chain() {
        let rules = store(vec![rule("focus", AutomationTrigger::FocusCompleted, 0)]);
        let mut engine = AutomationEngine::default();
        let mut input = event("evt-chain", 10_000, AppEventKind::FocusCompleted);
        input.origin = EventOrigin::Automation { rule_id: "focus".to_owned(), depth: 1 };

        assert!(engine.evaluate(&rules, &input).is_empty());
    }

    #[test]
    fn excessive_chain_depth_is_rejected() {
        let rules = store(vec![rule("focus", AutomationTrigger::FocusCompleted, 0)]);
        let mut engine = AutomationEngine::default();
        let mut input = event("evt-deep", 10_000, AppEventKind::FocusCompleted);
        input.origin = EventOrigin::Automation { rule_id: "another-rule".to_owned(), depth: MAX_CHAIN_DEPTH };

        assert!(engine.evaluate(&rules, &input).is_empty());
    }

    #[test]
    fn disabled_rules_never_run() {
        let mut disabled = rule("focus", AutomationTrigger::FocusCompleted, 0);
        disabled.enabled = false;
        let mut engine = AutomationEngine::default();

        assert!(engine.evaluate(
            &store(vec![disabled]),
            &event("evt-disabled", 1_000, AppEventKind::FocusCompleted),
        ).is_empty());
    }

    #[test]
    fn invalid_duplicate_rule_ids_are_rejected() {
        let rules = store(vec![
            rule("same", AutomationTrigger::FocusCompleted, 0),
            rule("same", AutomationTrigger::MediaStarted, 0),
        ]);
        assert!(rules.validate().is_err());
    }

    #[test]
    fn store_round_trips_and_keeps_backup() {
        let path = temp_file("roundtrip");
        let first = store(vec![rule("focus", AutomationTrigger::FocusCompleted, 5)]);
        first.save_atomic(&path).unwrap();
        assert_eq!(AutomationStore::load(&path).unwrap(), first);

        let second = store(vec![rule("media", AutomationTrigger::MediaStarted, 10)]);
        second.save_atomic(&path).unwrap();
        assert_eq!(AutomationStore::load(&path).unwrap(), second);
        assert_eq!(AutomationStore::load(&sibling_path(&path, "bak")).unwrap(), first);

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn corrupt_primary_is_not_silently_overwritten_and_backup_can_be_loaded() {
        let path = temp_file("corrupt");
        let original = store(vec![rule("focus", AutomationTrigger::FocusCompleted, 0)]);
        original.save_atomic(&path).unwrap();

        // A backup is created only after a subsequent successful save.
        let newer = store(vec![rule("media", AutomationTrigger::MediaStarted, 10)]);
        newer.save_atomic(&path).unwrap();
        assert_eq!(AutomationStore::load(&sibling_path(&path, "bak")).unwrap(), original);

        fs::write(&path, b"{ definitely not json").unwrap();

        assert!(AutomationStore::load(&path).is_err());
        assert_eq!(AutomationStore::load_with_backup(&path).unwrap(), original);

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn store_rejects_unknown_schema_version() {
        let path = temp_file("schema");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, br#"{"schema_version":99,"rules":[]}"#).unwrap();

        assert!(AutomationStore::load(&path).is_err());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn corrupt_primary_is_preserved_when_user_saves_recovered_rules() {
        let path = temp_file("preserve-corrupt");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let corrupt_bytes = b"{ broken original file".to_vec();
        fs::write(&path, &corrupt_bytes).unwrap();

        let replacement = store(vec![rule("focus", AutomationTrigger::FocusCompleted, 0)]);
        replacement.save_atomic(&path).unwrap();

        assert_eq!(fs::read(sibling_path(&path, "corrupt")).unwrap(), corrupt_bytes);
        assert_eq!(AutomationStore::load(&path).unwrap(), replacement);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn corrupt_primary_without_backup_reports_error() {
        let path = temp_file("corrupt-no-backup");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"{ corrupt").unwrap();

        assert!(AutomationStore::load_with_backup(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"{ corrupt");
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn missing_primary_recovers_from_backup() {
        let path = temp_file("missing-primary");
        let backup = sibling_path(&path, "bak");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let expected = store(vec![rule("media", AutomationTrigger::MediaStarted, 15)]);
        fs::write(&backup, serde_json::to_vec(&expected).unwrap()).unwrap();

        assert_eq!(AutomationStore::load_with_backup(&path).unwrap(), expected);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn event_from_another_rule_carries_bounded_chain_depth() {
        let rules = store(vec![rule("second", AutomationTrigger::FocusCompleted, 0)]);
        let mut engine = AutomationEngine::default();
        let mut input = event("evt-chain-next", 10_000, AppEventKind::FocusCompleted);
        input.origin = EventOrigin::Automation { rule_id: "first".to_owned(), depth: 1 };

        let result = engine.evaluate(&rules, &input);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].chain_depth, 2);
    }
}
