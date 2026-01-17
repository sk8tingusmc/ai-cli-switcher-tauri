use std::collections::HashMap;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};
use tokio::sync::Mutex;

use crate::error::AppError;
use crate::state::{AppState, Session};

#[tauri::command]
pub async fn get_all_sessions(
    state: State<'_, AppState>,
) -> Result<HashMap<String, Session>, AppError> {
    let sessions = state.sessions.read().await;
    Ok(sessions.clone())
}

#[tauri::command]
pub async fn get_session(
    cli_type: String,
    state: State<'_, AppState>,
) -> Result<Option<Session>, AppError> {
    let sessions = state.sessions.read().await;
    Ok(sessions.get(&cli_type).cloned())
}

#[tauri::command]
pub async fn update_session(
    cli_type: String,
    bypass_mode: Option<bool>,
    working_dir: Option<String>,
    theme: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let mut sessions = state.sessions.write().await;

    if let Some(session) = sessions.get_mut(&cli_type) {
        if let Some(bypass) = bypass_mode {
            session.bypass_mode = bypass;
        }
        if let Some(dir) = working_dir {
            session.working_dir = Some(dir);
        }
        if let Some(theme_val) = theme {
            session.theme = Some(theme_val);
        }
    } else {
        return Err(AppError::SessionNotFound(cli_type));
    }

    Ok(())
}

#[tauri::command]
pub async fn set_active_cli(cli_type: String, state: State<'_, AppState>) -> Result<(), AppError> {
    // Update active CLI
    let mut active_cli = state.active_cli.write().await;
    *active_cli = cli_type.clone();

    // Update session states
    let mut sessions = state.sessions.write().await;
    for (id, session) in sessions.iter_mut() {
        session.is_active = id == &cli_type;
    }

    Ok(())
}

#[tauri::command]
pub async fn toggle_team_mode(
    cli_type: String,
    state: State<'_, AppState>,
) -> Result<Option<String>, AppError> {
    let mut supervisor = state.team_mode_supervisor.write().await;

    if supervisor.as_ref() == Some(&cli_type) {
        // Disable team mode
        *supervisor = None;
        Ok(None)
    } else {
        // Enable team mode with this CLI as supervisor
        *supervisor = Some(cli_type.clone());
        Ok(Some(cli_type))
    }
}

#[tauri::command]
pub async fn toggle_bypass_mode(
    cli_type: String,
    state: State<'_, AppState>,
) -> Result<bool, AppError> {
    let mut sessions = state.sessions.write().await;

    if let Some(session) = sessions.get_mut(&cli_type) {
        session.bypass_mode = !session.bypass_mode;
        Ok(session.bypass_mode)
    } else {
        Err(AppError::SessionNotFound(cli_type))
    }
}

// Helper function to save state to store (fire and forget)
// Currently unused - removed due to lifetime issues with State<'_, AppState>
// async fn save_state_async(app_handle: AppHandle, state: State<'_, AppState>) {
//     tokio::spawn(async move {
//         if let Some(store_arc) = app_handle.try_state::<Arc<Mutex<tauri_plugin_store::Store<tauri::Wry>>>>() {
//             let mut store = store_arc.lock().await;
//             if let Err(e) = state.save_to_store(&mut store).await {
//                 tracing::error!("Failed to save state to store: {}", e);
//             }
//         }
//     });
// }

#[tauri::command]
pub async fn save_state(
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    if let Some(store_arc) = app_handle.try_state::<Arc<Mutex<tauri_plugin_store::Store<tauri::Wry>>>>() {
        let mut store = store_arc.lock().await;
        state.save_to_store(&mut store).await
            .map_err(|e| AppError::Internal(e.to_string()))?;
        Ok(())
    } else {
        Err(AppError::Internal("Store not initialized".to_string()))
    }
}

#[tauri::command]
pub async fn set_team_mode_file(
    working_dir: String,
    enabled: bool,
    cli_type: String,
) -> Result<(), AppError> {
    use crate::services::team_mode;
    use std::path::PathBuf;

    let dir = PathBuf::from(&working_dir);
    let filename = team_mode::get_instruction_file(&cli_type);
    let file_path = dir.join(filename);

    if enabled {
        let content = team_mode::generate_team_mode_content(&cli_type, &working_dir, None);
        team_mode::add_team_mode_to_file(&file_path, &content)
            .map_err(|e| AppError::Internal(e.to_string()))?;

        // For Claude, also update global instructions
        if cli_type == "claude" {
            team_mode::ensure_global_claude_instructions(true)
                .map_err(|e| AppError::Internal(e.to_string()))?;
        }
    } else {
        team_mode::remove_team_mode_from_file(&file_path)
            .map_err(|e| AppError::Internal(e.to_string()))?;

        if cli_type == "claude" {
            team_mode::ensure_global_claude_instructions(false)
                .map_err(|e| AppError::Internal(e.to_string()))?;
        }
    }

    Ok(())
}

#[tauri::command]
pub async fn detect_team_mode_from_files(
    working_dir: String,
) -> Result<Option<String>, AppError> {
    use crate::services::team_mode;
    use std::path::PathBuf;

    let dir = PathBuf::from(&working_dir);
    Ok(team_mode::detect_supervisor_from_files(&dir))
}
