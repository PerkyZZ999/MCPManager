# Plan: MCP Manager — Technical Blueprint

## 1. Architecture Overview

```
┌─────────────────────────────────────────────────────────┐
│                    GTK Main Thread                       │
│  ┌──────────┐  ┌──────────────┐  ┌───────────────────┐  │
│  │ TrayIcon │  │  MainWindow  │  │  AddServerDialog  │  │
│  └──────────┘  └──────┬───────┘  └───────────────────┘  │
│                       │                                   │
│              ┌────────▼────────┐                         │
│              │   AdwLeaflet    │                         │
│              │  (adaptive nav) │                         │
│              └──┬──────────┬───┘                         │
│         ┌───────▼──┐  ┌───▼──────────────┐              │
│         │ Sidebar  │  │   Detail Pane    │              │
│         │ (server  │  │  ┌─────────────┐ │              │
│         │  list)   │  │  │ Tool List   │ │              │
│         │          │  │  ├─────────────┤ │              │
│         │          │  │  │ Log Viewer  │ │              │
│         │          │  │  ├─────────────┤ │              │
│         │          │  │  │ Resource    │ │              │
│         │          │  │  │ Monitor     │ │              │
│         │          │  │  └─────────────┘ │              │
│         └──────────┘  └──────────────────┘              │
└─────────────────────────────────────────────────────────┘
                          │
                          │ glib::Sender / Receiver channels
                          ▼
┌─────────────────────────────────────────────────────────┐
│              Background Thread Pool (tokio)              │
│  ┌────────────────┐  ┌───────────────────┐              │
│  │ ProcessManager │  │  MCP Client       │              │
│  │ - spawn/kill    │  │  - handshake     │              │
│  │ - monitor       │  │  - tools/list    │              │
│  │ - log capture   │  │  - resources/list│              │
│  └────────────────┘  └───────────────────┘              │
│  ┌────────────────┐                                     │
│  │  ResourceMon   │                                     │
│  │  - sysinfo poll│                                     │
│  └────────────────┘                                     │
└─────────────────────────────────────────────────────────┘
```

## 2. Component Design

### 2.1 Process Manager (`src/process/manager.rs`)

**Responsibility:** Spawn, monitor, and kill MCP server processes.

```rust
pub struct ProcessManager {
    servers: HashMap<String, ManagedProcess>,
}

struct ManagedProcess {
    config: ServerConfig,
    child: Option<std::process::Child>,
    pid: Option<u32>,
    status: ProcessStatus,
    stdout_rx: Option<std::sync::mpsc::Receiver<String>>,
    stderr_rx: Option<std::sync::mpsc::Receiver<String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ProcessStatus {
    Stopped,
    Starting,
    Running { pid: u32, started_at: std::time::Instant },
    Error { message: String },
}
```

**Key operations:**
- `start_server(id)`: Spawn child process, capture stdout/stderr via piped threads, update status
- `stop_server(id)`: Send SIGTERM, wait with timeout, escalate to SIGKILL
- `restart_server(id)`: stop → start
- `poll_status()`: Check all managed processes, update status via glib channel

**Thread safety:** ProcessManager lives on a background thread. Communication with GTK via `glib::Sender<UiEvent>` channels.

**Log capture:** Each managed process spawns reader threads for stdout/stderr pipes. Lines are sent to a `glib::Sender<String>` that the log viewer widget receives.

### 2.2 MCP Client (`src/mcp/client.rs`)

**Responsibility:** Communicate with MCP servers over stdio using JSON-RPC 2.0.

```rust
pub struct McpClient {
    server_id: String,
    // stdin/stdout of the child process (duplicated handles)
}

pub struct Tool {
    pub name: String,
    pub description: Option<String>,
    pub input_schema: serde_json::Value,
}

pub struct Resource {
    pub uri: String,
    pub name: String,
    pub description: Option<String>,
    pub mime_type: Option<String>,
}
```

**Key operations:**
- `initialize()`: Send `initialize` request, receive capabilities
- `list_tools()`: Send `tools/list`, parse response
- `list_resources()`: Send `resources/list`, parse response
- `list_prompts()`: Send `prompts/list`, parse response

**Protocol flow:**
```
Client (us)                            MCP Server
    │                                       │
    │──── initialize ──────────────────────▶│
    │◀─── { capabilities, serverInfo } ─────│
    │                                       │
    │──── initialized ─────────────────────▶│
    │                                       │
    │──── tools/list ──────────────────────▶│
    │◀─── { tools: [...] } ─────────────────│
```

**Error handling:** Handshake timeouts, malformed JSON, server crash mid-request. All errors surfaced as `UiEvent` variants.

### 2.3 Config System (`src/config/`)

