pub mod cli_installer;
pub mod ollama;
pub mod team_mode;

pub use ollama::{OllamaClient, ChatRequest, ModelOptions, OllamaMessage, OllamaStatus, Tool, ToolCall};
pub use cli_installer::{InstallInfo, InstallResult, get_cli_install_info, check_cli_installed, install_cli_native, install_cli_wsl};
