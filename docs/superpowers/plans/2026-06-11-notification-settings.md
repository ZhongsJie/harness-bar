# Notification Settings Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a Settings notification toggle backed by persisted user preference and macOS permission checks.

**Architecture:** Persist a `notifications_enabled` boolean in SQLite and expose it through focused Tauri commands. The hook notification path reads the preference before delivery, and the native macOS bridge remains the source of truth for real system permission. The React Settings dialog renders the backend-returned state and never shows extra permission text.

**Tech Stack:** Tauri 2, Rust, sqlx SQLite, Objective-C UserNotifications bridge, React, TypeScript, Vitest.

---

## File Structure

- Modify `src-tauri/src/storage.rs`
  - Add an `app_preferences` table in the existing hand-written migration.
  - Add `notification_preference_enabled()` and `set_notification_preference_enabled()` methods.

- Modify `src-tauri/src/macos_notifications.rs`
  - Expose `request_authorization()`.
  - Expose `system_status_is_usable()` and `delivery_status_keeps_notifications_enabled()`.

- Modify `src-tauri/src/commands.rs`
  - Add serializable `NotificationPreferencesView`.
  - Add `get_notification_preferences` and `set_notifications_enabled` commands.

- Modify `src-tauri/src/lib.rs`
  - Register the new Tauri commands.

- Modify `src-tauri/src/hook_server.rs`
  - Make notification dispatch async so it can read/write storage preference.
  - Respect `notifications_enabled` before sending.
  - Add `force` to debug notification request.

- Modify `src/App.tsx`
  - Add notification preference state and command calls.
  - Replace static Settings Notifications text with a toggle.

- Modify `src/styles.css`
  - Add compact native-style switch styles.

- Modify tests:
  - `src-tauri/tests/storage_repo.rs`
  - `src-tauri/tests/codex_hook.rs`
  - `src/App.test.tsx`

---

### Task 1: Persist Notification Preference

**Files:**
- Modify: `src-tauri/src/storage.rs`
- Test: `src-tauri/tests/storage_repo.rs`

- [ ] **Step 1: Write failing storage tests**

Add these tests to `src-tauri/tests/storage_repo.rs`:

```rust
#[tokio::test]
async fn notification_preference_defaults_to_off() {
    let storage = Storage::in_memory().await.unwrap();

    assert!(!storage.notification_preference_enabled().await.unwrap());
}

#[tokio::test]
async fn notification_preference_can_be_enabled_and_disabled() {
    let storage = Storage::in_memory().await.unwrap();

    storage
        .set_notification_preference_enabled(true)
        .await
        .unwrap();
    assert!(storage.notification_preference_enabled().await.unwrap());

    storage
        .set_notification_preference_enabled(false)
        .await
        .unwrap();
    assert!(!storage.notification_preference_enabled().await.unwrap());
}
```

- [ ] **Step 2: Run tests to verify failure**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml notification_preference --test storage_repo
```

Expected: FAIL with missing methods on `Storage`.

- [ ] **Step 3: Add the preference table migration**

In `Storage::migrate`, extend the initial SQL block in `src-tauri/src/storage.rs` with:

```rust
            CREATE TABLE IF NOT EXISTS app_preferences (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
```

Place it after `codex_task_token_usages` and before index creation.

- [ ] **Step 4: Add storage methods**

Add these methods inside `impl Storage` in `src-tauri/src/storage.rs`:

```rust
    pub async fn notification_preference_enabled(&self) -> Result<bool> {
        let value = sqlx::query("SELECT value FROM app_preferences WHERE key = 'notifications_enabled'")
            .fetch_optional(&self.pool)
            .await?
            .and_then(|row| row.try_get::<String, _>("value").ok());
        Ok(matches!(value.as_deref(), Some("true")))
    }

    pub async fn set_notification_preference_enabled(&self, enabled: bool) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO app_preferences (key, value, updated_at)
            VALUES ('notifications_enabled', ?, ?)
            ON CONFLICT(key) DO UPDATE SET
                value = excluded.value,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(if enabled { "true" } else { "false" })
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }
```

`Utc` and `Row` are already imported in this file.

- [ ] **Step 5: Run storage tests**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml notification_preference --test storage_repo
```

Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add src-tauri/src/storage.rs src-tauri/tests/storage_repo.rs
git commit -m "Add notification preference storage"
```

---

### Task 2: Add Notification Preference Commands

**Files:**
- Modify: `src-tauri/src/macos_notifications.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/tests/app_summary.rs`

- [ ] **Step 1: Write command helper tests**

Add unit-level async tests to `src-tauri/tests/app_summary.rs`:

```rust
#[tokio::test]
async fn notification_preferences_default_to_disabled() {
    let storage = Storage::in_memory().await.unwrap();
    let view = harness_bar::commands::notification_preferences_from_storage(&storage)
        .await
        .unwrap();

    assert!(!view.enabled);
}

