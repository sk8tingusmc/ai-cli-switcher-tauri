use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Stdio;
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tracing::{info, warn};

use crate::security::PathSandbox;
use crate::services::ollama::ToolCall;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolResult {
    pub tool_call_id: String,
    pub name: String,
    pub success: bool,
    pub output: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub duration_ms: u64,
}

pub struct ToolExecutor {
    sandbox: PathSandbox,
}

impl ToolExecutor {
    pub fn new(workspace_root: &str) -> Result<Self> {
        let sandbox = PathSandbox::new(workspace_root)?;
        Ok(Self { sandbox })
    }

    pub async fn execute(&self, tool_call: &ToolCall) -> ToolResult {
        let start = std::time::Instant::now();

        let result = match tool_call.function.name.as_str() {
            "read_file" => self.read_file(&tool_call.function.arguments).await,
            "list_files" => self.list_files(&tool_call.function.arguments).await,
            "search_code" => self.search_code(&tool_call.function.arguments).await,
            "write_file" => self.write_file(&tool_call.function.arguments).await,
            "get_file_tree" => self.get_file_tree(&tool_call.function.arguments).await,
            _ => Err(anyhow::anyhow!("Unknown tool: {}", tool_call.function.name)),
        };

        let duration_ms = start.elapsed().as_millis() as u64;

        match result {
            Ok(output) => {
                info!(
                    "Tool {} completed in {}ms",
                    tool_call.function.name, duration_ms
                );
                ToolResult {
                    tool_call_id: tool_call.id.clone(),
                    name: tool_call.function.name.clone(),
                    success: true,
                    output,
                    error: None,
                    duration_ms,
                }
            }
            Err(e) => {
                warn!(
                    "Tool {} failed: {}",
                    tool_call.function.name,
                    e.to_string()
                );
                ToolResult {
                    tool_call_id: tool_call.id.clone(),
                    name: tool_call.function.name.clone(),
                    success: false,
                    output: String::new(),
                    error: Some(e.to_string()),
                    duration_ms,
                }
            }
        }
    }

    async fn read_file(&self, args: &serde_json::Value) -> Result<String> {
        let path = args["path"]
            .as_str()
            .context("Missing 'path' argument")?;

        let validated_path = self.sandbox.validate_file_read(path)?;
        let content = tokio::fs::read_to_string(&validated_path).await?;

        // Truncate if too large
        const MAX_CONTENT_SIZE: usize = 100_000;
        if content.len() > MAX_CONTENT_SIZE {
            let truncated = &content[..MAX_CONTENT_SIZE];
            Ok(format!(
                "{}\n\n[... TRUNCATED: {} more bytes ...]",
                truncated,
                content.len() - MAX_CONTENT_SIZE
            ))
        } else {
            Ok(content)
        }
    }

    async fn list_files(&self, args: &serde_json::Value) -> Result<String> {
        let path = args["path"].as_str().unwrap_or(".");
        let pattern = args["pattern"].as_str();

        let validated_path = self.sandbox.validate_directory(path)?;

        let mut entries = tokio::fs::read_dir(&validated_path).await?;
        let mut files = Vec::new();

        while let Some(entry) = entries.next_entry().await? {
            let file_name = entry.file_name().to_string_lossy().to_string();

            // Apply pattern filter if specified
            if let Some(pat) = pattern {
                if let Ok(glob_pattern) = glob::Pattern::new(pat) {
                    if !glob_pattern.matches(&file_name) {
                        continue;
                    }
                }
            }

            let metadata = entry.metadata().await?;
            let file_type = if metadata.is_dir() { "dir" } else { "file" };
            let size = if metadata.is_file() {
                format!(" ({} bytes)", metadata.len())
            } else {
                String::new()
            };

            files.push(format!("[{}] {}{}", file_type, file_name, size));
        }

        files.sort();
        Ok(files.join("\n"))
    }

    async fn search_code(&self, args: &serde_json::Value) -> Result<String> {
        let query = args["query"]
            .as_str()
            .context("Missing 'query' argument")?;

        let path = args["path"].as_str().unwrap_or(".");
        let file_pattern = args["file_pattern"].as_str().unwrap_or("*");

        let validated_path = self.sandbox.validate_directory(path)?;

        // Use ripgrep if available, otherwise fall back to simple search
        let output = if which::which("rg").is_ok() {
            Command::new("rg")
                .arg("-n")
                .arg("--max-count=50")
                .arg("--max-filesize=1M")
                .arg("--glob")
                .arg(file_pattern)
                .arg(query)
                .arg(&validated_path)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output()
                .await?
        } else {
            // Fall back to grep
            Command::new("grep")
                .arg("-rn")
                .arg("--max-count=50")
                .arg(query)
                .arg(&validated_path)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output()
                .await?
        };

        let stdout = String::from_utf8_lossy(&output.stdout).to_string();

        if stdout.is_empty() {
            Ok("No matches found".to_string())
        } else {
            Ok(stdout)
        }
    }

    async fn write_file(&self, args: &serde_json::Value) -> Result<String> {
        let path = args["path"]
            .as_str()
            .context("Missing 'path' argument")?;

        let content = args["content"]
            .as_str()
            .context("Missing 'content' argument")?;

        let validated_path = self.sandbox.validate_file_write(path)?;

        // Create parent directories if needed
        if let Some(parent) = validated_path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        tokio::fs::write(&validated_path, content).await?;

        Ok(format!(
            "Successfully wrote {} bytes to {}",
            content.len(),
            path
        ))
    }

    async fn get_file_tree(&self, args: &serde_json::Value) -> Result<String> {
        let path = args["path"].as_str().unwrap_or(".");
        let max_depth = args["max_depth"].as_u64().unwrap_or(3) as usize;

        let validated_path = self.sandbox.validate_directory(path)?;

        let mut tree = Vec::new();
        self.build_tree(&validated_path, "", 0, max_depth, &mut tree)
            .await?;

        Ok(tree.join("\n"))
    }

    #[async_recursion::async_recursion]
    async fn build_tree(
        &self,
        path: &PathBuf,
        prefix: &str,
        depth: usize,
        max_depth: usize,
        tree: &mut Vec<String>,
    ) -> Result<()> {
        if depth >= max_depth {
            return Ok(());
        }

        let mut read_dir = tokio::fs::read_dir(path).await?;
        let mut entries: Vec<tokio::fs::DirEntry> = Vec::new();

        while let Some(entry) = read_dir.next_entry().await? {
            entries.push(entry);
        }

        // Sort entries
        entries.sort_by(|a, b| a.file_name().cmp(&b.file_name()));

        let total = entries.len();
        for (i, entry) in entries.into_iter().enumerate() {
            let is_last = i == total - 1;
            let file_name = entry.file_name().to_string_lossy().to_string();

            // Skip hidden files and common noise
            if file_name.starts_with('.')
                || file_name == "node_modules"
                || file_name == "target"
                || file_name == "dist"
            {
                continue;
            }

            let connector = if is_last { "└── " } else { "├── " };
            let metadata = entry.metadata().await?;

            let indicator = if metadata.is_dir() { "/" } else { "" };
            tree.push(format!("{}{}{}{}", prefix, connector, file_name, indicator));

            if metadata.is_dir() {
                let new_prefix = if is_last {
                    format!("{}    ", prefix)
                } else {
                    format!("{}│   ", prefix)
                };
                self.build_tree(&entry.path(), &new_prefix, depth + 1, max_depth, tree)
                    .await?;
            }
        }

        Ok(())
    }
}
