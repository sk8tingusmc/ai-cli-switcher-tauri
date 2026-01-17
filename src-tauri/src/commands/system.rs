use serde::Serialize;
use std::path::PathBuf;
use tauri::State;
use tracing::info;

use crate::error::AppError;
use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub platform: String,
    pub arch: String,
    pub os_version: String,
    pub home_dir: Option<String>,
    pub config_dir: Option<String>,
    pub wsl_available: bool,
}

#[tauri::command]
pub async fn select_directory(app_handle: tauri::AppHandle) -> Result<Option<String>, AppError> {
    use tauri_plugin_dialog::DialogExt;

    let (tx, rx) = tokio::sync::oneshot::channel();

    app_handle
        .dialog()
        .file()
        .set_title("Select Project Directory")
        .pick_folder(move |folder_path| {
            let _ = tx.send(folder_path.map(|p| p.to_string()));
        });

    match rx.await {
        Ok(path) => Ok(path),
        Err(_) => Ok(None),
    }
}

#[tauri::command]
pub async fn open_logs_dir() -> Result<(), AppError> {
    let log_dir = dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".ai-cli-switcher")
        .join("logs");

    // Create if not exists
    std::fs::create_dir_all(&log_dir)?;

    // Open in file manager
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(&log_dir)
            .spawn()
            .map_err(|e| AppError::Io(e.to_string()))?;
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&log_dir)
            .spawn()
            .map_err(|e| AppError::Io(e.to_string()))?;
    }

    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(&log_dir)
            .spawn()
            .map_err(|e| AppError::Io(e.to_string()))?;
    }

    Ok(())
}

#[tauri::command]
pub async fn clear_logs() -> Result<(), AppError> {
    let log_dir = dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".ai-cli-switcher")
        .join("logs");

    if log_dir.exists() {
        for entry in std::fs::read_dir(&log_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() && path.extension().map_or(false, |e| e == "log") {
                std::fs::remove_file(path)?;
            }
        }
        info!("Cleared all log files");
    }

    Ok(())
}

#[tauri::command]
pub async fn export_conversation(
    cli_type: String,
    content: String,
    app_handle: tauri::AppHandle,
) -> Result<Option<String>, AppError> {
    use tauri_plugin_dialog::DialogExt;

    let timestamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let default_name = format!("{}_conversation_{}.md", cli_type, timestamp);

    let (tx, rx) = tokio::sync::oneshot::channel();
    let content_clone = content.clone();

    app_handle
        .dialog()
        .file()
        .set_title("Export Conversation")
        .set_file_name(&default_name)
        .add_filter("Markdown", &["md"])
        .add_filter("Text", &["txt"])
        .save_file(move |file_path| {
            let result = file_path.map(|path| {
                let path_str = path.to_string();
                if let Err(e) = std::fs::write(path.as_path().unwrap(), &content_clone) {
                    tracing::error!("Failed to write file: {}", e);
                    return None;
                }
                Some(path_str)
            }).flatten();
            let _ = tx.send(result);
        });

    match rx.await {
        Ok(path) => Ok(path),
        Err(_) => Ok(None),
    }
}

#[tauri::command]
pub async fn get_system_info(state: State<'_, AppState>) -> Result<SystemInfo, AppError> {
    let wsl_available = *state.wsl_available.read().await;

    Ok(SystemInfo {
        platform: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        os_version: std::env::var("OS").unwrap_or_else(|_| "unknown".to_string()),
        home_dir: dirs::home_dir().map(|p| p.to_string_lossy().to_string()),
        config_dir: dirs::config_dir().map(|p| p.to_string_lossy().to_string()),
        wsl_available,
    })
}
