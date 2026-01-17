use anyhow::{Context, Result};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, Mutex};
use tracing::{error, info, warn};
use uuid::Uuid;

use crate::pty::session::PtySession;

pub struct PtyManager {
    /// Active PTY sessions indexed by session ID
    sessions: HashMap<String, Arc<Mutex<PtySession>>>,
}

impl PtyManager {
    pub fn new() -> Self {
        Self {
            sessions: HashMap::new(),
        }
    }

    /// Create a new PTY session for a CLI
    pub async fn create_session(
        &mut self,
        cli_type: &str,
        working_dir: Option<String>,
        bypass_mode: bool,
        wsl_available: bool,
        llm_model: Option<String>,
    ) -> Result<(String, broadcast::Receiver<Vec<u8>>)> {
        let session_id = Uuid::new_v4().to_string();

        // Determine command based on CLI type and platform
        let (command, args, env_vars) =
            self.build_cli_command(cli_type, bypass_mode, wsl_available, llm_model)?;

        // Create PTY session
        let session = PtySession::new(
            &session_id,
            cli_type,
            command,
            args,
            working_dir,
            env_vars,
        )?;

        let rx = session.subscribe();

        self.sessions
            .insert(session_id.clone(), Arc::new(Mutex::new(session)));

        info!(
            "Created PTY session {} for {} (total sessions: {})",
            session_id,
            cli_type,
            self.sessions.len()
        );

        Ok((session_id, rx))
    }

    /// Get a receiver for an existing session
    pub async fn get_session_receiver(&self, session_id: &str) -> Option<broadcast::Receiver<Vec<u8>>> {
        if let Some(session) = self.sessions.get(session_id) {
            let session = session.lock().await;
            Some(session.subscribe())
        } else {
            None
        }
    }

    /// Drain buffered output data from a session - used for polling
    pub async fn drain_session_buffer(&self, session_id: &str) -> Option<Vec<u8>> {
        if let Some(session) = self.sessions.get(session_id) {
            let session = session.lock().await;
            Some(session.drain_buffer().await)
        } else {
            None
        }
    }

    /// Write data to a PTY session
    pub async fn write_to_session(&self, session_id: &str, data: &[u8]) -> Result<()> {
        let session = self
            .sessions
            .get(session_id)
            .context("Session not found")?;

        session.lock().await.write(data).await?;
        Ok(())
    }

    /// Resize a PTY session
    pub async fn resize_session(&self, session_id: &str, cols: u16, rows: u16) -> Result<()> {
        let session = self
            .sessions
            .get(session_id)
            .context("Session not found")?;

        session.lock().await.resize(cols, rows).await?;
        Ok(())
    }

    /// Kill a PTY session
    pub async fn kill_session(&mut self, session_id: &str) -> Result<()> {
        if let Some(session) = self.sessions.remove(session_id) {
            session.lock().await.kill().await?;
            info!(
                "Killed PTY session {} (remaining sessions: {})",
                session_id,
                self.sessions.len()
            );
        } else {
            warn!("Attempted to kill non-existent session {}", session_id);
        }
        Ok(())
    }

    /// Kill all sessions for a specific CLI type
    pub async fn kill_cli_sessions(&mut self, cli_type: &str) -> Result<()> {
        let mut session_ids: Vec<String> = Vec::new();

        for (id, session) in self.sessions.iter() {
            let session = session.lock().await;
            if session.cli_type == cli_type {
                session_ids.push(id.clone());
            }
        }

        for session_id in session_ids {
            self.kill_session(&session_id).await?;
        }

        Ok(())
    }

    /// Get session by CLI type
    pub async fn get_session_by_cli(&self, cli_type: &str) -> Option<String> {
        for (id, session) in self.sessions.iter() {
            let session = session.lock().await;
            if session.cli_type == cli_type {
                return Some(id.clone());
            }
        }
        None
    }

    /// Check if a session is alive
    pub async fn is_session_alive(&self, session_id: &str) -> bool {
        if let Some(session) = self.sessions.get(session_id) {
            session.lock().await.is_alive().await
        } else {
            false
        }
    }

    /// Check if a native Windows CLI executable is available
    #[cfg(target_os = "windows")]
    fn is_native_cli_available(&self, cli_type: &str) -> bool {
        let exe_name = match cli_type {
            "claude" => "claude",
            "gemini" => "gemini",
            "ollama" => "ollama",
            "copilot" => "gh", // GitHub CLI with copilot extension
            "codex" => return false, // Codex is WSL-only
            _ => return false,
        };

        // Try to find the executable in PATH
        which::which(exe_name).is_ok()
    }

    /// Build native Windows command (not WSL)
    #[cfg(target_os = "windows")]
    fn build_native_windows_command(
        &self,
        cli_type: &str,
        bypass_mode: bool,
        llm_model: Option<&str>,
    ) -> Result<(String, Vec<String>, Option<Vec<(String, String)>>)> {
        let mut env_vars: Vec<(String, String)> = Vec::new();

        // Add common environment variables
        env_vars.push(("TERM".to_string(), "xterm-256color".to_string()));
        env_vars.push(("COLORTERM".to_string(), "truecolor".to_string()));

        // Build command based on CLI type
        let (program, args) = match cli_type {
            "claude" => {
                let args = if bypass_mode {
                    vec!["--dangerously-skip-permissions".to_string()]
                } else {
                    vec![]
                };
                ("claude".to_string(), args)
            }
            "gemini" => {
                let args = if bypass_mode {
                    vec!["--yolo".to_string()]
                } else {
                    vec![]
                };
                ("gemini".to_string(), args)
            }
            "ollama" => {
                let model = llm_model.unwrap_or("llama3.2");
                let args = vec!["run".to_string(), model.to_string()];
                ("ollama".to_string(), args)
            }
            "copilot" => {
                let mut args = vec!["copilot".to_string()];
                if bypass_mode {
                    args.push("--allow-all-tools".to_string());
                }
                ("gh".to_string(), args)
            }
            _ => {
                return Err(anyhow::anyhow!("Unknown or unsupported native CLI type: {}", cli_type));
            }
        };

        Ok((program, args, Some(env_vars)))
    }

