use std::{
    collections::HashMap,
    io::BufRead,
    process::{Child, Command, Stdio},
    sync::Arc,
    time::Instant,
};

use crate::{
    config::ServerConfig,
    error::{ProcessError, ProcessResult},
    mcp::{DiscoveryResult, McpClient},
};

/// Status of a managed server process.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ProcessStatus {
    Stopped,
    Starting,
    Running { pid: u32, started_at: Instant },
    Error { message: String },
}

impl ProcessStatus {
    pub fn label(&self) -> &str {
        match self {
            Self::Stopped => "Stopped",
            Self::Starting => "Starting…",
            Self::Running { .. } => "Running",
            Self::Error { .. } => "Error",
        }
    }

    pub fn is_running(&self) -> bool {
        matches!(self, Self::Running { .. })
    }
}

/// Events emitted by `ProcessManager` to the UI thread.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum ProcessEvent {
    Started {
        id: String,
        pid: u32,
    },
    Stopped {
        id: String,
    },
    Error {
        id: String,
        message: String,
    },
    Stdout {
        id: String,
        line: String,
    },
    Stderr {
        id: String,
        line: String,
    },
    DiscoveryCompleted {
        id: String,
        result: DiscoveryResult,
    },
    /// A server was successfully added to the managed list (after start).
    ServerAdded {
        id: String,
        name: String,
    },
    /// A server was removed from the managed list (after stop + removal).
    ServerRemoved {
        id: String,
    },
}

pub type EventCallback = Arc<dyn Fn(ProcessEvent) + Send + Sync>;

/// Manages lifecycle of all MCP server processes.
pub struct ProcessManager {
    processes: HashMap<String, ManagedProcess>,
    on_event: EventCallback,
}

struct ManagedProcess {
    config: ServerConfig,
    child: Option<Child>,
    status: ProcessStatus,
    discovery: Option<DiscoveryResult>,
}

impl ProcessManager {
    pub fn new(on_event: EventCallback) -> Self {
        Self {
            processes: HashMap::new(),
            on_event,
        }
    }

    /// Spawn a server process. Emits `Started` + `ServerAdded` events.
    pub fn start(&mut self, config: &ServerConfig) -> ProcessResult<u32> {
        let id = config.id.clone();

        if self.processes.contains_key(&id) {
            return Err(ProcessError::AlreadyManaged(id));
        }

        config
            .validate()
            .map_err(|errs| ProcessError::ValidationFailed(errs.join("; ")))?;

        tracing::info!(server_id = %id, "Starting: {} {}", config.command, config.args.join(" "));

        let (mut child, pid) = Self::spawn_process(config)?;

        if let Some(stdout) = child.stdout.take() {
            Self::spawn_log_reader(
                &format!("mcp-{id}-stdout"),
                &id,
                stdout,
                Arc::clone(&self.on_event),
                |id, line| ProcessEvent::Stdout { id, line },
            );
        }
        if let Some(stderr) = child.stderr.take() {
            Self::spawn_log_reader(
                &format!("mcp-{id}-stderr"),
                &id,
                stderr,
                Arc::clone(&self.on_event),
                |id, line| ProcessEvent::Stderr { id, line },
            );
        }

        self.processes.insert(
            id.clone(),
            ManagedProcess {
                config: config.clone(),
                child: Some(child),
                status: ProcessStatus::Running {
                    pid,
                    started_at: Instant::now(),
                },
                discovery: None,
            },
        );

        let name = config.name.clone();
        (self.on_event)(ProcessEvent::Started {
            id: id.clone(),
            pid,
        });
        (self.on_event)(ProcessEvent::ServerAdded { id, name });

        Ok(pid)
    }

