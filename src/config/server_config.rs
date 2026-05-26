use std::{collections::HashMap, path::PathBuf};

use anyhow::Context;
use serde::{Deserialize, Serialize};

/// Configuration for a single MCP server instance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    /// Unique identifier (slug, e.g. "filesystem")
    pub id: String,
    /// Human-readable display name
    pub name: String,
    /// Shell command to launch the server
    pub command: String,
    /// Command arguments
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    /// Environment variables injected into the server process
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub env: HashMap<String, String>,
    /// Working directory (None = inherit from MCP Manager)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub working_dir: Option<PathBuf>,
    /// Auto-start this server when MCP Manager launches
    #[serde(default)]
    pub auto_start: bool,
    /// Timeout in seconds for MCP initialize handshake
    #[serde(default = "default_handshake_timeout")]
    pub handshake_timeout_secs: u32,
}

/// Default window width.
const DEFAULT_WINDOW_WIDTH: i32 = 900;
/// Default window height.
const DEFAULT_WINDOW_HEIGHT: i32 = 700;
/// Default sidebar width.
const DEFAULT_SIDEBAR_WIDTH: i32 = 250;
/// Default log buffer line count.
const DEFAULT_LOG_BUFFER: usize = 2000;
/// Default resource poll interval in seconds.
const DEFAULT_POLL_INTERVAL: u64 = 2;
/// Default MCP handshake timeout in seconds.
const DEFAULT_HANDSHAKE_TIMEOUT: u32 = 10;

fn default_handshake_timeout() -> u32 {
    DEFAULT_HANDSHAKE_TIMEOUT
}

impl ServerConfig {
    /// Validate required fields. Returns Ok(()) or a list of error messages.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();
        if self.id.trim().is_empty() {
            errors.push("ID is required".into());
        }
        if self.id.contains(char::is_whitespace) {
            errors.push("ID must not contain whitespace".into());
        }
        if self.name.trim().is_empty() {
            errors.push("Name is required".into());
        }
        if self.command.trim().is_empty() {
            errors.push("Command is required".into());
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

/// App-level preferences persisted alongside server configs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preferences {
    /// Main window width in pixels
    #[serde(default = "default_window_width")]
    pub window_width: i32,
    /// Main window height in pixels
    #[serde(default = "default_window_height")]
    pub window_height: i32,
    /// Whether the window was maximized on last close
    #[serde(default)]
    pub window_maximized: bool,
    /// Sidebar pane width in pixels
    #[serde(default = "default_sidebar_width")]
    pub sidebar_width: i32,
    /// Maximum lines to keep in the log buffer
    #[serde(default = "default_log_buffer")]
    pub log_buffer_lines: usize,
    /// Seconds between resource usage polls
    #[serde(default = "default_poll_interval")]
    pub resource_poll_interval_secs: u64,
}

fn default_window_width() -> i32 {
    DEFAULT_WINDOW_WIDTH
}
fn default_window_height() -> i32 {
    DEFAULT_WINDOW_HEIGHT
}
fn default_sidebar_width() -> i32 {
    DEFAULT_SIDEBAR_WIDTH
}
fn default_log_buffer() -> usize {
    DEFAULT_LOG_BUFFER
}
fn default_poll_interval() -> u64 {
    DEFAULT_POLL_INTERVAL
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            window_width: DEFAULT_WINDOW_WIDTH,
            window_height: DEFAULT_WINDOW_HEIGHT,
            window_maximized: false,
            sidebar_width: DEFAULT_SIDEBAR_WIDTH,
            log_buffer_lines: DEFAULT_LOG_BUFFER,
            resource_poll_interval_secs: DEFAULT_POLL_INTERVAL,
        }
    }
}

/// Root configuration file structure.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    /// Schema version for future migrations
    pub version: u32,
    /// All configured MCP servers
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub servers: Vec<ServerConfig>,
    /// App preferences
    #[serde(default)]
    pub preferences: Preferences,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: 1,
            servers: Vec::new(),
            preferences: Preferences::default(),
        }
    }
}

