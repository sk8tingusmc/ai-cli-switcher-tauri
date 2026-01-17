use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub cli_type: String,
    pub pty_session_id: Option<String>,
    pub is_active: bool,
    pub is_connected: bool,
    pub bypass_mode: bool,
    pub working_dir: Option<String>,
    pub theme: Option<String>,
}

impl Session {
    pub fn new(cli_type: &str) -> Self {
        Self {
            id: cli_type.to_string(),
            cli_type: cli_type.to_string(),
            pty_session_id: None,
            is_active: cli_type == "claude",
            is_connected: false,
            bypass_mode: false,
            working_dir: None,
            theme: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum AuthStatus {
    Unknown,
    NotInstalled,
    NotAuthenticated,
    Authenticated,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CLIStatus {
    pub cli: String,
    pub installed: bool,
    pub auth_status: AuthStatus,
    pub version: Option<String>,
}
