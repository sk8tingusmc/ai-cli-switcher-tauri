use tauri::{AppHandle, Emitter, State};
use tracing::{error, info};

use crate::error::AppError;
use crate::state::AppState;

#[tauri::command]
pub async fn create_pty_session(
    cli_type: String,
    working_dir: Option<String>,
    bypass_mode: bool,
    llm_model: Option<String>,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<String, AppError> {
    let wsl_available = *state.wsl_available.read().await;

    let (session_id, mut rx) = state
        .pty_manager
        .write()
        .await
        .create_session(&cli_type, working_dir, bypass_mode, wsl_available, llm_model)
        .await
        .map_err(|e| AppError::Pty(e.to_string()))?;

    // Spawn task to forward PTY output to frontend
    let session_id_clone = session_id.clone();
    let cli_type_clone = cli_type.clone();

    info!("Starting PTY event forwarder for session {}", session_id);

    tokio::spawn(async move {
        info!("PTY event forwarder spawned for {}", session_id_clone);

        // Small delay to allow frontend to set up event listeners
        // This prevents race condition where data is emitted before listeners are ready
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        loop {
            match rx.recv().await {
                Ok(data) => {
                    info!("PTY forwarder received {} bytes for {}", data.len(), session_id_clone);

                    // Emit to session-specific event
                    // In Tauri 2.0, Vec<u8> serializes as base64 by default
                    // So we explicitly convert to Vec<i32> for JSON array serialization
                    let data_as_numbers: Vec<i32> = data.iter().map(|&b| b as i32).collect();

                    let event_name = format!("pty-data:{}", session_id_clone);
                    if let Err(e) = app_handle.emit(&event_name, &data_as_numbers) {
                        error!("Failed to emit PTY data to {}: {}", event_name, e);
                    } else {
                        info!("PTY emitted {} bytes to {}", data.len(), event_name);
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                    info!("PTY channel closed for {}", session_id_clone);
                    break;
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                    // Receiver fell behind, log and continue
                    error!("PTY receiver lagged by {} messages", n);
                }
            }
        }

        // Notify disconnection
        info!("PTY session {} disconnected, emitting exit event", session_id_clone);
        let _ = app_handle.emit(&format!("pty-exit:{}", cli_type_clone), ());
    });

    // Update session state
    let mut sessions = state.sessions.write().await;
    if let Some(session) = sessions.get_mut(&cli_type) {
        session.pty_session_id = Some(session_id.clone());
        session.is_connected = true;
    }

    info!(
        "Created PTY session {} for CLI {}",
        session_id, cli_type
    );

    Ok(session_id)
}

#[tauri::command]
pub async fn write_to_pty(
    session_id: String,
    data: Vec<u8>,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    // Validate input
    if data.len() > 1_000_000 {
        return Err(AppError::InvalidInput("Data too large".to_string()));
    }

    state
        .pty_manager
        .read()
        .await
        .write_to_session(&session_id, &data)
        .await
        .map_err(|e| AppError::Pty(e.to_string()))?;

    Ok(())
}

#[tauri::command]
pub async fn resize_pty(
    session_id: String,
    cols: u16,
    rows: u16,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    state
        .pty_manager
        .read()
        .await
        .resize_session(&session_id, cols, rows)
        .await
        .map_err(|e| AppError::Pty(e.to_string()))?;

    Ok(())
}

#[tauri::command]
pub async fn kill_pty_session(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    state
        .pty_manager
        .write()
        .await
        .kill_session(&session_id)
        .await
        .map_err(|e| AppError::Pty(e.to_string()))?;

    Ok(())
}

/// Poll for PTY data - alternative to events for more reliable data transfer
#[tauri::command]
pub async fn poll_pty_data(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<i32>, AppError> {
    let manager = state.pty_manager.read().await;

    // Drain all buffered data from the session
    if let Some(data) = manager.drain_session_buffer(&session_id).await {
        // Convert to i32 array for JSON serialization
        let data_as_numbers: Vec<i32> = data.iter().map(|&b| b as i32).collect();
        Ok(data_as_numbers)
    } else {
        Ok(vec![])
    }
}
