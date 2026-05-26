# Spec: MCP Manager

## Objective

**What:** A native Linux desktop application to manage MCP (Model Context Protocol) servers — start, stop, configure, monitor, and inspect them from a single GUI.

**Why:** The MCP ecosystem is growing rapidly. Developers and AI users run multiple MCP servers concurrently (e.g., filesystem, browser, database, GitHub). Managing them currently means:
- Editing JSON configs by hand
- `ps aux | grep mcp` to check status
- Tail logs in separate terminal windows
- No visibility into tools/resources each server exposes
- No resource usage monitoring per server

MCP Manager replaces this with a native GTK4 GUI that feels like a first-class Linux desktop tool.

**Who:** Developers and power users running local MCP servers on Linux. Users of Claude Desktop, Hermes Agent, Continue, Cursor, and other MCP clients.

**Success looks like:**
- Add a new MCP server in under 30 seconds (name, command, args, env vars)
- Start/stop any server with one click
- See real-time log output per server
- Browse tools and resources exposed by each server
- See CPU/memory usage per server process
- App lives in system tray, doesn't get in the way

## Tech Stack

| Layer | Choice | Rationale |
|-------|--------|-----------|
| Language | Rust (edition 2024) | Performance, safety, native GTK bindings |
| GUI toolkit | GTK 4.18+ + libadwaita 1.7+ | Native Wayland, HIG-compliant |
| Build system | Cargo + Meson (Flatpak later) | Standard Rust tooling |
| Process management | `std::process::Command` + `/proc` polling | Direct, no overhead |
| System monitoring | `sysinfo` crate | CPU, memory, uptime per process |
| MCP protocol | Custom minimal client (stdio transport) | Tool/resource discovery |
| Config storage | `serde_json` → `~/.config/mcp-manager/servers.json` | Simple, human-readable |
| Log storage | Files in `~/.local/share/mcp-manager/logs/` | Tail-able, persistent |
| State persistence | `serde_json` snapshots | Startup/shutdown state restore |
| async runtime | `tokio` or `async-std` (via `glib` main loop integration) | Non-blocking I/O for log streaming |

## Commands

```bash
# Development
cargo build                          # Debug build
cargo run                            # Run directly
cargo test                           # Run all tests
cargo clippy -- -D warnings          # Lint (strict)
cargo fmt --check                    # Format check

# Release
cargo build --release                # Optimized build

# Profiling
cargo run --features=tracing         # With trace logging
G_MESSAGES_DEBUG=all cargo run       # GTK debug output
GTK_DEBUG=interactive cargo run      # GTK Inspector
```

## Project Structure

```
mcp-manager/
├── Cargo.toml                    # Workspace root
├── src/
│   ├── main.rs                   # Entry point, app init
│   ├── app.rs                    # AdwApplication subclass
│   ├── window.rs                 # Main window
│   ├── tray.rs                   # System tray integration
│   ├── config/
│   │   ├── mod.rs                # Config module
│   │   └── server_config.rs      # ServerConfig struct + persistence
│   ├── process/
│   │   ├── mod.rs                # Process module
│   │   ├── manager.rs            # ProcessManager: spawn, kill, monitor
│   │   └── monitor.rs            # Resource monitoring (CPU, mem)
│   ├── mcp/
│   │   ├── mod.rs                # MCP protocol module
│   │   ├── client.rs             # MCP stdio client (handshake, tools/list)
│   │   └── types.rs              # MCP protocol types
│   ├── ui/
│   │   ├── mod.rs                # UI module
│   │   ├── server_list.rs        # Sidebar: server list
│   │   ├── server_detail.rs      # Detail pane: tools, resources, config
│   │   ├── log_viewer.rs         # Log output viewer
│   │   ├── add_server_dialog.rs  # Add/edit server dialog
│   │   └── resource_monitor.rs   # CPU/memory bars
│   └── logging.rs                # Log capture and routing
├── data/
│   ├── icons/                    # Application icons
│   └── com.mcpmanager.MCPManager.desktop
├── tests/
│   ├── integration/
│   │   └── process_tests.rs      # Process spawn/kill tests
│   └── unit/
│       ├── config_tests.rs
│       └── mcp_tests.rs
├── docs/
│   ├── spec.md                   # This file
│   ├── plan.md                   # Technical plan
│   └── tasks.md                  # Task breakdown
└── README.md
```

## Code Style

