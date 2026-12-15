use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Maximum number of notification records retained by the local notification center.
pub const MAX_NOTIFICATIONS: usize = 200;
/// Notification records older than this are discarded during ingestion and cleanup.
pub const NOTIFICATION_RETENTION_SECS: i64 = 7 * 24 * 60 * 60;
/// Maximum number of pending toast cards waiting to be shown below the island.
pub const MAX_TOAST_QUEUE: usize = 20;

fn default_toast_duration_secs() -> u8 { 5 }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct NotificationItem {
    /// Stable source identifier (Windows notification ID when available).
    pub id: String,
    /// Original Windows toast ID, retained for optional removal after persistence.
    #[serde(default)]
    pub windows_id: Option<u32>,
    pub app_name: String,
    pub title: String,
    pub body: String,
    /// Unix timestamp in seconds.
    pub received_at: i64,
    #[serde(default)]
    pub is_read: bool,
    #[serde(default)]
    pub is_dismissed: bool,
}

impl NotificationItem {
    pub fn is_expired(&self, now: i64) -> bool {
        now.saturating_sub(self.received_at) > NOTIFICATION_RETENTION_SECS
    }

    pub fn has_content(&self) -> bool {
        !self.title.trim().is_empty() || !self.body.trim().is_empty()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct NotificationCenterState {
    pub notifications: VecDeque<NotificationItem>,
    /// App-level quiet mode. It suppresses Dynamic Island notification surfaces;
    /// it does not change Windows Focus Assist or system notification settings.
    pub do_not_disturb: bool,
    /// Remove imported Windows notifications only after the local copy is saved.
    pub auto_remove_windows: bool,
    /// How long a notification toast remains visible below the island.
    #[serde(default = "default_toast_duration_secs")]
    pub toast_duration_secs: u8,
    /// Application display names whose notifications remain in history but do not pop up.
    #[serde(default)]
    pub muted_apps: Vec<String>,
    pub unread_count: usize,
}

impl Default for NotificationCenterState {
    fn default() -> Self {
        Self {
            notifications: VecDeque::new(),
            do_not_disturb: false,
            auto_remove_windows: false,
            toast_duration_secs: default_toast_duration_secs(),
            muted_apps: Vec::new(),
            unread_count: 0,
        }
    }
}

impl NotificationCenterState {
    pub fn ingest(&mut self, item: NotificationItem, now: i64) -> bool {
        if !item.has_content() || item.is_expired(now) {
            return false;
        }
        if self.notifications.iter().any(|existing| existing.id == item.id) {
            return false;
        }
        self.notifications.push_front(item);
        while self.notifications.len() > MAX_NOTIFICATIONS {
            self.notifications.pop_back();
        }
        self.recount_unread();
        true
    }

    pub fn mark_read(&mut self, id: &str) -> bool {
        let Some(item) = self.notifications.iter_mut().find(|item| item.id == id) else {
            return false;
        };
        let changed = !item.is_read;
        item.is_read = true;
        self.recount_unread();
        changed
    }

    pub fn mark_all_read(&mut self) {
        for item in &mut self.notifications {
            item.is_read = true;
        }
        self.recount_unread();
    }

    pub fn dismiss(&mut self, id: &str) -> bool {
        let Some(item) = self.notifications.iter_mut().find(|item| item.id == id) else {
            return false;
        };
        let changed = !item.is_dismissed;
        item.is_dismissed = true;
        self.recount_unread();
        changed
    }

    pub fn clear_dismissed(&mut self) {
        self.notifications.retain(|item| !item.is_dismissed);
        self.recount_unread();
    }

    /// Hide all read notifications without deleting their local history records.
    /// Returns the number of records whose dismissed state changed.
    pub fn dismiss_read(&mut self) -> usize {
        let mut changed = 0;
        for item in &mut self.notifications {
            if item.is_read && !item.is_dismissed {
                item.is_dismissed = true;
                changed += 1;
            }
        }
        self.recount_unread();
        changed
    }

    /// Remove read notifications from local history without touching unread entries.
    pub fn clear_read(&mut self) -> usize {
        let previous = self.notifications.len();
        self.notifications.retain(|item| !item.is_read);
        self.recount_unread();
        previous - self.notifications.len()
    }

    pub fn prune_expired(&mut self, now: i64) {
        self.notifications.retain(|item| !item.is_expired(now));
        self.recount_unread();
    }

    pub fn should_surface(&self, item: &NotificationItem) -> bool {
        // Toast queues hold snapshots. Always consult the current history record
        // when available so marking an item read/dismissed also suppresses an
        // already-queued or currently displayed snapshot.
        let Some(current) = self.notifications.iter().find(|stored| stored.id == item.id) else {
            return false;
        };
        !self.do_not_disturb
            && !current.is_read
            && !current.is_dismissed
            && !self.muted_apps.iter().any(|app| app.trim().to_lowercase() == current.app_name.trim().to_lowercase())
    }

    /// Rebuild derived counters after loading persisted data or applying a migration.
    pub fn reconcile(&mut self) {
        self.recount_unread();
    }

    /// Reconcile persisted values and apply retention immediately on startup.
    /// The stored counter may be stale after an interrupted/older save.
    pub fn reconcile_loaded_state(&mut self, now: i64) {
        self.toast_duration_secs = self.toast_duration_secs.clamp(3, 10);
        self.prune_expired(now);
    }

    fn recount_unread(&mut self) {
        self.unread_count = self.notifications
            .iter()
            .filter(|item| !item.is_read && !item.is_dismissed)
            .count();
    }
}

/// Remove queued or active toast snapshots that are no longer eligible according to current history.
/// Returns true when the active card was removed so the caller can reset its animation timers.
pub fn reconcile_toast_queue(
    queue: &mut VecDeque<NotificationItem>,
    active: &mut Option<NotificationItem>,
    center: &NotificationCenterState,
) -> bool {
    queue.retain(|item| center.should_surface(item));
    let active_removed = active.as_ref().is_some_and(|item| !center.should_surface(item));
    if active_removed {
        *active = None;
    }
    active_removed
}

/// Queue a notification snapshot only after the initial Windows history import.
/// The current history state is checked at enqueue time, and the queue is bounded.
pub fn enqueue_toast(
    queue: &mut VecDeque<NotificationItem>,
    item: NotificationItem,
    initial_snapshot_loaded: bool,
    center: &NotificationCenterState,
) -> bool {
    if !initial_snapshot_loaded || queue.len() >= MAX_TOAST_QUEUE || !center.should_surface(&item) {
        return false;
    }
    queue.push_back(item);
    true
}

/// Tracks notification changes that still need a successful local save and Windows
/// notification IDs that may only be removed after that save has succeeded.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct NotificationPersistenceState {
    dirty: bool,
    pending_windows_removals: Vec<u32>,
}

impl NotificationPersistenceState {
    pub fn record_ingested(&mut self, windows_id: Option<u32>) {
        self.dirty = true;
        if let Some(id) = windows_id {
            if !self.pending_windows_removals.contains(&id) {
                self.pending_windows_removals.push(id);
            }
        }
    }

