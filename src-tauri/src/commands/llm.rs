use futures::StreamExt;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tracing::{error, info};

use crate::error::AppError;
use crate::services::ollama::{ChatRequest, ModelOptions, OllamaClient, OllamaMessage, OllamaStatus};
use crate::state::conversation::Message;
use crate::state::AppState;
use crate::tools::ToolExecutor;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamChunk {
    pub session_id: String,
    pub content: String,
    pub done: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<serde_json::Value>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullProgressEvent {
    pub model: String,
    pub status: String,
    pub progress: f64,
}

#[tauri::command]
pub async fn chat_with_llm(
    session_id: String,
    model: String,
    messages: Vec<Message>,
    workspace_root: Option<String>,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<(), AppError> {
    let ollama = state.ollama.clone();

    // Convert messages to Ollama format
    let ollama_messages: Vec<OllamaMessage> = messages
        .into_iter()
        .map(|m| OllamaMessage {
            role: m.role,
            content: m.content,
            tool_calls: None,
        })
        .collect();

    let request = ChatRequest {
        model: model.clone(),
        messages: ollama_messages,
        tools: None,
        stream: true,
        options: Some(ModelOptions {
            num_ctx: Some(32768),
            temperature: Some(0.1),
            num_gpu: Some(-1),
            num_thread: None,
        }),
    };

    // Get streaming response
    let mut stream = ollama
        .chat_stream(request)
        .await
        .map_err(|e| AppError::Ollama(e.to_string()))?;

    // Stream chunks to frontend
    while let Some(result) = stream.next().await {
        match result {
            Ok(response) => {
                let chunk = StreamChunk {
                    session_id: session_id.clone(),
                    content: response.message.content.clone(),
                    done: response.done,
                    tool_calls: None,
                };

                if let Err(e) = app_handle.emit("llm-stream", &chunk) {
                    error!("Failed to emit LLM chunk: {}", e);
                    break;
                }

                if response.done {
                    info!("LLM response complete for session {}", session_id);
                    break;
                }
            }
            Err(e) => {
                error!("LLM stream error: {}", e);
                return Err(AppError::Ollama(e.to_string()));
            }
        }
    }

    Ok(())
}

#[tauri::command]
pub async fn chat_with_tools(
    session_id: String,
    model: String,
    messages: Vec<Message>,
    workspace_root: String,
    max_iterations: Option<usize>,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<String, AppError> {
    let ollama = state.ollama.clone();
    let max_iter = max_iterations.unwrap_or(10);

    // Create tool executor
    let executor = ToolExecutor::new(&workspace_root)
        .map_err(|e| AppError::Security(e.to_string()))?;

    // Get file tools
    let tools = OllamaClient::get_file_tools();

    // Convert messages to Ollama format
    let mut ollama_messages: Vec<OllamaMessage> = messages
        .into_iter()
        .map(|m| OllamaMessage {
            role: m.role,
            content: m.content,
            tool_calls: None,
        })
        .collect();

    // Tool calling loop
    for iteration in 0..max_iter {
        info!("Tool loop iteration {} for session {}", iteration, session_id);

        let request = ChatRequest {
            model: model.clone(),
            messages: ollama_messages.clone(),
            tools: Some(tools.clone()),
            stream: false,
            options: Some(ModelOptions {
                num_ctx: Some(32768),
                temperature: Some(0.1),
                num_gpu: Some(-1),
                num_thread: None,
            }),
        };

        let response = ollama
            .chat(request)
            .await
            .map_err(|e| AppError::Ollama(e.to_string()))?;

        // Check if LLM wants to call tools
        if let Some(tool_calls) = &response.message.tool_calls {
            // Add assistant message to history
            ollama_messages.push(response.message.clone());

            // Execute each tool call
            for tool_call in tool_calls {
                info!("Executing tool: {}", tool_call.function.name);

                // Emit tool call event to frontend
                let tool_event = serde_json::json!({
                    "sessionId": session_id,
                    "toolCall": {
                        "id": tool_call.id,
                        "name": tool_call.function.name,
                        "arguments": tool_call.function.arguments,
                    }
                });
                let _ = app_handle.emit("llm-tool-call", &tool_event);

                // Execute the tool
                let result = executor.execute(tool_call).await;

                // Emit tool result event
                let result_event = serde_json::json!({
                    "sessionId": session_id,
                    "result": result,
                });
                let _ = app_handle.emit("llm-tool-result", &result_event);

                // Add tool result to messages
                ollama_messages.push(OllamaMessage {
                    role: "tool".to_string(),
                    content: if result.success {
                        result.output
                    } else {
                        format!("Error: {}", result.error.unwrap_or_default())
                    },
                    tool_calls: None,
                });
            }

            // Continue loop to get LLM's response to tool results
        } else {
            // No tool calls - return final response
            info!(
                "Tool loop complete after {} iterations",
                iteration + 1
            );

            // Emit final response
            let chunk = StreamChunk {
                session_id: session_id.clone(),
                content: response.message.content.clone(),
                done: true,
                tool_calls: None,
            };
            let _ = app_handle.emit("llm-stream", &chunk);

            return Ok(response.message.content);
        }
    }

    Err(AppError::ToolExecution(
        "Tool loop exceeded max iterations".to_string(),
    ))
}

#[tauri::command]
pub async fn list_models(state: State<'_, AppState>) -> Result<Vec<serde_json::Value>, AppError> {
    let models = state
        .ollama
        .list_models()
        .await
        .map_err(|e| AppError::Ollama(e.to_string()))?;

    let model_info: Vec<serde_json::Value> = models
        .into_iter()
        .map(|m| {
            serde_json::json!({
                "name": m.name,
                "size": m.size,
                "modifiedAt": m.modified_at,
                "details": m.details,
            })
        })
        .collect();

    Ok(model_info)
}

#[tauri::command]
pub async fn pull_model(
    model_name: String,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<(), AppError> {
    let mut stream = state
        .ollama
        .pull_model(&model_name)
        .await
        .map_err(|e| AppError::Ollama(e.to_string()))?;

    while let Some(result) = stream.next().await {
        match result {
            Ok(progress) => {
                let completed = progress.completed.unwrap_or(0) as f64;
                let total = progress.total.unwrap_or(1) as f64;
                let percent = if total > 0.0 {
                    completed / total * 100.0
                } else {
                    0.0
                };

                let event = PullProgressEvent {
                    model: model_name.clone(),
                    status: progress.status,
                    progress: percent,
                };

                let _ = app_handle.emit("llm-pull-progress", &event);
            }
            Err(e) => {
                error!("Pull error: {}", e);
                return Err(AppError::Ollama(e.to_string()));
            }
        }
    }

    info!("Model {} pulled successfully", model_name);
    Ok(())
}

#[tauri::command]
pub async fn get_ollama_status(state: State<'_, AppState>) -> Result<OllamaStatus, AppError> {
    Ok(state.ollama.get_status().await)
}

#[tauri::command]
pub async fn cancel_request(
    request_id: String,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let mut requests = state.active_requests.write().await;
    if let Some(tx) = requests.remove(&request_id) {
        let _ = tx.send(());
        info!("Cancelled request {}", request_id);
    }
    Ok(())
}