    /// Spawn + MCP discovery. Emits `DiscoveryCompleted` on success.
    pub fn start_and_discover(&mut self, config: &ServerConfig) -> ProcessResult<u32> {
        let id = config.id.clone();

        if self.processes.contains_key(&id) {
            return Err(ProcessError::AlreadyManaged(id));
        }

        config
            .validate()
            .map_err(|errs| ProcessError::ValidationFailed(errs.join("; ")))?;

        tracing::info!(server_id = %id, "Starting + discovering: {} {}", config.command, config.args.join(" "));

        let (mut child, pid) = Self::spawn_process(config)?;

        // Capture stderr immediately. Stdout goes to McpClient.
        if let Some(stderr) = child.stderr.take() {
            Self::spawn_log_reader(
                &format!("mcp-{id}-stderr"),
                &id,
                stderr,
                Arc::clone(&self.on_event),
                |id, line| ProcessEvent::Stderr { id, line },
            );
        }

        let event_tx = Arc::clone(&self.on_event);
        let id_c = id.clone();
        std::thread::Builder::new()
            .name(format!("mcp-{id}-discover"))
            .spawn(
                move || match McpClient::new(&mut child).and_then(|mut c| c.discover()) {
                    Ok(result) => {
                        tracing::info!(
                            server_id = %id_c,
                            "MCP discovery: {} tools, {} resources",
                            result.tools.len(), result.resources.len()
                        );
                        event_tx(ProcessEvent::DiscoveryCompleted { id: id_c, result });
                    }
                    Err(e) => {
                        tracing::warn!(server_id = %id_c, "MCP discovery failed: {e}");
                    }
                },
            )
            .map_err(|e| ProcessError::SpawnFailed(format!("discovery thread: {e}")))?;

        self.processes.insert(
            id.clone(),
            ManagedProcess {
                config: config.clone(),
                child: None,
                status: ProcessStatus::Running {
                    pid,
                    started_at: Instant::now(),
                },
                discovery: None,
            },
        );

        let name = config.name.clone();
        (self.on_event)(ProcessEvent::Started {
            id: id.clone(),
            pid,
        });
        (self.on_event)(ProcessEvent::ServerAdded { id, name });

        Ok(pid)
    }

    /// Stop a server. Emits `Stopped` + `ServerRemoved`.
    pub fn stop_and_remove(&mut self, id: &str) -> ProcessResult<()> {
        let proc = self
            .processes
            .get_mut(id)
            .ok_or_else(|| ProcessError::NotManaged(id.to_string()))?;

        if !proc.status.is_running() {
            return Err(ProcessError::NotRunning(id.to_string()));
        }

        tracing::info!(server_id = %id, "Stopping server process");

        if let Some(mut child) = proc.child.take() {
            let pid = child.id();
            #[cfg(unix)]
            unsafe {
                #[expect(clippy::cast_possible_wrap, reason = "PIDs fit in i32")]
                libc::kill(pid as i32, libc::SIGTERM);
            }
            #[cfg(not(unix))]
            {
                let _ = child.kill();
            }

            if Self::wait_with_timeout(&mut child, std::time::Duration::from_secs(5)).is_none() {
                tracing::warn!(server_id = %id, "SIGKILL escalation");
                #[cfg(unix)]
                unsafe {
                    #[expect(clippy::cast_possible_wrap, reason = "PIDs fit in i32")]
                    libc::kill(pid as i32, libc::SIGKILL);
                }
                let _ = child.wait();
            }
        }

        proc.status = ProcessStatus::Stopped;
        proc.discovery = None;

        (self.on_event)(ProcessEvent::Stopped { id: id.to_string() });
        (self.on_event)(ProcessEvent::ServerRemoved { id: id.to_string() });

        Ok(())
    }

    /// Shut down all running servers. Called on app exit.
    pub fn shutdown_all(&mut self) {
        let ids: Vec<String> = self
            .processes
            .iter()
            .filter(|(_, p)| p.status.is_running())
            .map(|(id, _)| id.clone())
            .collect();

        for id in ids {
            if let Err(e) = self.stop_and_remove(&id) {
                tracing::warn!(server_id = %id, "Error during shutdown: {e}");
            }
        }
    }

    pub fn status(&self, id: &str) -> Option<&ProcessStatus> {
        self.processes.get(id).map(|p| &p.status)
    }

    pub fn is_running(&self, id: &str) -> bool {
        self.processes
            .get(id)
            .is_some_and(|p| p.status.is_running())
    }

    pub fn discovery(&self, id: &str) -> Option<&DiscoveryResult> {
        self.processes.get(id).and_then(|p| p.discovery.as_ref())
    }

    /// Iterate over all managed server IDs.
    pub fn server_ids(&self) -> impl Iterator<Item = &String> {
        self.processes.keys()
    }

    // ── Internal ──────────────────────────────────────────────────