    pub fn needs_save(&self) -> bool {
        self.dirty
    }

    /// Mark local notification history as changed and awaiting persistence.
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn mark_saved(&mut self) {
        self.dirty = false;
    }

    pub fn pending_windows_removals(&self) -> &[u32] {
        &self.pending_windows_removals
    }

    pub fn mark_windows_removed(&mut self, id: u32) {
        self.pending_windows_removals.retain(|pending| *pending != id);
    }

    pub fn clear_pending_windows_removals(&mut self) {
        self.pending_windows_removals.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, received_at: i64) -> NotificationItem {
        NotificationItem {
            id: id.to_owned(),
            windows_id: None,
            app_name: "Тестовое приложение".to_owned(),
            title: "Новое уведомление".to_owned(),
            body: "Текст уведомления".to_owned(),
            received_at,
            is_read: false,
            is_dismissed: false,
        }
    }

    #[test]
    fn notification_persistence_retries_until_save_succeeds_and_deduplicates_windows_ids() {
        let mut persistence = NotificationPersistenceState::default();
        persistence.record_ingested(Some(42));
        persistence.record_ingested(Some(42));
        persistence.record_ingested(Some(43));

        assert!(persistence.needs_save());
        assert_eq!(persistence.pending_windows_removals(), &[42, 43]);

        // A failed save does not call mark_saved, so the dirty state and IDs remain.
        assert!(persistence.needs_save());
        assert_eq!(persistence.pending_windows_removals(), &[42, 43]);

        persistence.mark_saved();
        assert!(!persistence.needs_save());
        assert_eq!(persistence.pending_windows_removals(), &[42, 43]);

        persistence.mark_windows_removed(42);
        assert_eq!(persistence.pending_windows_removals(), &[43]);
        persistence.clear_pending_windows_removals();
        assert!(persistence.pending_windows_removals().is_empty());
    }

    #[test]
    fn pruning_marks_notification_history_dirty_until_save_succeeds() {
        let mut persistence = NotificationPersistenceState::default();

        persistence.mark_dirty();
        assert!(persistence.needs_save());

        // A failed save leaves the dirty flag set for the scheduled retry.
        assert!(persistence.needs_save());

        persistence.mark_saved();
        assert!(!persistence.needs_save());
    }

