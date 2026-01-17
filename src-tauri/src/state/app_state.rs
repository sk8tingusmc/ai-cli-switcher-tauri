use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::pty::PtyManager;
use crate::services::OllamaClient;
use crate::state::conversation::ConversationStore;
use crate::state::session::Session;
use tauri_plugin_store::Store;

/// Global application state
pub struct AppState {
    /// PTY session manager
    pub pty_manager: Arc<RwLock<PtyManager>>,

    /// Session state (per-CLI settings)
    pub sessions: Arc<RwLock<HashMap<String, Session>>>,

    /// Active CLI type
    pub active_cli: Arc<RwLock<String>>,

    /// Recent directories
    pub recent_directories: Arc<RwLock<Vec<String>>>,

    /// Team mode supervisor (which CLI is the supervisor, if any)
    pub team_mode_supervisor: Arc<RwLock<Option<String>>>,

    /// WSL availability (Windows only)
    pub wsl_available: Arc<RwLock<bool>>,

    /// Ollama client for LLM operations
    pub ollama: Arc<OllamaClient>,

    /// Conversation store for LLM chat history
    pub conversations: ConversationStore,

    /// Active LLM request IDs (for cancellation)
    pub active_requests: Arc<RwLock<HashMap<String, tokio::sync::oneshot::Sender<()>>>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            pty_manager: Arc::new(RwLock::new(PtyManager::new())),
            sessions: Arc::new(RwLock::new(HashMap::new())),
            active_cli: Arc::new(RwLock::new("claude".to_string())),
            recent_directories: Arc::new(RwLock::new(Vec::new())),
            team_mode_supervisor: Arc::new(RwLock::new(None)),
            wsl_available: Arc::new(RwLock::new(false)),
            ollama: Arc::new(OllamaClient::new("http://localhost:11434".to_string())),
            conversations: ConversationStore::new(),
            active_requests: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn initialize(&self) -> anyhow::Result<()> {
        // Initialize default sessions for each CLI type
        let cli_types = vec!["claude", "gemini", "codex", "copilot", "llm"];
        let mut sessions = self.sessions.write().await;

        for cli_type in cli_types {
            sessions.insert(cli_type.to_string(), Session::new(cli_type));
        }

        tracing::info!("Initialized {} CLI sessions", sessions.len());

        // Load recent directories from disk if available
        self.load_recent_directories().await?;

        Ok(())
    }

    async fn load_recent_directories(&self) -> anyhow::Result<()> {
        let config_dir = dirs::config_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join("ai-cli-switcher");

        let recent_file = config_dir.join("recent_directories.json");

        if recent_file.exists() {
            let content = tokio::fs::read_to_string(&recent_file).await?;
            let dirs: Vec<String> = serde_json::from_str(&content)?;
            *self.recent_directories.write().await = dirs;
            tracing::info!("Loaded recent directories from {:?}", recent_file);
        }

        Ok(())
    }

    pub async fn save_recent_directories(&self) -> anyhow::Result<()> {
        let config_dir = dirs::config_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join("ai-cli-switcher");

        tokio::fs::create_dir_all(&config_dir).await?;

        let recent_file = config_dir.join("recent_directories.json");
        let dirs = self.recent_directories.read().await;
        let content = serde_json::to_string_pretty(&*dirs)?;
        tokio::fs::write(&recent_file, content).await?;

        Ok(())
    }

    pub async fn add_recent_directory(&self, dir: String) {
        let mut dirs = self.recent_directories.write().await;

        // Remove if exists (to move to front)
        dirs.retain(|d| d != &dir);

        // Add to front
        dirs.insert(0, dir);

        // Keep only last 10
        dirs.truncate(10);

        drop(dirs);

        // Save to disk (fire and forget)
        let self_clone = self.clone_for_save();
        tokio::spawn(async move {
            if let Err(e) = self_clone.save_recent_directories().await {
                tracing::warn!("Failed to save recent directories: {}", e);
            }
        });
    }

    fn clone_for_save(&self) -> Self {
        Self {
            pty_manager: self.pty_manager.clone(),
            sessions: self.sessions.clone(),
            active_cli: self.active_cli.clone(),
            recent_directories: self.recent_directories.clone(),
            team_mode_supervisor: self.team_mode_supervisor.clone(),
            wsl_available: self.wsl_available.clone(),
            ollama: self.ollama.clone(),
            conversations: self.conversations.clone(),
            active_requests: self.active_requests.clone(),
        }
    }

    /// Load state from Tauri store on startup
    pub async fn load_from_store(&self, store: &Store<tauri::Wry>) -> anyhow::Result<()> {
        // Load sessions
        if let Some(sessions_value) = store.get("sessions") {
            if let Ok(sessions) = serde_json::from_value::<HashMap<String, Session>>(sessions_value.clone()) {
                let session_count = sessions.len();
                *self.sessions.write().await = sessions;
                tracing::info!("Loaded {} sessions from store", session_count);
            }
        }

        // Load team mode supervisor
        if let Some(supervisor_value) = store.get("team_mode_supervisor") {
            if let Ok(supervisor) = serde_json::from_value::<Option<String>>(supervisor_value.clone()) {
                *self.team_mode_supervisor.write().await = supervisor;
                tracing::info!("Loaded team mode supervisor from store");
            }
        }

        // Load active CLI
        if let Some(active_cli_value) = store.get("active_cli") {
            if let Ok(active_cli) = serde_json::from_value::<String>(active_cli_value.clone()) {
                *self.active_cli.write().await = active_cli;
                tracing::info!("Loaded active CLI from store");
            }
        }

        // Load recent directories
        if let Some(recent_dirs_value) = store.get("recent_directories") {
            if let Ok(recent_dirs) = serde_json::from_value::<Vec<String>>(recent_dirs_value.clone()) {
                *self.recent_directories.write().await = recent_dirs;
                tracing::info!("Loaded recent directories from store");
            }
        }

        Ok(())
    }

    /// Save state to Tauri store
    pub async fn save_to_store(&self, store: &mut Store<tauri::Wry>) -> anyhow::Result<()> {
        // Save sessions
        let sessions = self.sessions.read().await;
        store.set("sessions", serde_json::to_value(&*sessions)?);

        // Save team mode supervisor
        let supervisor = self.team_mode_supervisor.read().await;
        store.set("team_mode_supervisor", serde_json::to_value(&*supervisor)?);

        // Save active CLI
        let active_cli = self.active_cli.read().await;
        store.set("active_cli", serde_json::to_value(&*active_cli)?);

        // Save recent directories
        let recent_dirs = self.recent_directories.read().await;
        store.set("recent_directories", serde_json::to_value(&*recent_dirs)?);

        store.save()?;
        tracing::info!("Saved state to store");

        Ok(())
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}
