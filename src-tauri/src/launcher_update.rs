use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        if let Err(error) = install_available_update(app).await {
            eprintln!("Launcher update failed: {error}");
        }
    });
}

async fn install_available_update(app: AppHandle) -> tauri_plugin_updater::Result<()> {
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(30))
        .build()?;

    if let Some(update) = updater.check().await? {
        update
            .restart_after_install(true)
            .download_and_install(|_, _| {}, || {})
            .await?;
    }
    Ok(())
}