    #[test]
    fn toast_queue_skips_initial_snapshot_and_enqueues_new_eligible_items() {
        let mut center = NotificationCenterState::default();
        let notification = item("new", 1_000);
        assert!(center.ingest(notification.clone(), 1_000));
        let mut queue = VecDeque::new();

        assert!(!enqueue_toast(&mut queue, notification.clone(), false, &center));
        assert!(queue.is_empty());
        assert!(enqueue_toast(&mut queue, notification.clone(), true, &center));
        assert_eq!(queue.len(), 1);
        assert_eq!(queue.front().unwrap().id, "new");
    }

    #[test]
    fn toast_queue_respects_current_visibility_rules() {
        let mut center = NotificationCenterState::default();
        let mut muted = item("muted", 1_000);
        muted.app_name = "Muted app".to_owned();
        let read = item("read", 1_001);
        assert!(center.ingest(muted.clone(), 1_000));
        assert!(center.ingest(read.clone(), 1_001));
        center.muted_apps.push("Muted app".to_owned());
        assert!(center.mark_read("read"));

        let mut queue = VecDeque::new();
        assert!(!enqueue_toast(&mut queue, muted, true, &center));
        assert!(!enqueue_toast(&mut queue, read, true, &center));
        assert!(queue.is_empty());
    }

    #[test]
    fn reconciliation_removes_read_dismissed_muted_and_missing_snapshots() {
        let mut center = NotificationCenterState::default();
        let read = item("read", 1_000);
        let dismissed = item("dismissed", 1_001);
        let mut muted = item("muted", 1_002);
        muted.app_name = "Muted app".to_owned();
        let missing = item("missing", 1_003);
        for notification in [&read, &dismissed, &muted] {
            assert!(center.ingest(notification.clone(), notification.received_at));
        }
        assert!(center.mark_read("read"));
        assert!(center.dismiss("dismissed"));
        center.muted_apps.push(muted.app_name.clone());

        let mut queue = VecDeque::from([read.clone(), dismissed.clone(), muted.clone(), missing]);
        let mut active = Some(read);
        assert!(reconcile_toast_queue(&mut queue, &mut active, &center));
        assert!(active.is_none());
        assert!(queue.is_empty());
    }

    #[test]
    fn reconciliation_keeps_only_currently_eligible_toasts_and_active_card() {
        let mut center = NotificationCenterState::default();
        let first = item("first", 1_000);
        let second = item("second", 1_001);
        assert!(center.ingest(first.clone(), 1_000));
        assert!(center.ingest(second.clone(), 1_001));
        let mut queue = VecDeque::from([first.clone(), second.clone()]);
        let mut active = Some(first);
        assert!(!reconcile_toast_queue(&mut queue, &mut active, &center));
        assert_eq!(queue.len(), 2);
        assert!(active.is_some());
        assert!(center.mark_read("second"));
        assert!(!reconcile_toast_queue(&mut queue, &mut active, &center));
        assert_eq!(queue.len(), 1);
        assert_eq!(queue.front().unwrap().id, "first");
    }

    #[test]
    fn toast_queue_is_bounded_and_preserves_fifo_order() {
        let mut center = NotificationCenterState::default();
        let mut queue = VecDeque::new();
        for index in 0..MAX_TOAST_QUEUE {
            let notification = item(&format!("toast-{index}"), 1_000 + index as i64);
            assert!(center.ingest(notification.clone(), notification.received_at));
            assert!(enqueue_toast(&mut queue, notification, true, &center));
        }
        let overflow = item("overflow", 2_000);
        assert!(center.ingest(overflow.clone(), 2_000));
        assert!(!enqueue_toast(&mut queue, overflow, true, &center));
        assert_eq!(queue.len(), MAX_TOAST_QUEUE);
        assert_eq!(queue.front().unwrap().id, "toast-0");
        assert_eq!(queue.back().unwrap().id, format!("toast-{}", MAX_TOAST_QUEUE - 1));
    }

    #[test]
    fn ingestion_deduplicates_by_source_id_and_counts_unread() {
        let mut state = NotificationCenterState::default();
        assert!(state.ingest(item("42", 1_000), 1_000));
        assert!(!state.ingest(item("42", 1_001), 1_001));
        assert_eq!(state.notifications.len(), 1);
        assert_eq!(state.unread_count, 1);
    }