#[tokio::test]
async fn disabling_notifications_persists_off() {
    let storage = Storage::in_memory().await.unwrap();
    storage
        .set_notification_preference_enabled(true)
        .await
        .unwrap();

    let view = harness_bar::commands::set_notifications_enabled_in_storage(&storage, false)
        .await
        .unwrap();

    assert!(!view.enabled);
    assert!(!storage.notification_preference_enabled().await.unwrap());
}
```

- [ ] **Step 2: Run tests to verify failure**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml notification_preferences --test app_summary
```

Expected: FAIL with missing helper functions and view type.

- [ ] **Step 3: Expose native authorization request and status helpers**

In `src-tauri/src/macos_notifications.rs`, add this import:

```rust
use serde::Serialize;
```

Update `NotificationSystemStatus` so command responses can serialize it:

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationSystemStatus {
    pub authorization_status: String,
    pub alert_setting: String,
    pub notification_center_setting: String,
}
```

Add the missing FFI declaration:

```rust
    fn harness_notifications_request_authorization() -> bool;
```

Add these public helpers:

```rust
pub fn request_authorization() -> bool {
    #[cfg(target_os = "macos")]
    {
        unsafe { harness_notifications_request_authorization() }
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

pub fn system_status_is_usable(status: &NotificationSystemStatus) -> bool {
    matches!(
        status.authorization_status.as_str(),
        "authorized" | "provisional"
    )
}

pub fn delivery_status_keeps_notifications_enabled(status: NotificationDeliveryStatus) -> bool {
    matches!(status, NotificationDeliveryStatus::Queued)
}
```

- [ ] **Step 4: Add command view and pure helpers**

In `src-tauri/src/commands.rs`, import the notification status type:

```rust
use crate::macos_notifications::NotificationSystemStatus;
```

Add:

```rust
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationPreferencesView {
    pub enabled: bool,
    pub system_status: NotificationSystemStatus,
}

pub async fn notification_preferences_from_storage(
    storage: &Storage,
) -> anyhow::Result<NotificationPreferencesView> {
    let mut enabled = storage.notification_preference_enabled().await?;
    let system_status = crate::macos_notifications::system_status();
    if enabled && !crate::macos_notifications::system_status_is_usable(&system_status) {
        storage.set_notification_preference_enabled(false).await?;
        enabled = false;
    }
    Ok(NotificationPreferencesView {
        enabled,
        system_status,
    })
}

pub async fn set_notifications_enabled_in_storage(
    storage: &Storage,
    enabled: bool,
) -> anyhow::Result<NotificationPreferencesView> {
    if !enabled {
        storage.set_notification_preference_enabled(false).await?;
        return notification_preferences_from_storage(storage).await;
    }

    let initial_status = crate::macos_notifications::system_status();
    let permitted = crate::macos_notifications::system_status_is_usable(&initial_status)
        || crate::macos_notifications::request_authorization();
    let final_status = crate::macos_notifications::system_status();
    let final_enabled =
        permitted && crate::macos_notifications::system_status_is_usable(&final_status);
    storage
        .set_notification_preference_enabled(final_enabled)
        .await?;
    Ok(NotificationPreferencesView {
        enabled: final_enabled,
        system_status: final_status,
    })
}
```

- [ ] **Step 5: Add Tauri commands**

In `src-tauri/src/commands.rs`, add:

```rust
#[tauri::command]
pub async fn get_notification_preferences(
    state: State<'_, AppState>,
) -> Result<NotificationPreferencesView, String> {
    notification_preferences_from_storage(&state.storage)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn set_notifications_enabled(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<NotificationPreferencesView, String> {
    set_notifications_enabled_in_storage(&state.storage, enabled)
        .await
        .map_err(|error| error.to_string())
}
```

- [ ] **Step 6: Register commands**

In `src-tauri/src/lib.rs`, add both commands to `tauri::generate_handler!`:

```rust
            commands::get_notification_preferences,
            commands::set_notifications_enabled,
```

- [ ] **Step 7: Run command tests**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml notification_preferences --test app_summary
```

Expected: PASS.

- [ ] **Step 8: Commit**

```bash
git add src-tauri/src/macos_notifications.rs src-tauri/src/commands.rs src-tauri/src/lib.rs src-tauri/tests/app_summary.rs
git commit -m "Add notification preference commands"
```

---

### Task 3: Gate Hook Notifications and Debug Endpoint

**Files:**
- Modify: `src-tauri/src/hook_server.rs`
- Test: `src-tauri/tests/codex_hook.rs`

- [ ] **Step 1: Write hook preference tests**

Add focused tests to `src-tauri/tests/codex_hook.rs` that exercise the storage gate without requiring macOS delivery:

```rust
#[tokio::test]
async fn notification_gate_defaults_to_skipped_when_preference_is_off() {
    let storage = Storage::in_memory().await.unwrap();
    let notification = SystemNotification {
        title: "Codex finished".to_owned(),
        body: "Done".to_owned(),
        session_id: Some("session-1".to_owned()),
        event_id: "event-1".to_owned(),
        kind: "task_completed".to_owned(),
    };

    let result = harness_bar::hook_server::notification_gate_for_test(&storage, &notification)
        .await
        .unwrap();

    assert_eq!(result, "disabled");
}

#[tokio::test]
async fn notification_gate_allows_when_preference_is_on() {
    let storage = Storage::in_memory().await.unwrap();
    storage
        .set_notification_preference_enabled(true)
        .await
        .unwrap();
    let notification = SystemNotification {
        title: "Codex finished".to_owned(),
        body: "Done".to_owned(),
        session_id: Some("session-1".to_owned()),
        event_id: "event-1".to_owned(),
        kind: "task_completed".to_owned(),
    };

    let result = harness_bar::hook_server::notification_gate_for_test(&storage, &notification)
        .await
        .unwrap();

    assert_eq!(result, "enabled");
}
```

Ensure the test imports `SystemNotification`:

```rust
use harness_bar::notifications::{
    intervention_from_event, system_notification_from_event, NotificationAction, SystemNotification,
};
```

- [ ] **Step 2: Run tests to verify failure**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml notification_gate --test codex_hook
```

Expected: FAIL with missing `notification_gate_for_test`.

- [ ] **Step 3: Add a small gate result type**

In `src-tauri/src/hook_server.rs`, add:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NotificationGate {
    Disabled,
    Enabled,
}

impl NotificationGate {
    fn as_str(self) -> &'static str {
        match self {
            NotificationGate::Disabled => "disabled",
            NotificationGate::Enabled => "enabled",
        }
    }
}
```

- [ ] **Step 4: Add storage-backed gate helper**

In `src-tauri/src/hook_server.rs`, add:

```rust
async fn notification_gate(
    storage: &Storage,
    _notification: &crate::notifications::SystemNotification,
) -> anyhow::Result<NotificationGate> {
    if storage.notification_preference_enabled().await? {
        Ok(NotificationGate::Enabled)
    } else {
        Ok(NotificationGate::Disabled)
    }
}

#[doc(hidden)]
pub async fn notification_gate_for_test(
    storage: &Storage,
    notification: &crate::notifications::SystemNotification,
) -> anyhow::Result<&'static str> {
    Ok(notification_gate(storage, notification).await?.as_str())
}
```

- [ ] **Step 5: Convert hook notification path to async**

Change `notify_event_if_needed` in `src-tauri/src/hook_server.rs` from sync to async:

```rust
async fn notify_event_if_needed(
    app_handle: Option<&AppHandle<Wry>>,
    storage: &Storage,
    event: &crate::models::CodexHookEvent,
) {
```

Update the call site in `receive_provider_hook`:

```rust
    notify_event_if_needed(state.app_handle.as_ref(), &state.storage, &event).await;
```

- [ ] **Step 6: Apply the preference gate before delivery**

Replace the body after notification creation in `notify_event_if_needed` with:

```rust
    match notification_gate(storage, &notification).await {
        Ok(NotificationGate::Enabled) => {}
        Ok(NotificationGate::Disabled) => {
            eprintln!("[harness-bar] notification skipped: notifications disabled");
            return;
        }
        Err(error) => {
            eprintln!("[harness-bar] notification skipped: preference read failed: {error}");
            return;
        }
    }

    match crate::macos_notifications::show(&notification) {
        crate::macos_notifications::NotificationDeliveryStatus::Queued => {
            eprintln!("[harness-bar] notification queued ok")
        }
        crate::macos_notifications::NotificationDeliveryStatus::NotAppBundle => {
            eprintln!("[harness-bar] notification skipped: current process is not an app bundle");
            let _ = storage.set_notification_preference_enabled(false).await;
        }
        crate::macos_notifications::NotificationDeliveryStatus::PermissionNotGranted => {
            eprintln!("[harness-bar] notification skipped: permission not granted");
            let _ = storage.set_notification_preference_enabled(false).await;
        }
        crate::macos_notifications::NotificationDeliveryStatus::SettingsUnavailable => {
            eprintln!("[harness-bar] notification skipped: settings unavailable");
            let _ = storage.set_notification_preference_enabled(false).await;
        }
        crate::macos_notifications::NotificationDeliveryStatus::Unsupported => {
            eprintln!("[harness-bar] notification skipped: unsupported platform");
            let _ = storage.set_notification_preference_enabled(false).await;
        }
    }
```

- [ ] **Step 7: Add `force` to debug endpoint request**

Modify `DebugNotificationRequest` in `src-tauri/src/hook_server.rs`:

```rust
    force: Option<bool>,
```

Before calling `macos_notifications::show`, gate non-forced requests. Replace the current `let delivery_status = ...` assignment with:

```rust
    let delivery_status = if state.app_handle.is_none() {
        eprintln!("[harness-bar] debug notification skipped: no app_handle");
        "no_app_handle"
    } else if payload.force != Some(true)
        && !state
            .storage
            .notification_preference_enabled()
            .await
            .unwrap_or(false)
    {
        eprintln!("[harness-bar] debug notification skipped: notifications disabled");
        "disabled_by_preference"
    } else {
        match crate::macos_notifications::show(&notification) {
            crate::macos_notifications::NotificationDeliveryStatus::Queued => {
                eprintln!("[harness-bar] debug notification queued ok");
                "queued"
            }
            crate::macos_notifications::NotificationDeliveryStatus::NotAppBundle => {
                eprintln!(
                    "[harness-bar] debug notification skipped: current process is not an app bundle"
                );
                "skipped_not_app_bundle"
            }
            crate::macos_notifications::NotificationDeliveryStatus::PermissionNotGranted => {
                eprintln!("[harness-bar] debug notification skipped: permission not granted");
                "permission_not_granted"
            }
            crate::macos_notifications::NotificationDeliveryStatus::SettingsUnavailable => {
                eprintln!("[harness-bar] debug notification skipped: settings unavailable");
                "settings_unavailable"
            }
            crate::macos_notifications::NotificationDeliveryStatus::Unsupported => {
                eprintln!("[harness-bar] debug notification skipped: unsupported platform");
                "unsupported"
            }
        }
    };
```

Do not request system permission for the non-forced disabled case.

If the forced debug delivery returns a status that means notifications cannot be delivered, also write the preference off:

```rust
    if payload.force == Some(true)
        && matches!(
            delivery_status,
            "permission_not_granted"
                | "settings_unavailable"
                | "unsupported"
                | "skipped_not_app_bundle"
        )
    {
        let _ = state
            .storage
            .set_notification_preference_enabled(false)
            .await;
    }
```

- [ ] **Step 8: Run hook tests**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml notification_gate --test codex_hook
```

Expected: PASS.

- [ ] **Step 9: Commit**

```bash
git add src-tauri/src/hook_server.rs src-tauri/tests/codex_hook.rs
git commit -m "Respect notification preference in hooks"
```

---

### Task 4: Add Settings Toggle UI

**Files:**
- Modify: `src/App.tsx`
- Modify: `src/styles.css`
- Test: `src/App.test.tsx`

- [ ] **Step 1: Add frontend tests**

Add tests to `src/App.test.tsx`:

```tsx
test("settings renders notification toggle from backend preference", async () => {
  invokeMock.mockImplementation(async (command?: string) => {
    if (command === "get_notification_preferences") {
      return {
        enabled: true,
        systemStatus: {
          authorizationStatus: "authorized",
          alertSetting: "enabled",
          notificationCenterSetting: "enabled",
        },
      };
    }
    return summaryResponse;
  });

  render(<App />);

  fireEvent.click(await screen.findByRole("button", { name: "Settings…" }));
  const toggle = await screen.findByRole("switch", { name: "Notifications" });

  expect(toggle).toBeChecked();
  expect(invokeMock).toHaveBeenCalledWith("get_notification_preferences");
});

test("settings notification toggle returns off when enable is rejected", async () => {
  invokeMock.mockImplementation(async (command?: string, args?: unknown) => {
    if (command === "get_notification_preferences") {
      return {
        enabled: false,
        systemStatus: {
          authorizationStatus: "not_determined",
          alertSetting: "not_supported",
          notificationCenterSetting: "not_supported",
        },
      };
    }
    if (command === "set_notifications_enabled") {
      expect(args).toEqual({ enabled: true });
      return {
        enabled: false,
        systemStatus: {
          authorizationStatus: "denied",
          alertSetting: "disabled",
          notificationCenterSetting: "disabled",
        },
      };
    }
    return summaryResponse;
  });

  render(<App />);

  fireEvent.click(await screen.findByRole("button", { name: "Settings…" }));
  const toggle = await screen.findByRole("switch", { name: "Notifications" });
  fireEvent.click(toggle);

  await waitFor(() => expect(toggle).not.toBeChecked());
  expect(screen.queryByText(/System Settings/i)).not.toBeInTheDocument();
});
```

- [ ] **Step 2: Run tests to verify failure**

Run:

```bash
npm test -- --run src/App.test.tsx -t "settings notification"
```

Expected: FAIL because no switch or notification commands exist in the UI.

- [ ] **Step 3: Add frontend types and state**

In `src/App.tsx`, add:

```tsx
interface NotificationSystemStatus {
  authorizationStatus: string;
  alertSetting: string;
  notificationCenterSetting: string;
}

interface NotificationPreferences {
  enabled: boolean;
  systemStatus: NotificationSystemStatus;
}
```

Inside `App`, add state:

```tsx
  const [notificationPreferences, setNotificationPreferences] =
    useState<NotificationPreferences | null>(null);
  const [isNotificationTogglePending, setIsNotificationTogglePending] = useState(false);
```

- [ ] **Step 4: Load preferences when Settings opens**

In `src/App.tsx`, add this effect:

```tsx
  useEffect(() => {
    if (!isSettingsOpen) return;
    let cancelled = false;

    async function loadNotificationPreferences() {
      try {
        const preferences = await invoke<NotificationPreferences>("get_notification_preferences");
        if (!cancelled) {
          setNotificationPreferences(preferences);
        }
      } catch {
        if (!cancelled) {
          setNotificationPreferences({
            enabled: false,
            systemStatus: {
              authorizationStatus: "unknown",
              alertSetting: "unknown",
              notificationCenterSetting: "unknown",
            },
          });
        }
      }
    }

    void loadNotificationPreferences();
    return () => {
      cancelled = true;
    };
  }, [isSettingsOpen]);
```

- [ ] **Step 5: Add toggle handler**

In `src/App.tsx`, add:

```tsx
  const updateNotificationsEnabled = useCallback(async (enabled: boolean) => {
    setIsNotificationTogglePending(true);
    try {
      const preferences = await invoke<NotificationPreferences>("set_notifications_enabled", {
        enabled,
      });
      setNotificationPreferences(preferences);
    } catch {
      setNotificationPreferences((current) => ({
        enabled: false,
        systemStatus:
          current?.systemStatus ?? {
            authorizationStatus: "unknown",
            alertSetting: "unknown",
            notificationCenterSetting: "unknown",
          },
      }));
    } finally {
      setIsNotificationTogglePending(false);
    }
  }, []);
```

- [ ] **Step 6: Replace Settings Notifications row**

Replace the static Notifications row in `src/App.tsx` with:

```tsx
              <div>
                <span>Notifications</span>
                <button
                  aria-checked={notificationPreferences?.enabled ?? false}
                  aria-label="Notifications"
                  className="switchControl"
                  disabled={isNotificationTogglePending}
                  onClick={() =>
                    void updateNotificationsEnabled(!(notificationPreferences?.enabled ?? false))
                  }
                  role="switch"
                  type="button"
                >
                  <span />
                </button>
              </div>
```

- [ ] **Step 7: Add switch styles**

Add to `src/styles.css`:

```css
.switchControl {
  width: 34px;
  height: 20px;
  display: inline-flex;
  align-items: center;
  justify-content: flex-start;
  padding: 2px;
  border: 1px solid rgba(171, 184, 205, 0.28);
  border-radius: 999px;
  background: rgba(148, 163, 184, 0.22);
  cursor: default;
}

.switchControl span {
  width: 14px;
  height: 14px;
  border-radius: 50%;
  background: rgba(226, 232, 240, 0.88);
  transition: transform 120ms ease, background 120ms ease;
}

.switchControl[aria-checked="true"] {
  background: rgba(34, 197, 94, 0.35);
  border-color: rgba(74, 222, 128, 0.5);
}

.switchControl[aria-checked="true"] span {
  transform: translateX(14px);
  background: #34d399;
}

.switchControl:disabled {
  opacity: 0.62;
}
```

- [ ] **Step 8: Run frontend tests**

Run:

```bash
npm test -- --run src/App.test.tsx -t "settings notification"
```

Expected: PASS.

- [ ] **Step 9: Commit**

```bash
git add src/App.tsx src/styles.css src/App.test.tsx
git commit -m "Add notification toggle to settings"
```

---

### Task 5: Full Verification

**Files:**
- No new files expected.

- [ ] **Step 1: Run Rust tests**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

Expected: all Rust tests pass.

- [ ] **Step 2: Run frontend tests**

Run:

```bash
npm test -- --run
```

Expected: all Vitest tests pass.

- [ ] **Step 3: Run formatter**

Run:

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml
npm run build
```

Expected: Rust formatting succeeds and Vite build completes.

- [ ] **Step 4: Manual release-app notification check**

Build and run a release app:

```bash
make release
```

Launch the generated `.app`, open Settings, and toggle Notifications on.

Expected:

- If macOS grants permission, the switch stays on.
- If macOS denies permission or the app is not a valid bundle, the switch returns off.

- [ ] **Step 5: Debug endpoint checks**

With Notifications off:

```bash
curl -sS -X POST http://127.0.0.1:17382/debug/notification \
  -H 'content-type: application/json' \
  --data-binary '{"title":"Harness Bar notification test","body":"Preference gate test"}'
```

Expected: JSON includes `"ok":false` and `"deliveryStatus":"disabled_by_preference"`.

With force enabled:

```bash
curl -sS -X POST http://127.0.0.1:17382/debug/notification \
  -H 'content-type: application/json' \
  --data-binary '{"title":"Harness Bar notification test","body":"Forced notification test","force":true}'
```

Expected: JSON reports the raw macOS delivery status, such as `"queued"`, `"permission_not_granted"`, or `"skipped_not_app_bundle"`.

- [ ] **Step 6: Final commit if verification caused cleanup changes**

If formatter or build-related fixes changed files, stage the exact files reported by `git status --short`:

```bash
git status --short
git add src-tauri/src/commands.rs src-tauri/src/hook_server.rs src-tauri/src/lib.rs src-tauri/src/macos_notifications.rs src-tauri/src/storage.rs src/App.tsx src/App.test.tsx src/styles.css
git commit -m "Verify notification settings"
```

If no files changed, do not create an empty commit.