    /// Build CLI command and args based on CLI type and platform
    fn build_cli_command(
        &self,
        cli_type: &str,
        bypass_mode: bool,
        wsl_available: bool,
        llm_model: Option<String>,
    ) -> Result<(String, Vec<String>, Option<Vec<(String, String)>>)> {
        let mut env_vars: Vec<(String, String)> = Vec::new();

        // Determine base command based on platform
        #[cfg(target_os = "windows")]
        let (base_command, is_wsl) = {
            // Prioritize native Windows CLI execution over WSL (except for codex)
            if cli_type != "codex" && self.is_native_cli_available(cli_type) {
                // Use native Windows CLI directly
                return self.build_native_windows_command(cli_type, bypass_mode, llm_model.as_deref());
            }

            // Fall back to WSL if available (or required for codex)
            if wsl_available {
                ("wsl.exe".to_string(), true)
            } else {
                ("powershell.exe".to_string(), false)
            }
        };

        #[cfg(not(target_os = "windows"))]
        let (base_command, is_wsl) = {
            // Use the user's default shell
            let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
            (shell, false)
        };

        let mut args = Vec::new();

        if is_wsl {
            // WSL mode - run CLI inside WSL
            // Specify distro and user explicitly to avoid ambiguity
            args.push("-d".to_string());
            args.push("Ubuntu".to_string());
            args.push("-u".to_string());
            args.push("blake".to_string());
            args.push("--".to_string());
            args.push("bash".to_string());
            args.push("-lic".to_string());  // interactive + login to source .bashrc

            let cli_cmd = match cli_type {
                "claude" => {
                    if bypass_mode {
                        "exec claude --dangerously-skip-permissions"
                    } else {
                        "exec claude"
                    }
                }
                "gemini" => {
                    if bypass_mode {
                        "exec gemini --yolo"
                    } else {
                        "exec gemini"
                    }
                }
                "codex" => {
                    if bypass_mode {
                        "exec codex --dangerously-auto-approve"
                    } else {
                        "exec codex"
                    }
                }
                "copilot" => {
                    if bypass_mode {
                        "exec copilot --banner --allow-all-tools"
                    } else {
                        "exec copilot --banner"
                    }
                }
                "llm" => {
                    // LLM tab - run Ollama with the selected model
                    let model = llm_model.as_deref().unwrap_or("llama3.2");
                    // Return a dynamic string
                    return Ok((
                        base_command,
                        {
                            let mut a = args.clone();
                            let full_cmd = format!(
                                r#"export PATH="$HOME/.npm-global/bin:$HOME/.local/bin:$PATH"; exec ollama run {}"#,
                                model
                            );
                            a.push(full_cmd);
                            a
                        },
                        Some(env_vars),
                    ));
                }
                _ => {
                    return Err(anyhow::anyhow!("Unknown CLI type: {}", cli_type));
                }
            };

            // Explicitly add PATH locations (Ubuntu's bashrc interactive guard skips PATH exports)
            // Then exec the CLI to replace the shell process
            let full_cmd = format!(
                r#"export PATH="$HOME/.npm-global/bin:$HOME/.local/bin:$PATH"; {}"#,
                cli_cmd
            );
            args.push(full_cmd);
        } else {
            // Native mode (Linux/Mac or Windows PowerShell)
            #[cfg(target_os = "windows")]
            {
                args.push("-NoExit".to_string());
                args.push("-Command".to_string());

                let cmd = match cli_type {
                    "claude" => {
                        if bypass_mode {
                            "claude --dangerously-skip-permissions"
                        } else {
                            "claude"
                        }
                    }
                    "gemini" => {
                        if bypass_mode {
                            "gemini --yolo"
                        } else {
                            "gemini"
                        }
                    }
                    "codex" => {
                        if bypass_mode {
                            "codex --dangerously-auto-approve"
                        } else {
                            "codex"
                        }
                    }
                    "copilot" => "gh copilot",
                    "llm" => "powershell",
                    _ => return Err(anyhow::anyhow!("Unknown CLI type: {}", cli_type)),
                };
                args.push(cmd.to_string());
            }

            #[cfg(not(target_os = "windows"))]
            {
                args.push("-c".to_string());

                let cmd = match cli_type {
                    "claude" => {
                        if bypass_mode {
                            "claude --dangerously-skip-permissions".to_string()
                        } else {
                            "claude".to_string()
                        }
                    }
                    "gemini" => {
                        if bypass_mode {
                            "gemini --yolo".to_string()
                        } else {
                            "gemini".to_string()
                        }
                    }
                    "codex" => {
                        if bypass_mode {
                            "codex --dangerously-auto-approve".to_string()
                        } else {
                            "codex".to_string()
                        }
                    }
                    "copilot" => "gh copilot".to_string(),
                    "llm" => "bash".to_string(),
                    _ => return Err(anyhow::anyhow!("Unknown CLI type: {}", cli_type)),
                };
                args.push(cmd);
            }
        }

        // Add common environment variables
        env_vars.push(("TERM".to_string(), "xterm-256color".to_string()));
        env_vars.push(("COLORTERM".to_string(), "truecolor".to_string()));

        Ok((base_command, args, Some(env_vars)))
    }
}

impl Default for PtyManager {
    fn default() -> Self {
        Self::new()
    }
}
