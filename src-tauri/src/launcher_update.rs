use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Shared by the silent startup update and the settings button, so two installs never overlap.
#[derive(Default)]
pub struct LauncherUpdateState {
    busy: AtomicBool,
    /// Update found by the last manual check, installed on the next button press.
    pending: Mutex<Option<Update>>,
}

struct BusyGuard<'a>(&'a AtomicBool);

impl<'a> BusyGuard<'a> {
    fn acquire(flag: &'a AtomicBool) -> Result<Self, String> {
        flag.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map_err(|_| "Обновление лаунчера уже проверяется".to_owned())?;
        Ok(Self(flag))
    }
}

impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<LauncherUpdateState>();
        let Ok(_guard) = BusyGuard::acquire(&state.busy) else {
            return;
        };
        if let Err(error) = install_available_update(&app).await {
            eprintln!("Launcher update failed: {error}");
        }
    });
}

async fn find_update(app: &AppHandle) -> tauri_plugin_updater::Result<Option<Update>> {
    app.updater_builder()
        .timeout(REQUEST_TIMEOUT)
        .build()?
        .check()
        .await
}

async fn install_available_update(app: &AppHandle) -> tauri_plugin_updater::Result<()> {
    if let Some(update) = find_update(app).await? {
        update
            .restart_after_install(true)
            .download_and_install(|_, _| {}, || {})
            .await?;
    }
    Ok(())
}

/// Returns the newer version, or `None` when the launcher is up to date.
#[tauri::command]
pub async fn check_launcher_update(
    app: AppHandle,
    state: State<'_, LauncherUpdateState>,
) -> Result<Option<String>, String> {
    let _guard = BusyGuard::acquire(&state.busy)?;
    let update = find_update(&app)
        .await
        .map_err(|error| format!("Не удалось проверить обновления: {error}"))?;
    let version = update.as_ref().map(|update| update.version.clone());
    *lock_pending(&state)? = update;
    Ok(version)
}

/// Downloads and runs the installer found by the last check. On Windows the updater exits
/// the app to run the installer, so a successful call never returns.
#[tauri::command]
pub async fn install_launcher_update(
    state: State<'_, LauncherUpdateState>,
    on_progress: Channel<u8>,
) -> Result<(), String> {
    if cfg!(debug_assertions) {
        return Err("Обновление ставится только в установленный лаунчер".to_owned());
    }
    let _guard = BusyGuard::acquire(&state.busy)?;
    let update = lock_pending(&state)?
        .clone()
        .ok_or_else(|| "Сначала проверь обновления".to_owned())?;

    let mut downloaded = 0u64;
    let mut last_percent = None;
    update
        .restart_after_install(true)
        .download_and_install(
            |chunk, total| {
                downloaded += chunk as u64;
                if let Some(percent) = download_percent(downloaded, total) {
                    if last_percent != Some(percent) {
                        last_percent = Some(percent);
                        let _ = on_progress.send(percent);
                    }
                }
            },
            || {},
        )
        .await
        .map_err(|error| format!("Не удалось установить обновление: {error}"))
}

fn lock_pending<'a>(
    state: &'a LauncherUpdateState,
) -> Result<std::sync::MutexGuard<'a, Option<Update>>, String> {
    state
        .pending
        .lock()
        .map_err(|_| "Состояние обновления лаунчера повреждено".to_owned())
}

fn download_percent(downloaded: u64, total: Option<u64>) -> Option<u8> {
    let total = total.filter(|total| *total > 0)?;
    Some((downloaded.saturating_mul(100) / total).min(100) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_percent_needs_known_size() {
        assert_eq!(download_percent(10, None), None);
        assert_eq!(download_percent(10, Some(0)), None);
        assert_eq!(download_percent(0, Some(200)), Some(0));
        assert_eq!(download_percent(101, Some(200)), Some(50));
        assert_eq!(download_percent(300, Some(200)), Some(100));
    }

    #[test]
    fn busy_guard_blocks_second_run_until_dropped() {
        let flag = AtomicBool::new(false);
        let guard = BusyGuard::acquire(&flag).expect("first run");
        assert!(BusyGuard::acquire(&flag).is_err());
        drop(guard);
        assert!(BusyGuard::acquire(&flag).is_ok());
    }
}
