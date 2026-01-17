use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::process::Command;
use tracing::{error, info};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallInfo {
    pub name: String,
    pub windows_powershell: Option<String>,
    pub wsl_command: Option<String>,
    pub winget_command: Option<String>,
    pub manual_url: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallResult {
    pub success: bool,
    pub message: String,
    pub requires_manual: bool,
    pub manual_steps: Option<Vec<String>>,
}

/// Get installation information for a specific CLI
pub fn get_cli_install_info(cli_type: &str) -> InstallInfo {
    match cli_type.to_lowercase().as_str() {
        "claude" => InstallInfo {
            name: "Claude CLI".to_string(),
            windows_powershell: Some("irm https://claude.ai/install.ps1 | iex".to_string()),
            wsl_command: Some("npm install -g @anthropic-ai/claude-code".to_string()),
            winget_command: None,
            manual_url: "https://claude.ai/code".to_string(),
            description: "Anthropic's Claude AI CLI for code assistance".to_string(),
        },
        "gemini" => InstallInfo {
            name: "Gemini CLI".to_string(),
            windows_powershell: Some("irm https://gemini.google.com/cli/install.ps1 | iex".to_string()),
            wsl_command: Some("npm install -g @google/gemini-cli".to_string()),
            winget_command: None,
            manual_url: "https://ai.google.dev/gemini-cli".to_string(),
            description: "Google's Gemini AI CLI".to_string(),
        },
        "ollama" => InstallInfo {
            name: "Ollama".to_string(),
            windows_powershell: None,
            wsl_command: None,
            winget_command: Some("winget install Ollama.Ollama".to_string()),
            manual_url: "https://ollama.com/download".to_string(),
            description: "Run large language models locally".to_string(),
        },
        "copilot" => InstallInfo {
            name: "GitHub Copilot CLI".to_string(),
            windows_powershell: None,
            wsl_command: None,
            winget_command: Some("winget install GitHub.cli".to_string()),
            manual_url: "https://cli.github.com".to_string(),
            description: "GitHub CLI with Copilot extension (requires: gh extension install github/gh-copilot)".to_string(),
        },
        "codex" => InstallInfo {
            name: "OpenAI Codex CLI".to_string(),
            windows_powershell: None,
            wsl_command: Some("npm install -g @openai/codex".to_string()),
            winget_command: None,
            manual_url: "https://github.com/openai/codex".to_string(),
            description: "OpenAI Codex CLI".to_string(),
        },
        _ => InstallInfo {
            name: format!("Unknown CLI: {}", cli_type),
            windows_powershell: None,
            wsl_command: None,
            winget_command: None,
            manual_url: "".to_string(),
            description: "Unknown CLI type".to_string(),
        },
    }
}

/// Check if a CLI is installed (checks both native Windows and WSL)
pub async fn check_cli_installed(cli_type: &str) -> bool {
    let cli_name = match cli_type.to_lowercase().as_str() {
        "claude" => "claude",
        "gemini" => "gemini",
        "ollama" => "ollama",
        "copilot" => "gh",
        "codex" => "codex",
        _ => return false,
    };

    // Check native Windows first
    if check_native_installed(cli_name).await {
        return true;
    }

    // Check WSL
    check_wsl_installed(cli_name).await
}

/// Check if a CLI is installed natively on Windows
async fn check_native_installed(cli_name: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        match Command::new("where").arg(cli_name).output() {
            Ok(output) => output.status.success(),
            Err(_) => false,
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        match Command::new("which").arg(cli_name).output() {
            Ok(output) => output.status.success(),
            Err(_) => false,
        }
    }
}

/// Check if a CLI is installed in WSL
async fn check_wsl_installed(cli_name: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        match Command::new("wsl")
            .args(&["which", cli_name])
            .output()
        {
            Ok(output) => output.status.success(),
            Err(_) => false,
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Install a CLI natively on Windows
pub async fn install_cli_native(cli_type: &str) -> Result<InstallResult> {
    let info = get_cli_install_info(cli_type);

    // Try winget first if available
    if let Some(winget_cmd) = &info.winget_command {
        info!("Attempting to install {} via winget", info.name);

        #[cfg(target_os = "windows")]
        {
            match execute_winget_install(winget_cmd).await {
                Ok(result) => {
                    if result.success {
                        return Ok(result);
                    }
                    // If winget failed, fall through to other methods
                }
                Err(e) => {
                    error!("Winget installation failed: {}", e);
                }
            }
        }
    }

    // Try PowerShell script if available
    if let Some(ps_cmd) = &info.windows_powershell {
        info!("Attempting to install {} via PowerShell", info.name);

        #[cfg(target_os = "windows")]
        {
            match execute_powershell_install(ps_cmd).await {
                Ok(result) => return Ok(result),
                Err(e) => {
                    error!("PowerShell installation failed: {}", e);
                }
            }
        }
    }

    // No automated installation available, provide manual steps
    Ok(InstallResult {
        success: false,
        message: format!("Automated installation not available for {}", info.name),
        requires_manual: true,
        manual_steps: Some(vec![
            format!("Visit: {}", info.manual_url),
            "Follow the installation instructions on the website".to_string(),
        ]),
    })
}

/// Install a CLI in WSL
pub async fn install_cli_wsl(cli_type: &str) -> Result<InstallResult> {
    let info = get_cli_install_info(cli_type);

    if let Some(wsl_cmd) = &info.wsl_command {
        info!("Attempting to install {} in WSL", info.name);

        #[cfg(target_os = "windows")]
        {
            match execute_wsl_install(wsl_cmd).await {
                Ok(result) => return Ok(result),
                Err(e) => {
                    error!("WSL installation failed: {}", e);
                    return Ok(InstallResult {
                        success: false,
                        message: format!("WSL installation failed: {}", e),
                        requires_manual: true,
                        manual_steps: Some(vec![
                            "Ensure WSL is installed and configured".to_string(),
                            format!("Manually run in WSL: {}", wsl_cmd),
                        ]),
                    });
                }
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            return Ok(InstallResult {
                success: false,
                message: "WSL installation only available on Windows".to_string(),
                requires_manual: true,
                manual_steps: None,
            });
        }
    }

    Ok(InstallResult {
        success: false,
        message: format!("WSL installation not available for {}", info.name),
        requires_manual: true,
        manual_steps: Some(vec![
            format!("Visit: {}", info.manual_url),
            "Follow the installation instructions on the website".to_string(),
        ]),
    })
}

#[cfg(target_os = "windows")]
async fn execute_winget_install(winget_cmd: &str) -> Result<InstallResult> {
    let output = Command::new("winget")
        .args(winget_cmd.split_whitespace().skip(1)) // Skip "winget" itself
        .output()?;

    if output.status.success() {
        Ok(InstallResult {
            success: true,
            message: "Installation completed successfully".to_string(),
            requires_manual: false,
            manual_steps: None,
        })
    } else {
        let error_msg = String::from_utf8_lossy(&output.stderr);
        Err(anyhow::anyhow!("Winget failed: {}", error_msg))
    }
}

#[cfg(target_os = "windows")]
async fn execute_powershell_install(ps_cmd: &str) -> Result<InstallResult> {
    let output = Command::new("powershell")
        .args(&["-ExecutionPolicy", "Bypass", "-Command", ps_cmd])
        .output()?;

    if output.status.success() {
        Ok(InstallResult {
            success: true,
            message: "Installation completed successfully".to_string(),
            requires_manual: false,
            manual_steps: None,
        })
    } else {
        let error_msg = String::from_utf8_lossy(&output.stderr);
        Err(anyhow::anyhow!("PowerShell failed: {}", error_msg))
    }
}

#[cfg(target_os = "windows")]
async fn execute_wsl_install(wsl_cmd: &str) -> Result<InstallResult> {
    let output = Command::new("wsl")
        .args(&["bash", "-c", wsl_cmd])
        .output()?;

    if output.status.success() {
        Ok(InstallResult {
            success: true,
            message: "Installation completed successfully in WSL".to_string(),
            requires_manual: false,
            manual_steps: None,
        })
    } else {
        let error_msg = String::from_utf8_lossy(&output.stderr);
        Err(anyhow::anyhow!("WSL command failed: {}", error_msg))
    }
}
