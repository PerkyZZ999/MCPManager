//! Configuration data model for MCP Manager.
//!
//! Handles persistence of server configurations and app preferences
//! in `~/.config/mcp-manager/servers.json`.

mod server_config;

pub use server_config::{AppConfig, ServerConfig};