    fn spawn_process(config: &ServerConfig) -> ProcessResult<(Child, u32)> {
        let mut cmd = Command::new(&config.command);
        cmd.args(&config.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        if let Some(ref wd) = config.working_dir {
            cmd.current_dir(wd);
        }
        for (key, value) in &config.env {
            cmd.env(key, value);
        }

        let child = cmd
            .spawn()
            .map_err(|e| ProcessError::SpawnFailed(e.to_string()))?;
        let pid = child.id();
        Ok((child, pid))
    }

    fn spawn_log_reader<F>(
        thread_name: &str,
        id: &str,
        reader: impl std::io::Read + Send + 'static,
        on_event: Arc<dyn Fn(ProcessEvent) + Send + Sync>,
        event_fn: F,
    ) where
        F: Fn(String, String) -> ProcessEvent + Send + 'static,
    {
        let id = id.to_string();
        let id_for_log = id.clone();
        let name = thread_name.to_string();
        if let Err(e) = std::thread::Builder::new().name(name).spawn(move || {
            let reader = std::io::BufReader::new(reader);
            for line in reader.lines() {
                match line {
                    Ok(text) => on_event(event_fn(id.clone(), text)),
                    Err(e) => {
                        tracing::debug!(server_id = %id, "Log read error: {e}");
                        break;
                    }
                }
            }
        }) {
            tracing::warn!(server_id = %id_for_log, "Failed to spawn log reader: {e}");
        }
    }

    fn wait_with_timeout(
        child: &mut Child,
        timeout: std::time::Duration,
    ) -> Option<std::process::ExitStatus> {
        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) => return Some(status),
                Ok(None) => {
                    if start.elapsed() >= timeout {
                        return None;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                Err(e) => {
                    tracing::warn!("Error waiting for child: {e}");
                    return None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_config(id: &str, cmd: &str) -> ServerConfig {
        ServerConfig {
            id: id.into(),
            name: id.into(),
            command: cmd.into(),
            args: vec![],
            env: HashMap::new(),
            working_dir: None,
            auto_start: false,
            handshake_timeout_secs: 10,
        }
    }

    fn make_manager() -> ProcessManager {
        ProcessManager::new(Arc::new(|_| {}))
    }

    #[test]
    fn start_and_stop_sleep_process() {
        let mut mgr = make_manager();
        mgr.start(&make_config("test-sleep", "sleep")).unwrap();
        assert!(mgr.is_running("test-sleep"));
        mgr.stop_and_remove("test-sleep").unwrap();
        assert!(!mgr.is_running("test-sleep"));
    }

    #[test]
    fn start_invalid_config() {
        let mut mgr = make_manager();
        let config = ServerConfig {
            id: String::new(),
            name: String::new(),
            command: String::new(),
            args: vec![],
            env: HashMap::new(),
            working_dir: None,
            auto_start: false,
            handshake_timeout_secs: 10,
        };
        let err = mgr.start(&config).unwrap_err();
        assert!(err.to_string().contains("Validation"));
    }

    #[test]
    fn start_nonexistent_command() {
        let mut mgr = make_manager();
        let err = mgr
            .start(&make_config("bad", "this-command-does-not-exist-12345"))
            .unwrap_err();
        assert!(err.to_string().contains("Failed to spawn"));
    }

    #[test]
    fn stop_not_managed() {
        let mut mgr = make_manager();
        let err = mgr.stop_and_remove("nonexistent").unwrap_err();
        assert!(err.to_string().contains("not managed"));
    }

    #[test]
    fn status_tracking() {
        let mut mgr = make_manager();
        let config = make_config("status-test", "sleep");
        assert!(mgr.status("status-test").is_none());
        mgr.start(&config).unwrap();
        assert!(mgr.status("status-test").unwrap().is_running());
        mgr.stop_and_remove("status-test").unwrap();
        assert!(!mgr.status("status-test").unwrap().is_running());
    }

    #[test]
    fn shutdown_all_kills_running() {
        let mut mgr = make_manager();
        mgr.start(&make_config("s1", "sleep")).unwrap();
        mgr.start(&make_config("s2", "sleep")).unwrap();
        mgr.shutdown_all();
        assert!(!mgr.is_running("s1"));
        assert!(!mgr.is_running("s2"));
    }
}