```rust
// Naming: snake_case, descriptive, no abbreviations
// Structs: PascalCase
// Enums: PascalCase, variants PascalCase

use std::path::PathBuf;
use serde::{Deserialize, Serialize};

/// Configuration for a single MCP server instance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    /// Unique identifier (slug)
    pub id: String,
    /// Display name
    pub name: String,
    /// Shell command to launch the server
    pub command: String,
    /// Command arguments
    #[serde(default)]
    pub args: Vec<String>,
    /// Environment variables
    #[serde(default)]
    pub env: std::collections::HashMap<String, String>,
    /// Working directory (optional)
    pub working_dir: Option<PathBuf>,
    /// Auto-start on app launch
    #[serde(default)]
    pub auto_start: bool,
    /// Timeout in seconds for MCP handshake
    #[serde(default = "default_timeout")]
    pub handshake_timeout_secs: u32,
}

fn default_timeout() -> u32 { 10 }

impl ServerConfig {
    /// Validate that required fields are present and command exists.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();
        if self.id.is_empty() { errors.push("id is required".into()); }
        if self.name.is_empty() { errors.push("name is required".into()); }
        if self.command.is_empty() { errors.push("command is required".into()); }
        if errors.is_empty() { Ok(()) } else { Err(errors) }
    }
}
```

**Conventions:**
- All public items documented with `///`
- Error handling: `anyhow` for app-level, custom error types for library code
- No `unwrap()` or `expect()` outside tests — use `?` and proper error propagation
- Logging via `tracing` crate (not `println!`)
- GTK signal handlers return `glib::Propagation` or `Inhibit`
- `Rc<RefCell<>>` for shared UI state where needed, `Arc<Mutex<>>` for cross-thread

## Testing Strategy

| Level | Framework | Location | Coverage Target |
|-------|-----------|----------|-----------------|
| Unit | `cargo test` | `tests/unit/` | >80% on lib code |
| Integration | `cargo test` | `tests/integration/` | Process lifecycle, config round-trip |
| UI/Manual | Manual checklist | n/a | Smoke test each dialog and interaction |

**What gets tested:**
- `ServerConfig` serialization/deserialization round-trip
- `ServerConfig::validate()` edge cases
- Process spawn success/failure
- Process kill + cleanup
- Config file read/write
- MCP message parsing (valid/invalid JSON-RPC)

**What does NOT get automated tests (manual QA checklist instead):**
- GTK widget layout and rendering
- System tray behavior (platform-specific)
- File dialog interactions

**Test helpers:**
- Fake MCP server binary (simple echo JSON-RPC server) for integration tests
- Temp directories for config/data isolation

## Boundaries

### Always Do
- Run `cargo fmt` and `cargo clippy` before commits
- Write doc comments on all public items
- Use tracing crate for logging (not println)
- Validate user input in dialogs before saving
- Check command exists before adding a server

### Ask First
- Adding new crate dependencies beyond the initial set
- Changing the config file format (breaks user data)
- Adding Flatpak/manifest files (packaging decisions)
- Significant UI layout changes beyond the planned structure

### Never Do
- Run MCP servers as root or with elevated privileges
- Ship with hardcoded API keys or secrets
- Execute arbitrary commands beyond the configured server command
- Block the GTK main thread with synchronous I/O

## Success Criteria

- [ ] Add a server via dialog → appears in sidebar → can start → logs appear
- [ ] Stop a running server → process exits → status updates to "stopped"
- [ ] CPU and memory shown for each running server, updates every 2 seconds
- [ ] View tools list for a running server (via MCP `tools/list`)
- [ ] Config survives app restart (servers, positions, preferences)
- [ ] System tray icon present, click toggles window visibility
- [ ] App compiles on Arch Linux (CachyOS) with `cargo build`
- [ ] `cargo clippy -- -D warnings` passes clean
- [ ] All unit + integration tests pass
- [ ] Zero `unwrap()` calls outside test code

## Open Questions

1. **System tray icon format?** — SVG? PNG? Symbolic icon from system theme?
2. **Multi-window or single-window?** — Single window with sidebar+detail layout proposed
3. **MCP protocol version target?** — Latest spec (2024-11-05 draft) or maintain compatibility with older?
4. **License?** — GPL-3.0 proposed, open to MIT/Apache
5. **Flatpak priority?** — Cargo-only for v1, Flatpak later?
6. **Auto-update mechanism?** — None for v1; manual `cargo install` or distro package manager
