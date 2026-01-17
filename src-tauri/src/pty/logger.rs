use chrono::Local;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use strip_ansi_escapes::strip;
use tracing::warn;

/// Logs conversation prompts and responses (not raw PTY output)
pub struct ConversationLogger {
    cli_type: String,
    log_dir: PathBuf,
    input_buffer: String,
    output_buffer: String,
    is_awaiting_response: bool,
}

impl ConversationLogger {
    pub fn new(cli_type: &str) -> Self {
        let log_dir = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".ai-cli-switcher")
            .join("logs");

        if let Err(e) = fs::create_dir_all(&log_dir) {
            warn!("Failed to create log directory: {}", e);
        }

        Self {
            cli_type: cli_type.to_string(),
            log_dir,
            input_buffer: String::new(),
            output_buffer: String::new(),
            is_awaiting_response: false,
        }
    }

    pub fn process_input(&mut self, data: &[u8]) {
        if let Ok(text) = String::from_utf8(data.to_vec()) {
            self.input_buffer.push_str(&text);

            // Check for Enter key (newline)
            if text.contains('\n') || text.contains('\r') {
                self.flush_prompt();
            }
        }
    }

    pub fn process_output(&mut self, data: &[u8]) {
        if self.is_awaiting_response {
            let stripped = strip(data);
            if let Ok(text) = String::from_utf8(stripped) {
                self.output_buffer.push_str(&text);

                // Heuristic: If we see a prompt marker or sufficient content, flush
                if self.output_buffer.len() > 2000 || self.looks_like_prompt_end(&text) {
                    self.flush_response();
                }
            }
        }
    }

    fn flush_prompt(&mut self) {
        let prompt = self.strip_control_chars(&self.input_buffer);
        let prompt = prompt.trim();

        if !prompt.is_empty() && prompt.len() > 3 {
            let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
            self.write_log(&format!("\n\n[{}] > {}\n", timestamp, prompt));
            self.is_awaiting_response = true;
            self.output_buffer.clear();
        }

        self.input_buffer.clear();
    }

    fn flush_response(&mut self) {
        if let Some(response) = self.extract_response(&self.output_buffer) {
            if response.len() > 50 {
                self.write_log(&response);
            }
        }

        self.is_awaiting_response = false;
        self.output_buffer.clear();
    }

    fn extract_response(&self, raw: &str) -> Option<String> {
        let clean = self.strip_control_chars(raw);
        let clean = clean.trim();

        if clean.len() < 50 {
            return None;
        }

        // Remove common prompt artifacts
        let lines: Vec<&str> = clean
            .lines()
            .filter(|line| {
                let trimmed = line.trim();
                !trimmed.is_empty()
                    && !trimmed.starts_with('>')
                    && !trimmed.starts_with("claude>")
                    && !trimmed.starts_with("gemini>")
                    && !trimmed.starts_with("codex>")
            })
            .collect();

        if lines.is_empty() {
            return None;
        }

        Some(lines.join("\n"))
    }

    fn strip_control_chars(&self, text: &str) -> String {
        text.chars()
            .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
            .collect()
    }

    fn looks_like_prompt_end(&self, text: &str) -> bool {
        // Common patterns that indicate end of response
        let patterns = [
            "claude>", "gemini>", "codex>", ">>> ", "$ ", "# ", "> ",
        ];

        for pattern in patterns {
            if text.contains(pattern) {
                return true;
            }
        }

        false
    }

    fn write_log(&self, content: &str) {
        let date = Local::now().format("%Y-%m-%d").to_string();
        let log_file = self.log_dir.join(format!("{}-{}.log", self.cli_type, date));

        match OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_file)
        {
            Ok(mut file) => {
                if let Err(e) = file.write_all(content.as_bytes()) {
                    warn!("Failed to write to log file: {}", e);
                }
            }
            Err(e) => {
                warn!("Failed to open log file {:?}: {}", log_file, e);
            }
        }
    }

    pub fn get_log_dir(&self) -> &PathBuf {
        &self.log_dir
    }
}