**Storage:** Single JSON file at `~/.config/mcp-manager/servers.json`

```json
{
  "version": 1,
  "servers": [
    {
      "id": "filesystem",
      "name": "Filesystem",
      "command": "npx",
      "args": ["-y", "@modelcontextprotocol/server-filesystem", "/home/user"],
      "env": {},
      "working_dir": null,
      "auto_start": false,
      "handshake_timeout_secs": 10
    }
  ],
  "preferences": {
    "window_width": 900,
    "window_height": 700,
    "window_maximized": false,
    "sidebar_width": 250,
    "log_buffer_lines": 1000,
    "resource_poll_interval_secs": 2
  }
}
```

**Types:**
```rust
#[derive(Serialize, Deserialize)]
pub struct AppConfig {
    pub version: u32,
    pub servers: Vec<ServerConfig>,
    #[serde(default)]
    pub preferences: Preferences,
}

impl AppConfig {
    pub fn load() -> anyhow::Result<Self>;
    pub fn save(&self) -> anyhow::Result<()>;
    pub fn add_server(&mut self, server: ServerConfig) -> Result<(), Vec<String>>;
    pub fn remove_server(&mut self, id: &str) -> bool;
}
```

### 2.4 Resource Monitor (`src/process/monitor.rs`)

**Responsibility:** Poll CPU and memory for managed processes.

```rust
pub struct ResourceMonitor {
    tx: glib::Sender<ResourceSnapshot>,
}

pub struct ResourceSnapshot {
    pub server_id: String,
    pub cpu_percent: f32,
    pub memory_bytes: u64,
    pub uptime_secs: u64,
}
```

**Implementation:** Uses the `sysinfo` crate. A background timer (glib timeout or tokio interval) polls every 2 seconds, computes per-process stats, sends to UI via channel.

### 2.5 UI Components (`src/ui/`)

#### 2.5.1 Server List (Sidebar)
- `GtkListView` backed by `gio::ListStore` of `ServerRow` objects
- Each row: status icon (●/◐/✗) + server name + CPU badge
- Right-click context menu: Start, Stop, Restart, Edit, Remove
- Double-click: focus detail pane on that server
- Bottom bar: "+" button to add new server

#### 2.5.2 Server Detail Pane
- `AdwToolbarView` with:
  - Header: server name + status badge + Start/Stop button
  - Tab bar (`AdwTabBar`): Tools | Resources | Logs | Monitor
  - **Tools tab:** `GtkColumnView` listing tool name + description
  - **Resources tab:** `GtkColumnView` listing resource URI + name
  - **Logs tab:** `GtkTextView` (read-only, monospace) with auto-scroll
  - **Monitor tab:** CPU bar (`GtkLevelBar`) + memory label + uptime label + environment variables table

#### 2.5.3 Add/Edit Server Dialog
- `AdwDialog` with form fields:
  - Name (required)
  - ID (auto-slug from name, editable)
  - Command (required, with file picker button)
  - Arguments (editable list with +/- buttons)
  - Environment variables (key-value table)
  - Working directory (path entry + folder picker)
  - Auto-start checkbox
  - Handshake timeout spin button
- Validate on "Save" click, show inline errors

#### 2.5.4 System Tray
- Uses `libayatana-appindicator` or direct `StatusNotifierItem` via D-Bus
- Menu: Show/Hide, Quit
- Toggle window visibility on tray icon click

### 2.6 UI Event Bus

**Pattern:** Centralized event bus to decouple components.

```rust
#[derive(Debug, Clone)]
pub enum UiEvent {
    // Server lifecycle
    ServerStarted { id: String, pid: u32 },
    ServerStopped { id: String },
    ServerError { id: String, message: String },
    ServerStatusChanged { id: String, status: ProcessStatus },

    // Log output
    ServerStdout { id: String, line: String },
    ServerStderr { id: String, line: String },

    // MCP discovery
    ToolsDiscovered { id: String, tools: Vec<Tool> },
    ResourcesDiscovered { id: String, resources: Vec<Resource> },

    // Resource monitoring
    ResourceSnapshot(ResourceSnapshot),

    // Config changes
    ServerAdded { config: ServerConfig },
    ServerRemoved { id: String },
    ServerUpdated { config: ServerConfig },
}
```

**Flow:** Background threads → `glib::Sender<UiEvent>` → main thread handler → updates GObject properties → GTK binds auto-update.

## 3. Crate Dependencies

