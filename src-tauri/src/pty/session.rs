use anyhow::Result;
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::sync::Arc;
use tokio::sync::{broadcast, Mutex};
use tracing::{error, info};

use crate::pty::logger::ConversationLogger;

pub struct PtySession {
    pub session_id: String,
    pub cli_type: String,
    master_pty: Arc<Mutex<Box<dyn MasterPty + Send>>>,
    /// Writer for sending input to the PTY - taken once and stored
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    child: Arc<Mutex<Box<dyn Child + Send + Sync>>>,
    output_tx: broadcast::Sender<Vec<u8>>,
    /// Buffer for polling - stores data that hasn't been polled yet
    output_buffer: Arc<Mutex<VecDeque<u8>>>,
    logger: Arc<Mutex<ConversationLogger>>,
    shutdown_tx: Option<tokio::sync::oneshot::Sender<()>>,
}

impl PtySession {
    pub fn new(
        session_id: &str,
        cli_type: &str,
        command: String,
        args: Vec<String>,
        working_dir: Option<String>,
        env_vars: Option<Vec<(String, String)>>,
    ) -> Result<Self> {
        let pty_system = native_pty_system();

        // Create PTY pair with initial size
        let pty_pair = pty_system.openpty(PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        })?;

        // Build command
        let mut cmd = CommandBuilder::new(&command);
        cmd.args(args);

        // Set working directory
        if let Some(dir) = working_dir {
            cmd.cwd(&dir);
        }

        // Set environment variables
        if let Some(vars) = env_vars {
            for (key, value) in vars {
                cmd.env(key, value);
            }
        }

        // Spawn child process
        let child = pty_pair.slave.spawn_command(cmd)?;

        // Take writer once and store it
        let writer = pty_pair.master.take_writer()?;

        // Create broadcast channel for output (allows multiple receivers)
        let (output_tx, _) = broadcast::channel::<Vec<u8>>(1024);

        // Create output buffer for polling
        let output_buffer = Arc::new(Mutex::new(VecDeque::new()));

        // Create logger
        let logger = Arc::new(Mutex::new(ConversationLogger::new(cli_type)));

        // Create shutdown channel
        let (shutdown_tx, mut shutdown_rx) = tokio::sync::oneshot::channel::<()>();

        let session = Self {
            session_id: session_id.to_string(),
            cli_type: cli_type.to_string(),
            master_pty: Arc::new(Mutex::new(pty_pair.master)),
            writer: Arc::new(Mutex::new(writer)),
            child: Arc::new(Mutex::new(child)),
            output_tx: output_tx.clone(),
            output_buffer: output_buffer.clone(),
            logger: logger.clone(),
            shutdown_tx: Some(shutdown_tx),
        };

        // Spawn output reader task
        let master_reader = session.master_pty.clone();
        let tx = output_tx.clone();
        let output_buffer_clone = output_buffer.clone();
        let cli_type_clone = cli_type.to_string();
        let session_id_clone = session_id.to_string();
        let logger_clone = logger.clone();

        tokio::spawn(async move {
            loop {
                // Check for shutdown signal
                if shutdown_rx.try_recv().is_ok() {
                    info!("PTY session {} shutdown requested", session_id_clone);
                    break;
                }

                // Read from PTY (blocking read in separate task)
                let read_result = {
                    let master = master_reader.lock().await;
                    let mut reader = match master.try_clone_reader() {
                        Ok(r) => r,
                        Err(e) => {
                            error!("Failed to clone reader: {}", e);
                            break;
                        }
                    };
                    drop(master);

                    // Read with timeout - create buffer inside the closure
                    tokio::task::spawn_blocking(move || {
                        let mut buffer = vec![0u8; 8192];
                        reader.read(&mut buffer).map(|n| (buffer, n))
                    })
                    .await
                };

                match read_result {
                    Ok(Ok((_buffer, 0))) => {
                        info!("PTY session {} EOF", session_id_clone);
                        break;
                    }
                    Ok(Ok((buffer, n))) => {
                        let data = buffer[..n].to_vec();
                        info!("PTY {} received {} bytes", session_id_clone, n);

                        // Add to output buffer for polling
                        {
                            let mut buf = output_buffer_clone.lock().await;
                            buf.extend(&data);
                            // Limit buffer size to prevent memory issues (keep last 1MB)
                            while buf.len() > 1_000_000 {
                                buf.pop_front();
                            }
                        }

                        // Send to subscribers (for event-based approach)
                        match tx.send(data.clone()) {
                            Ok(num_receivers) => {
                                info!("PTY {} sent to {} receivers", session_id_clone, num_receivers);
                            }
                            Err(_) => {
                                info!("PTY {} no receivers", session_id_clone);
                            }
                        }

                        // Log output
                        let mut logger = logger_clone.lock().await;
                        logger.process_output(&data);
                    }
                    Ok(Err(e)) => {
                        error!("PTY read error for {}: {}", cli_type_clone, e);
                        break;
                    }
                    Err(e) => {
                        error!("PTY spawn blocking error: {}", e);
                        break;
                    }
                }

                // Small yield to prevent busy loop
                tokio::time::sleep(tokio::time::Duration::from_millis(1)).await;
            }

            info!("PTY reader task ended for {}", cli_type_clone);
        });

        info!(
            "Created PTY session {} for {} (command: {})",
            session_id, cli_type, command
        );

        Ok(session)
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Vec<u8>> {
        self.output_tx.subscribe()
    }

    /// Drain all buffered output data - used for polling approach
    pub async fn drain_buffer(&self) -> Vec<u8> {
        let mut buffer = self.output_buffer.lock().await;
        buffer.drain(..).collect()
    }

    pub async fn write(&self, data: &[u8]) -> Result<()> {
        let mut writer = self.writer.lock().await;
        writer.write_all(data)?;
        writer.flush()?;

        // Log input
        let mut logger = self.logger.lock().await;
        logger.process_input(data);

        Ok(())
    }

    pub async fn resize(&self, cols: u16, rows: u16) -> Result<()> {
        let master = self.master_pty.lock().await;
        master.resize(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })?;
        Ok(())
    }

    pub async fn kill(&mut self) -> Result<()> {
        // Send shutdown signal
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }

        // Kill the child process
        let mut child = self.child.lock().await;
        child.kill()?;

        info!("Killed PTY session {}", self.session_id);
        Ok(())
    }

    pub async fn is_alive(&self) -> bool {
        let mut child = self.child.lock().await;
        child.try_wait().map(|status| status.is_none()).unwrap_or(false)
    }
}
