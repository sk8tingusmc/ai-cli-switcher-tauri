use std::collections::HashMap;
use tauri::State;

use crate::cli::detector::{detect_all_clis, detect_cli, CLIStatus};
use crate::error::AppError;
use crate::services::cli_installer::{get_cli_install_info, check_cli_installed, install_cli_native, install_cli_wsl, InstallInfo, InstallResult};
use crate::state::AppState;

#[tauri::command]
pub async fn get_cli_status() -> Result<HashMap<String, CLIStatus>, AppError> {
    let statuses = detect_all_clis().await;
    Ok(statuses)
}

#[tauri::command]
pub async fn check_cli_auth(cli_type: String) -> Result<CLIStatus, AppError> {
    let status = detect_cli(&cli_type).await;
    Ok(status)
}

#[tauri::command]
pub async fn get_recent_directories(
    state: State<'_, AppState>,
) -> Result<Vec<String>, AppError> {
    let dirs = state.recent_directories.read().await;
    Ok(dirs.clone())
}

#[tauri::command]
pub async fn add_recent_directory(
    directory: String,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    state.add_recent_directory(directory).await;
    Ok(())
}

#[tauri::command]
pub async fn get_cli_install_info_cmd(cli_type: String) -> Result<InstallInfo, AppError> {
    Ok(get_cli_install_info(&cli_type))
}

#[tauri::command]
pub async fn install_cli(cli_type: String, prefer_native: bool) -> Result<InstallResult, AppError> {
    let result = if prefer_native {
        install_cli_native(&cli_type).await
    } else {
        install_cli_wsl(&cli_type).await
    };

    result.map_err(|e| AppError::Internal(e.to_string()))
}

#[tauri::command]
pub async fn check_cli_installed_cmd(cli_type: String) -> Result<bool, AppError> {
    Ok(check_cli_installed(&cli_type).await)
}