impl AppConfig {
    /// Path to the config file: `~/.config/mcp-manager/servers.json`
    pub fn config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|p| p.join("mcp-manager").join("servers.json"))
    }

    /// Load config from disk, or return defaults if the file doesn't exist.
    pub fn load() -> anyhow::Result<Self> {
        let path = Self::config_path().context("Could not determine XDG config directory")?;

        if !path.exists() {
            return Ok(Self::default());
        }

        let content = std::fs::read_to_string(&path)
            .with_context(|| format!("Failed to read config from {}", path.display()))?;

        let config: Self = serde_json::from_str(&content)
            .with_context(|| format!("Failed to parse config from {}", path.display()))?;

        Ok(config)
    }

    /// Save config to disk. Creates parent directories if needed.
    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::config_path().context("Could not determine XDG config directory")?;

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("Failed to create config directory {}", parent.display())
            })?;
        }

        let content = serde_json::to_string_pretty(self).context("Failed to serialize config")?;

        std::fs::write(&path, content)
            .with_context(|| format!("Failed to write config to {}", path.display()))?;

        tracing::info!("Config saved to {}", path.display());
        Ok(())
    }

    /// Check if any server has auto-start enabled.
    pub fn auto_start_enabled(&self) -> bool {
        self.servers.iter().any(|s| s.auto_start)
    }

    /// Add a server after validating it.
    pub fn add_server(&mut self, server: ServerConfig) -> Result<(), Vec<String>> {
        server.validate()?;

        // Check duplicate ID
        if self.servers.iter().any(|s| s.id == server.id) {
            return Err(vec![format!(
                "A server with ID '{}' already exists",
                server.id
            )]);
        }

        self.servers.push(server);
        Ok(())
    }

    /// Remove a server by ID. Returns true if it was found and removed.
    pub fn remove_server(&mut self, id: &str) -> bool {
        let len_before = self.servers.len();
        self.servers.retain(|s| s.id != id);
        self.servers.len() < len_before
    }

    /// Find a server by ID.
    pub fn find_server(&self, id: &str) -> Option<&ServerConfig> {
        self.servers.iter().find(|s| s.id == id)
    }

    /// Find a server by ID (mutable).
    pub fn find_server_mut(&mut self, id: &str) -> Option<&mut ServerConfig> {
        self.servers.iter_mut().find(|s| s.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_server(id: &str, name: &str, cmd: &str) -> ServerConfig {
        ServerConfig {
            id: id.into(),
            name: name.into(),
            command: cmd.into(),
            args: vec![],
            env: HashMap::new(),
            working_dir: None,
            auto_start: false,
            handshake_timeout_secs: 10,
        }
    }

    #[test]
    fn validate_happy_path() {
        let s = make_server("test", "Test", "echo");
        assert!(s.validate().is_ok());
    }

    #[test]
    fn validate_empty_id() {
        let s = make_server("", "Test", "echo");
        let err = s.validate().unwrap_err();
        assert!(err.iter().any(|e| e.contains("ID")));
    }

    #[test]
    fn validate_whitespace_in_id() {
        let s = make_server("test server", "Test", "echo");
        let err = s.validate().unwrap_err();
        assert!(err.iter().any(|e| e.contains("whitespace")));
    }

    #[test]
    fn validate_empty_name() {
        let s = make_server("test", "", "echo");
        let err = s.validate().unwrap_err();
        assert!(err.iter().any(|e| e.contains("Name")));
    }

    #[test]
    fn validate_empty_command() {
        let s = make_server("test", "Test", "");
        let err = s.validate().unwrap_err();
        assert!(err.iter().any(|e| e.contains("Command")));
    }

    #[test]
    fn config_round_trip() {
        let mut config = AppConfig::default();
        config
            .add_server(make_server("filesystem", "Filesystem", "npx"))
            .unwrap();

        // To JSON and back
        let json = serde_json::to_string(&config).unwrap();
        let parsed: AppConfig = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.servers.len(), 1);
        assert_eq!(parsed.servers[0].id, "filesystem");
    }

    #[test]
    fn add_duplicate_id_fails() {
        let mut config = AppConfig::default();
        config
            .add_server(make_server("dup", "First", "cmd1"))
            .unwrap();
        let err = config
            .add_server(make_server("dup", "Second", "cmd2"))
            .unwrap_err();
        assert!(err[0].contains("already exists"));
    }

    #[test]
    fn remove_server() {
        let mut config = AppConfig::default();
        config.add_server(make_server("a", "A", "cmd")).unwrap();
        assert!(config.remove_server("a"));
        assert!(!config.remove_server("a")); // already gone
        assert!(config.servers.is_empty());
    }

    #[test]
    fn config_save_load() {
        let temp = tempfile::tempdir().unwrap();
        let config_path = temp.path().join("servers.json");

        // We need to override the config path — test via serde directly
        let mut config = AppConfig::default();
        config
            .add_server(make_server("test", "Test", "echo"))
            .unwrap();

        let json = serde_json::to_string_pretty(&config).unwrap();
        std::fs::write(&config_path, &json).unwrap();

        let loaded: AppConfig =
            serde_json::from_str(&std::fs::read_to_string(&config_path).unwrap()).unwrap();

        assert_eq!(loaded.servers.len(), 1);
        assert_eq!(loaded.servers[0].id, "test");
    }
}
