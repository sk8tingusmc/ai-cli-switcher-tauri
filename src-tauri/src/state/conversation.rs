use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub role: String,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub function: ToolFunction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolFunction {
    pub name: String,
    pub arguments: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub session_id: String,
    pub messages: Vec<Message>,
    pub model: String,
    pub workspace_root: Option<String>,
    pub token_count: usize,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Conversation {
    pub fn new(session_id: String, model: String, workspace_root: Option<String>) -> Self {
        let now = chrono::Utc::now().timestamp();
        Self {
            session_id,
            messages: Vec::new(),
            model,
            workspace_root,
            token_count: 0,
            created_at: now,
            updated_at: now,
        }
    }

    pub fn add_message(&mut self, message: Message) {
        self.messages.push(message);
        self.updated_at = chrono::Utc::now().timestamp();
    }

    pub fn clear(&mut self) {
        self.messages.clear();
        self.token_count = 0;
        self.updated_at = chrono::Utc::now().timestamp();
    }
}

#[derive(Clone)]
pub struct ConversationStore {
    conversations: Arc<RwLock<HashMap<String, Conversation>>>,
}

impl ConversationStore {
    pub fn new() -> Self {
        Self {
            conversations: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn get(&self, session_id: &str) -> Option<Conversation> {
        self.conversations.read().await.get(session_id).cloned()
    }

    pub async fn get_or_create(
        &self,
        session_id: &str,
        model: &str,
        workspace_root: Option<String>,
    ) -> Conversation {
        let mut convs = self.conversations.write().await;
        convs
            .entry(session_id.to_string())
            .or_insert_with(|| {
                Conversation::new(session_id.to_string(), model.to_string(), workspace_root)
            })
            .clone()
    }

    pub async fn add_message(&self, session_id: &str, message: Message) {
        let mut convs = self.conversations.write().await;
        if let Some(conv) = convs.get_mut(session_id) {
            conv.add_message(message);
        }
    }

    pub async fn update(&self, conversation: Conversation) {
        let mut convs = self.conversations.write().await;
        convs.insert(conversation.session_id.clone(), conversation);
    }

    pub async fn clear(&self, session_id: &str) {
        let mut convs = self.conversations.write().await;
        if let Some(conv) = convs.get_mut(session_id) {
            conv.clear();
        }
    }

    pub async fn remove(&self, session_id: &str) {
        self.conversations.write().await.remove(session_id);
    }

    pub async fn list_all(&self) -> Vec<Conversation> {
        self.conversations.read().await.values().cloned().collect()
    }
}

impl Default for ConversationStore {
    fn default() -> Self {
        Self::new()
    }
}