```toml
[dependencies]
gtk4 = { version = "0.9", features = ["v4_18"] }
libadwaita = { version = "0.7", features = ["v1_7"] }
gio = "0.19"
glib = "0.19"
gtk = "0.9"  # re-exported by gtk4

# Serialization
serde = { version = "1", features = ["derive"] }
serde_json = "1"

# Async runtime (minimal usage, mostly for timers)
tokio = { version = "1", features = ["rt", "time", "sync"] }

# Process monitoring
sysinfo = "0.31"

# Error handling
anyhow = "1"
thiserror = "1"

# Logging
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }

# XDG paths
dirs = "5"

# UUID generation for new servers
uuid = { version = "1", features = ["v4"] }

# Notify tray icon (StatusNotifierItem via D-Bus)
# Option A: libayatana-appindicator (C dependency, requires -dev package)
# Option B: tray-icon crate (pure Rust, experimental)
# Decision: use tray-icon for v1, fallback to ayatana if needed
tray-icon = "0.14"

# Shell word parsing for command + args string
shell-words = "1"

[dev-dependencies]
tempfile = "3"

[profile.release]
lto = "thin"
codegen-units = 1
opt-level = 3
```

## 4. Data Flow Diagrams

### 4.1 Starting a Server
```
User clicks "Start" → UI emits action
  → ProcessManager::start_server(id)
    → Read config → validate command exists
    → std::process::Command::new() → spawn()
    → Spawn stdout reader thread → pipe lines → UiEvent::ServerStdout
    → Spawn stderr reader thread → pipe lines → UiEvent::ServerStderr
    → Store child handle + pid
    → Emit UiEvent::ServerStarted
    → Wait 500ms → McpClient::initialize() (background)
      → On success: McpClient::list_tools() → UiEvent::ToolsDiscovered
      → On failure: UiEvent::ServerError
```

### 4.2 Log Streaming
```
Child process stdout pipe
  → BufReader thread
  → read_line() loop
  → glib::Sender::send(UiEvent::ServerStdout { id, line })
  → Main thread handler
  → Append to GtkTextBuffer (with rate limiting — batch every 50ms)
  → GtkTextView auto-scrolls to end
```

### 4.3 Resource Polling
```
glib::timeout_add_seconds(2) on main thread
  → ResourceMonitor::poll()
  → sysinfo::System::refresh_processes()
  → For each managed pid: get cpu_usage, memory
  → Emit UiEvent::ResourceSnapshot per server
  → UI updates: GtkLevelBar value, labels
```

## 5. Implementation Order

Phase A — Foundation (can't skip):
1. Cargo project + dependencies
2. ServerConfig + AppConfig structs + load/save
3. CLI argument parsing (for future, minimal)
4. App entry point + empty window

Phase B — Process Lifecycle:
5. ProcessManager: spawn, kill, monitor status
6. Log capture (stdout/stderr pipe readers)
7. UI: Server list sidebar (static data first)
8. UI: Add/Edit Server dialog
9. Wire: add server → appear in list → start → see status

Phase C — MCP Integration:
10. MCP client: initialize, tools/list, resources/list
11. UI: Tools tab in detail pane
12. UI: Resources tab in detail pane
13. Wire: start server → handshake → populate tabs

Phase D — Monitoring & Polish:
14. Resource monitor (CPU/mem polling)
15. UI: Monitor tab with bars/labels
16. UI: Log viewer with auto-scroll
17. System tray integration
18. Preferences persistence (window size, sidebar width)

Phase E — Hardening:
19. Error handling pass (all failure modes)
20. Tests: config round-trip, process mock, MCP message parse
21. Clippy pass, doc pass
22. Desktop file + icon

## 6. Risk Assessment

| Risk | Likelihood | Impact | Mitigation |
|------|-----------|--------|------------|
| GTK4 Rust bindings API churn (0.x) | Medium | Low | Pin versions in Cargo.toml; test upgrades in isolation |
| MCP protocol spec changes | Medium | Medium | Target 2024-11-05 draft; version-gate protocol handling |
| System tray API instability on KDE Wayland | Medium | Medium | Use StatusNotifierItem (cross-DE standard); test on CachyOS KDE early |
| Child process zombie/orphan leaks | Low | High | SIGCHLD handler; watchdog thread; cleanup on drop |
| `libayatana-appindicator` missing on user system | Medium | Medium | Provide fallback: no tray = app minimizes to taskbar instead |
| Pipe reader thread panic kills app | Low | Medium | Catch panics in reader threads; log error; mark server as errored |

## 7. Verification Checkpoints

After Phase B: Can add a fake server (e.g., `sleep 999`), see it in list, start/stop it, see status change.
After Phase C: Can add a real MCP server (e.g., `mcp-server-filesystem`), see its tools and resources.
After Phase D: Resource bars update live; logs stream in real-time; tray icon works.
After Phase E: `cargo test && cargo clippy -- -D warnings` passes clean.
