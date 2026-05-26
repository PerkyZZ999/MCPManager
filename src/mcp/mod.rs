//! MCP protocol types (JSON-RPC 2.0) and client for server discovery.
//!
//! Implements the [Model Context Protocol 2025-11-25 specification].
//!
//! [Model Context Protocol 2025-11-25 specification]: https://modelcontextprotocol.io/specification/2025-11-25

pub mod client;
pub mod types;

pub use client::{McpClient, McpError};
pub use types::{
    ClientCapabilities, ClientInfo, DiscoveryResult, InitializeParams, InitializeResult,
    JsonRpcNotification, JsonRpcRequest, ListPromptsResult, ListResourcesResult, ListToolsResult,
    Prompt, Resource, ServerCapabilities, ServerInfo, Tool, ToolAnnotations,
};
