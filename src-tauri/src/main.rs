// Prevents additional console window on Windows in release
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
mod commands;
mod error;
mod pty;
mod security;
mod services;
mod state;
mod tools;
mod utils;

use state::AppState;
use tauri::Manager;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

fn main() {
    // Initialize logging
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "info".into()),
        ))
        .with(tracing_subscriber::fmt::layer())
        .init();

    tracing::info!("Starting AI CLI Switcher v2.0.0");

    tauri::Builder::default()
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_notification::init())
        .manage(AppState::new())
        .setup(|app| {
            let state = app.state::<AppState>();
            let app_handle = app.handle();

            // Initialize Tauri store
            let store = match tauri_plugin_store::StoreBuilder::new(app_handle, "settings.json".to_string())
                .build()
            {
                Ok(s) => s,
                Err(e) => {
                    tracing::error!("Failed to initialize store: {}", e);
                    return Err(Box::new(e) as Box<dyn std::error::Error>);
                }
            };

            // Initialize app state (creates default sessions)
            tauri::async_runtime::block_on(async {
                if let Err(e) = state.initialize().await {
                    tracing::error!("Failed to initialize app state: {}", e);
                }
            });

            // Load persisted state from store (overrides defaults)
            tauri::async_runtime::block_on(async {
                if let Err(e) = state.load_from_store(&store).await {
                    tracing::warn!("Failed to load state from store: {}", e);
                } else {
                    tracing::info!("Successfully loaded state from store");
                }
            });

            // Store the store in app data for later use
            app_handle.manage(std::sync::Arc::new(tokio::sync::Mutex::new(store)));

            // Check WSL availability on Windows
            #[cfg(target_os = "windows")]
            {
                let wsl_available = cli::detector::check_wsl_available();
                tauri::async_runtime::block_on(async {
                    *state.wsl_available.write().await = wsl_available;
                });
                tracing::info!("WSL available: {}", wsl_available);
            }

            // Detect installed CLIs
            tauri::async_runtime::block_on(async {
                let cli_status = cli::detector::detect_all_clis().await;
                tracing::info!("CLI detection complete: {:?}", cli_status);
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                let app_handle = window.app_handle();
                let state = app_handle.state::<AppState>();

                // Save state and cleanup team mode
                tauri::async_runtime::block_on(async {
                    // Get team mode supervisor if set
                    let team_mode_supervisor = state.team_mode_supervisor.read().await.clone();

                    if let Some(supervisor) = team_mode_supervisor {
                        tracing::info!("Cleaning up Team Mode for supervisor: {}", supervisor);

                        // Get the working directory for this CLI
                        let sessions = state.sessions.read().await;
                        if let Some(session) = sessions.clone().get(&supervisor) {
                            if let Some(working_dir) = &session.working_dir {
                                let working_path = std::path::Path::new(working_dir);

                                // Get instruction filename for this CLI
                                let instruction_file = services::team_mode::get_instruction_file(&supervisor);
                                let instruction_path = working_path.join(instruction_file);

                                // Remove Team Mode section from instruction file
                                if let Err(e) = services::team_mode::remove_team_mode_from_file(&instruction_path) {
                                    tracing::error!("Failed to remove Team Mode from {}: {}", instruction_path.display(), e);
                                } else {
                                    tracing::info!("Removed Team Mode from {}", instruction_path.display());
                                }

                                // If supervisor is Claude, also disable global instructions
                                if supervisor.to_lowercase().contains("claude") {
                                    if let Err(e) = services::team_mode::ensure_global_claude_instructions(false) {
                                        tracing::error!("Failed to remove global Claude instructions: {}", e);
                                    } else {
                                        tracing::info!("Removed global Claude instructions");
                                    }
                                }
                            }
                        }
                    }

                    // Save state to store
                    if let Some(store_arc) = app_handle.try_state::<std::sync::Arc<tokio::sync::Mutex<tauri_plugin_store::Store<tauri::Wry>>>>() {
                        let mut store = store_arc.lock().await;
                        if let Err(e) = state.save_to_store(&mut store).await {
                            tracing::error!("Failed to save state to store: {}", e);
                        } else {
                            tracing::info!("Saved state to store before exit");
                        }
                    }
                });
            }
        })
        .invoke_handler(tauri::generate_handler![
            // PTY commands
            commands::pty::create_pty_session,
            commands::pty::write_to_pty,
            commands::pty::resize_pty,
            commands::pty::kill_pty_session,
            commands::pty::poll_pty_data,
            // Session commands
            commands::session::get_all_sessions,
            commands::session::get_session,
            commands::session::update_session,
            commands::session::set_active_cli,
            commands::session::toggle_team_mode,
            commands::session::toggle_bypass_mode,
            commands::session::save_state,
            commands::session::set_team_mode_file,
            commands::session::detect_team_mode_from_files,
            // CLI commands
            commands::cli::get_cli_status,
            commands::cli::check_cli_auth,
            commands::cli::get_recent_directories,
            commands::cli::add_recent_directory,
            commands::cli::get_cli_install_info_cmd,
            commands::cli::install_cli,
            commands::cli::check_cli_installed_cmd,
            // LLM commands
            commands::llm::chat_with_llm,
            commands::llm::chat_with_tools,
            commands::llm::list_models,
            commands::llm::pull_model,
            commands::llm::get_ollama_status,
            commands::llm::cancel_request,
            // System commands
            commands::system::select_directory,
            commands::system::open_logs_dir,
            commands::system::clear_logs,
            commands::system::export_conversation,
            commands::system::get_system_info,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