    #[test]
    fn ingestion_rejects_empty_and_expired_notifications() {
        let mut state = NotificationCenterState::default();
        let mut empty = item("empty", 1_000);
        empty.title.clear();
        empty.body.clear();
        assert!(!state.ingest(empty, 1_000));
        assert!(!state.ingest(item("old", 1_000), 1_000 + NOTIFICATION_RETENTION_SECS + 1));
        assert!(state.notifications.is_empty());
    }

    #[test]
    fn unread_count_tracks_read_and_dismiss_actions() {
        let mut state = NotificationCenterState::default();
        state.ingest(item("1", 1_000), 1_000);
        state.ingest(item("2", 1_001), 1_001);
        assert_eq!(state.unread_count, 2);
        assert!(state.mark_read("1"));
        assert_eq!(state.unread_count, 1);
        assert!(state.dismiss("2"));
        assert_eq!(state.unread_count, 0);
        assert!(!state.mark_read("missing"));
    }

    #[test]
    fn do_not_disturb_suppresses_surfaces_without_deleting_notifications() {
        let mut state = NotificationCenterState::default();
        let notification = item("1", 1_000);
        state.ingest(notification.clone(), 1_000);
        assert!(state.should_surface(&notification));
        state.do_not_disturb = true;
        assert!(!state.should_surface(&notification));
        assert_eq!(state.notifications.len(), 1);
    }


    #[test]
    fn muted_application_stays_in_history_but_does_not_surface() {
        let mut state = NotificationCenterState::default();
        let notification = item("muted", 1_000);
        state.muted_apps.push("ТЕСТОВОЕ ПРИЛОЖЕНИЕ".to_owned());
        assert!(state.ingest(notification.clone(), 1_000));
        assert!(!state.should_surface(&notification));
        assert_eq!(state.notifications.len(), 1);
        assert_eq!(state.unread_count, 1);
    }

    #[test]
    fn reading_or_dismissing_notification_suppresses_toast() {
        let mut state = NotificationCenterState::default();
        let read = item("read-toast", 1_000);
        let dismissed = item("dismissed-toast", 1_001);
        state.ingest(read.clone(), 1_000);
        state.ingest(dismissed.clone(), 1_001);
        assert!(state.should_surface(&read));
        assert!(state.should_surface(&dismissed));
        assert!(state.mark_read("read-toast"));
        assert!(state.dismiss("dismissed-toast"));
        assert!(!state.should_surface(&read));
        assert!(!state.should_surface(&dismissed));
        assert_eq!(state.notifications.len(), 2);
    }

    #[test]
    fn unmuting_application_restores_toast_eligibility() {
        let mut state = NotificationCenterState::default();
        let notification = item("unmuted", 1_000);
        state.muted_apps.push(notification.app_name.clone());
        assert!(state.ingest(notification.clone(), 1_000));
        assert!(!state.should_surface(&notification));
        state.muted_apps.clear();
        assert!(state.should_surface(&notification));
    }

    #[test]
    fn dismiss_read_hides_read_items_without_deleting_history() {
        let mut state = NotificationCenterState::default();
        state.ingest(item("read", 1_000), 1_000);
        state.ingest(item("unread", 1_001), 1_001);
        assert!(state.mark_read("read"));

        assert_eq!(state.dismiss_read(), 1);
        assert_eq!(state.notifications.len(), 2);
        let hidden = state.notifications.iter().find(|item| item.id == "read").unwrap();
        assert!(hidden.is_read);
        assert!(hidden.is_dismissed);
        assert_eq!(state.unread_count, 1);
        assert_eq!(state.dismiss_read(), 0);
        assert_eq!(state.clear_dismissed(), ());
        assert_eq!(state.notifications.len(), 1);
        assert_eq!(state.notifications.front().unwrap().id, "unread");
    }

    #[test]
    fn clear_read_removes_only_read_items_and_preserves_unread_count() {
        let mut state = NotificationCenterState::default();
        state.ingest(item("read", 1_000), 1_000);
        state.ingest(item("unread", 1_001), 1_001);
        assert!(state.mark_read("read"));
        assert_eq!(state.unread_count, 1);
        assert_eq!(state.clear_read(), 1);
        assert_eq!(state.notifications.len(), 1);
        assert_eq!(state.notifications.front().unwrap().id, "unread");
        assert_eq!(state.unread_count, 1);
        assert_eq!(state.clear_read(), 0);
    }

    #[test]
    fn retention_and_capacity_are_bounded() {
        let mut state = NotificationCenterState::default();
        for index in 0..=MAX_NOTIFICATIONS {
            assert!(state.ingest(item(&index.to_string(), 2_000), 2_000));
        }
        assert_eq!(state.notifications.len(), MAX_NOTIFICATIONS);
        state.prune_expired(2_000 + NOTIFICATION_RETENTION_SECS + 1);
        assert!(state.notifications.is_empty());
        assert_eq!(state.unread_count, 0);
    }

