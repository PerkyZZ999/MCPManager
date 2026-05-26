use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin},
    time::{Duration, Instant},
};

use serde_json::Value;

use super::types::{
    ClientCapabilities, ClientInfo, DiscoveryResult, InitializeParams, InitializeResult,
    JsonRpcNotification, JsonRpcRequest, ListPromptsResult, ListResourcesResult, ListToolsResult,
    Prompt, Resource, Tool,
};

/// Error during MCP client operations.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum McpError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("JSON-RPC error ({code}): {message}")]
    Rpc { code: i64, message: String },
    #[error("Handshake timeout after {0:?}")]
    Timeout(Duration),
    #[error("Protocol error: {0}")]
    Protocol(String),
    #[error("Server does not support {0}")]
    Unsupported(String),
}

/// Timeout for MCP handshake.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

/// MCP client for communicating with a server process over stdio.
///
/// Takes ownership of the child's stdin and stdout during discovery.
/// After discovery is complete, the stdout is released.
pub struct McpClient {
    stdin: ChildStdin,
    reader: BufReader<Box<dyn std::io::Read + Send>>,
    next_id: u64,
}

impl McpClient {
    /// Create a new MCP client from a spawned child process.
    /// Takes ownership of stdin and stdout.
    pub fn new(child: &mut Child) -> Result<Self, McpError> {
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| McpError::Protocol("stdin not available".into()))?;

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| McpError::Protocol("stdout not available".into()))?;

        Ok(Self {
            stdin,
            reader: BufReader::new(Box::new(stdout)),
            next_id: 1,
        })
    }

    /// Perform full MCP handshake: initialize → initialized.
    pub fn initialize(&mut self) -> Result<InitializeResult, McpError> {
        let params = InitializeParams {
            protocol_version: "2025-11-25".into(),
            capabilities: ClientCapabilities::default(),
            client_info: ClientInfo {
                name: "mcp-manager".into(),
                title: Some("MCP Manager".into()),
                version: env!("CARGO_PKG_VERSION").into(),
                description: Some("Native Linux desktop app to manage MCP servers.".into()),
                icons: vec![],
                website_url: Some("https://github.com/mcp-manager".into()),
            },
        };

        let result: InitializeResult =
            self.call("initialize", Some(serde_json::to_value(&params)?))?;

        // Send initialized notification
        self.notify("notifications/initialized", None)?;

        tracing::info!(
            server = %result.server_info.name,
            version = %result.server_info.version,
            protocol = %result.protocol_version,
            "MCP handshake complete"
        );

        Ok(result)
    }

    /// List tools exposed by the server.
    pub fn list_tools(&mut self) -> Result<Vec<Tool>, McpError> {
        let result: ListToolsResult = self.call("tools/list", None)?;
        tracing::info!(count = result.tools.len(), "Discovered tools");
        Ok(result.tools)
    }

    /// List resources exposed by the server.
    pub fn list_resources(&mut self) -> Result<Vec<Resource>, McpError> {
        let result: ListResourcesResult = self.call("resources/list", None)?;
        tracing::info!(count = result.resources.len(), "Discovered resources");
        Ok(result.resources)
    }

    /// List prompts exposed by the server.
    pub fn list_prompts(&mut self) -> Result<Vec<Prompt>, McpError> {
        let result: ListPromptsResult = self.call("prompts/list", None)?;
        tracing::info!(count = result.prompts.len(), "Discovered prompts");
        Ok(result.prompts)
    }

    /// Perform full discovery: handshake + list tools + list resources + list prompts.
    pub fn discover(&mut self) -> Result<DiscoveryResult, McpError> {
        let init = self.initialize()?;

        let tools = self.list_tools().unwrap_or_else(|e| {
            tracing::warn!("Failed to list tools: {e}");
            Vec::new()
        });
        let resources = self.list_resources().unwrap_or_else(|e| {
            tracing::warn!("Failed to list resources: {e}");
            Vec::new()
        });
        let prompts = self.list_prompts().unwrap_or_else(|e| {
            tracing::warn!("Failed to list prompts: {e}");
            Vec::new()
        });

        Ok(DiscoveryResult {
            server_info: init.server_info,
            protocol_version: init.protocol_version,
            capabilities: init.capabilities,
            tools,
            resources,
            prompts,
        })
    }

    // ── Internal helpers ──────────────────────────────────────────

    /// Send a JSON-RPC request and wait for the matching response.
    fn call<R: serde::de::DeserializeOwned>(
        &mut self,
        method: &str,
        params: Option<Value>,
    ) -> Result<R, McpError> {
        let id = self.next_id;
        self.next_id += 1;

        let request = JsonRpcRequest::new(method, id, params);
        self.send(&request)?;

        // Read responses until we find ours
        let deadline = Instant::now() + HANDSHAKE_TIMEOUT;

        loop {
            if Instant::now() > deadline {
                return Err(McpError::Timeout(HANDSHAKE_TIMEOUT));
            }

            let line = self.read_line()?;

            // Skip empty lines and non-JSON (server log output)
            let line = line.trim();
            if line.is_empty() || !line.starts_with('{') {
                continue;
            }

            let value: Value = serde_json::from_str(line)?;

            // Check for JSON-RPC error
            if let Some(error) = value.get("error") {
                let id_val = value.get("id").and_then(serde_json::Value::as_u64);
                if id_val == Some(id) {
                    let code = error
                        .get("code")
                        .and_then(serde_json::Value::as_i64)
                        .unwrap_or(-1);
                    let message = error
                        .get("message")
                        .and_then(|m| m.as_str())
                        .unwrap_or("Unknown error")
                        .to_string();
                    return Err(McpError::Rpc { code, message });
                }
            }

            // Check for our result
            if let Some(result) = value.get("result") {
                let id_val = value.get("id").and_then(serde_json::Value::as_u64);
                if id_val == Some(id) {
                    return Ok(serde_json::from_value(result.clone())?);
                }
                // Different id — might be a notification or delayed response, skip
            }
        }
    }

    /// Send a JSON-RPC notification (no response expected).
    fn notify(&mut self, method: &str, params: Option<Value>) -> Result<(), McpError> {
        let notification = JsonRpcNotification::new(method, params);
        self.send(&notification)?;
        Ok(())
    }

    /// Write a JSON-RPC message to stdin (one line, followed by newline).
    fn send<T: serde::Serialize>(&mut self, msg: &T) -> Result<(), McpError> {
        let mut json = serde_json::to_string(msg)?;
        json.push('\n');
        self.stdin.write_all(json.as_bytes())?;
        self.stdin.flush()?;
        Ok(())
    }

    /// Read one line from stdout.
    fn read_line(&mut self) -> Result<String, McpError> {
        let mut line = String::new();
        self.reader.read_line(&mut line)?;
        Ok(line)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, Write},
        process::{Command, Stdio},
    };

    use super::*;

    /// Helper: build a fake JSON-RPC response string.
    fn json_rpc_result(id: u64, result: &Value) -> String {
        serde_json::to_string(&serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": result
        }))
        .unwrap()
    }

    /// Helper: spawn a simple bash script that acts as an MCP echo server.
    /// Responds to initialize and tools/list with canned responses.
    fn spawn_fake_mcp_server() -> std::process::Child {
        let script = r#"
        read -r line
        echo '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-11-25","capabilities":{"tools":{"listChanged":true}},"serverInfo":{"name":"fake-server","title":"Fake Server","version":"0.1"}}}'
        read -r line
        read -r line
        echo '{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"fake_tool","title":"Fake Tool","description":"A fake tool","inputSchema":{"type":"object"}}]}}'
        "#;

        Command::new("bash")
            .arg("-c")
            .arg(script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("failed to spawn fake MCP server")
    }

    #[test]
    fn test_initialize() {
        let mut child = spawn_fake_mcp_server();
        let mut client = McpClient::new(&mut child).unwrap();

        let result = client.initialize().unwrap();
        assert_eq!(result.server_info.name, "fake-server");
        assert_eq!(result.protocol_version, "2025-11-25");
        assert!(result.capabilities.supports_tools());
    }

    #[test]
    fn test_list_tools() {
        let mut child = spawn_fake_mcp_server();
        let mut client = McpClient::new(&mut child).unwrap();

        client.initialize().unwrap();
        let tools = client.list_tools().unwrap();

        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].name, "fake_tool");
        assert_eq!(tools[0].description.as_deref(), Some("A fake tool"));
    }

    #[test]
    fn test_discover_full() {
        let mut child = spawn_fake_mcp_server();
        let mut client = McpClient::new(&mut child).unwrap();

        let discovery = client.discover().unwrap();
        assert_eq!(discovery.server_info.name, "fake-server");
        assert_eq!(discovery.tools.len(), 1);
    }

    #[test]
    fn test_missing_stdin() {
        // Child without stdin is not possible via std::process, but
        // we can test that McpClient::new fails if stdin is None.
        let mut child = Command::new("true")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        child.wait().unwrap(); // wait so we don't leak

        // Re-spawn without stdin access
        let mut child2 = Command::new("sleep")
            .arg("0.1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();

        let result = McpClient::new(&mut child2);
        assert!(result.is_err());
        let _ = child2.wait();
    }
}
