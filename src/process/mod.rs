//! Process lifecycle management for MCP servers.

pub mod manager;
pub mod monitor;

pub use manager::{EventCallback, ProcessEvent, ProcessManager, ProcessStatus};
pub use monitor::{ResourceMonitor, ResourceSnapshot};