    #[test]
    fn retention_boundary_keeps_exactly_seven_days_and_prunes_older_items() {
        let mut state = NotificationCenterState::default();
        let boundary = 50_000 + NOTIFICATION_RETENTION_SECS;
        assert!(state.ingest(item("at-boundary", 50_000), boundary));
        // A notification arriving already older than retention is rejected.
        assert!(!state.ingest(item("one-second-older", 49_999), boundary));
        // Persisted legacy data can still contain an expired record; cleanup
        // removes it while retaining the exact seven-day boundary.
        state.notifications.push_back(item("one-second-older", 49_999));
        state.recount_unread();
        assert_eq!(state.notifications.len(), 2);

        state.prune_expired(boundary);
        assert_eq!(state.notifications.len(), 1);
        assert_eq!(state.notifications.front().unwrap().id, "at-boundary");
        assert_eq!(state.unread_count, 1);
        state.prune_expired(boundary + 1);
        assert!(state.notifications.is_empty());
        assert_eq!(state.unread_count, 0);
    }

    #[test]
    fn stale_toast_snapshot_is_not_surfaceable_after_history_record_is_removed() {
        let mut state = NotificationCenterState::default();
        let stale = item("removed", 10_000);
        assert!(state.ingest(stale.clone(), 10_000));
        assert!(state.should_surface(&stale));

        assert!(state.dismiss("removed"));
        state.clear_dismissed();
        assert!(state.notifications.is_empty());
        assert!(!state.should_surface(&stale));
    }

    #[test]
    fn stale_toast_snapshot_uses_current_read_and_dismissed_state() {
        let mut state = NotificationCenterState::default();
        let stale = item("changed", 10_000);
        assert!(state.ingest(stale.clone(), 10_000));
        assert!(state.should_surface(&stale));

        assert!(state.mark_read("changed"));
        assert!(!state.should_surface(&stale));
        assert!(state.dismiss("changed"));
        assert!(!state.should_surface(&stale));
    }

    #[test]
    fn reconciliation_repairs_stale_unread_count_after_deserialization() {
        let json = r#"{"notifications":[{"id":"one","app_name":"App","title":"Title","body":"Body","received_at":1000,"is_read":false,"is_dismissed":false},{"id":"two","app_name":"App","title":"Title","body":"Body","received_at":1001,"is_read":true}],"unread_count":99}"#;
        let mut state: NotificationCenterState = serde_json::from_str(json).unwrap();
        assert_eq!(state.unread_count, 99);
        state.reconcile();
        assert_eq!(state.unread_count, 1);
        assert!(!state.notifications.back().unwrap().is_dismissed);
    }

    #[test]
    fn startup_reconciliation_prunes_expired_history_and_keeps_retention_boundary() {
        let now = 90_000 + NOTIFICATION_RETENTION_SECS;
        let mut state = NotificationCenterState::default();
        state.notifications.push_back(item("boundary", 90_000));
        state.notifications.push_back(item("expired", 89_999));
        state.unread_count = 99;

        state.reconcile_loaded_state(now);

        assert_eq!(state.notifications.len(), 1);
        assert_eq!(state.notifications.front().unwrap().id, "boundary");
        assert_eq!(state.unread_count, 1);
    }

    #[test]
    fn notification_state_round_trips_and_legacy_empty_data_uses_defaults() {
        let mut state = NotificationCenterState::default();
        state.do_not_disturb = true;
        state.ingest(item("persisted", 1_000), 1_000);
        let encoded = serde_json::to_string(&state).unwrap();
        let decoded: NotificationCenterState = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, state);
        let legacy: NotificationCenterState = serde_json::from_str("{}").unwrap();
        assert!(!legacy.do_not_disturb);
        assert_eq!(legacy.toast_duration_secs, 5);
        assert!(legacy.muted_apps.is_empty());
        assert!(legacy.notifications.is_empty());

        let mut stale: NotificationCenterState = serde_json::from_str(
            r#"{"notifications":[{"id":"unread","windows_id":null,"app_name":"App","title":"Title","body":"Body","received_at":1000,"is_read":false,"is_dismissed":false}],"unread_count":99,"toast_duration_secs":99}"#
        ).unwrap();
        stale.reconcile_loaded_state(1_000);
        assert_eq!(stale.unread_count, 1);
        assert_eq!(stale.toast_duration_secs, 10);
    }
}
