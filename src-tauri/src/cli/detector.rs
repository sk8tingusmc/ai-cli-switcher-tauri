use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::process::Command;
use tracing::{info, warn};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CLIStatus {
    pub cli: String,
    pub installed: bool,
    pub version: Option<String>,
    pub auth_status: AuthStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum AuthStatus {
    Unknown,
    NotInstalled,
    NotAuthenticated,
    Authenticated,
}

/// Check if WSL is available (Windows only)
#[cfg(target_os = "windows")]
pub fn check_wsl_available() -> bool {
    match Command::new("wsl.exe").arg("--status").output() {
        Ok(output) => output.status.success(),
        Err(_) => false,
    }
}

#[cfg(not(target_os = "windows"))]
pub fn check_wsl_available() -> bool {
    false
}

/// Detect a single CLI
pub async fn detect_cli(cli_type: &str) -> CLIStatus {
    let (installed, version) = check_cli_installed(cli_type).await;

    let auth_status = if installed {
        check_cli_auth(cli_type).await
    } else {
        AuthStatus::NotInstalled
    };

    CLIStatus {
        cli: cli_type.to_string(),
        installed,
        version,
        auth_status,
    }
}

/// Detect all CLIs
pub async fn detect_all_clis() -> HashMap<String, CLIStatus> {
    let cli_types = vec!["claude", "gemini", "codex", "copilot"];
    let mut statuses = HashMap::new();

    for cli_type in cli_types {
        let status = detect_cli(cli_type).await;
        info!(
            "CLI {}: installed={}, auth={:?}",
            cli_type, status.installed, status.auth_status
        );
        statuses.insert(cli_type.to_string(), status);
    }

    statuses
}

/// Check if a CLI is installed
async fn check_cli_installed(cli_type: &str) -> (bool, Option<String>) {
    let command = match cli_type {
        "claude" => "claude",
        "gemini" => "gemini",
        "codex" => "codex",
        "copilot" => "copilot",  // @github/copilot npm package
        _ => return (false, None),
    };

    // Check using 'which' on Unix or 'where' on Windows
    #[cfg(target_os = "windows")]
    let check_result = {
        // Try WSL first since CLIs are installed there
        // Use bash -lic (interactive + login) to properly source both .profile AND .bashrc
        // Also check common binary locations directly as fallback
        if check_wsl_available() {
            let script = format!(
                r#"command -v {cmd} || test -x "$HOME/.npm-global/bin/{cmd}" && echo "$HOME/.npm-global/bin/{cmd}" || test -x "$HOME/.local/bin/{cmd}" && echo "$HOME/.local/bin/{cmd}""#,
                cmd = command
            );
            Command::new("wsl.exe")
                .args(["-d", "Ubuntu", "-u", "blake", "--", "bash", "-lic", &script])
                .output()
        } else {
            Command::new("where.exe").arg(command).output()
        }
    };

    #[cfg(not(target_os = "windows"))]
    let check_result = Command::new("which").arg(command).output();

    let installed = check_result.map(|o| o.status.success()).unwrap_or(false);

    if !installed {
        return (false, None);
    }

    // Try to get version
    let version = get_cli_version(cli_type).await;

    (true, version)
}

/// Get CLI version
async fn get_cli_version(cli_type: &str) -> Option<String> {
    let (command, args) = match cli_type {
        "claude" => ("claude", vec!["--version"]),
        "gemini" => ("gemini", vec!["--version"]),
        "codex" => ("codex", vec!["--version"]),
        "copilot" => ("copilot", vec!["--version"]),
        _ => return None,
    };

    #[cfg(target_os = "windows")]
    let output = if check_wsl_available() {
        // Use bash -lic (interactive + login) to properly source .bashrc
        let script = format!("{} {}", command, args.join(" "));
        Command::new("wsl.exe")
            .args(["-d", "Ubuntu", "-u", "blake", "--", "bash", "-lic", &script])
            .output()
    } else {
        Command::new(command).args(&args).output()
    };

    #[cfg(not(target_os = "windows"))]
    let output = Command::new(command).args(&args).output();

    output
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Check CLI authentication status
async fn check_cli_auth(cli_type: &str) -> AuthStatus {
    match cli_type {
        "claude" => check_claude_auth().await,
        "gemini" => check_gemini_auth().await,
        "codex" => check_codex_auth().await,
        "copilot" => check_copilot_auth().await,
        _ => AuthStatus::Unknown,
    }
}

async fn check_claude_auth() -> AuthStatus {
    // Claude stores auth in ~/.claude/
    let auth_file = dirs::home_dir()
        .map(|h| h.join(".claude").join("credentials.json"))
        .filter(|p| p.exists());

    if auth_file.is_some() {
        AuthStatus::Authenticated
    } else {
        AuthStatus::NotAuthenticated
    }
}

async fn check_gemini_auth() -> AuthStatus {
    // Gemini uses Google Cloud auth or API key
    let config_file = dirs::config_dir()
        .map(|c| c.join("gemini-cli").join("config.json"))
        .filter(|p| p.exists());

    if config_file.is_some() {
        AuthStatus::Authenticated
    } else {
        AuthStatus::NotAuthenticated
    }
}

async fn check_codex_auth() -> AuthStatus {
    // Codex uses OpenAI API key
    if std::env::var("OPENAI_API_KEY").is_ok() {
        return AuthStatus::Authenticated;
    }

    let config_file = dirs::home_dir()
        .map(|h| h.join(".codex").join("config.toml"))
        .filter(|p| p.exists());

    if config_file.is_some() {
        AuthStatus::Authenticated
    } else {
        AuthStatus::NotAuthenticated
    }
}

async fn check_copilot_auth() -> AuthStatus {
    // GitHub Copilot CLI (@github/copilot) uses gh auth under the hood
    // Check if gh is authenticated since copilot requires it
    #[cfg(target_os = "windows")]
    let output = if check_wsl_available() {
        Command::new("wsl.exe")
            .args([
                "-d", "Ubuntu", "-u", "blake", "--",
                "bash", "-lic",
                "gh auth status 2>&1"
            ])
            .output()
    } else {
        Command::new("gh").args(["auth", "status"]).output()
    };

    #[cfg(not(target_os = "windows"))]
    let output = Command::new("gh").args(["auth", "status"]).output();

    output
        .map(|o| {
            if o.status.success() {
                AuthStatus::Authenticated
            } else {
                AuthStatus::NotAuthenticated
            }
        })
        .unwrap_or(AuthStatus::Unknown)
}
