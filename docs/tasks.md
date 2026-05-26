# Tasks: MCP Manager — Current Status

> **Updated:** 2025-05-26  
> **Version:** 0.1.0 (Phase A–D core complete, some Phase E remaining)

## Phase A — Foundation (✅ Complete)

- [x] **A1: Initialize Cargo project**
  - `Cargo.toml` with all dependencies, `cargo build` clean
  - Files: `Cargo.toml`, `src/main.rs`

- [x] **A2: Config data model**
  - `ServerConfig` and `AppConfig` with serde, load/save working, XDG paths
  - Files: `src/config/mod.rs`, `src/config/server_config.rs`

- [x] **A3: App entry point + GTK bootstrap**
  - libadwaita window with dark theme, CSS loading, tracing
  - Files: `src/main.rs`, `src/app.rs`, `src/window.rs`

## Phase B — Process Lifecycle (✅ Complete)

- [x] **B1: ProcessManager — spawn and kill**
  - Spawn by ServerConfig, SIGTERM/SIGKILL, status tracking, 3 tests
  - Files: `src/process/mod.rs`, `src/process/manager.rs`

- [x] **B2: ProcessManager — stdout/stderr capture**
  - Piped stdout/stderr into channels, no main thread blocking
  - Files: `src/process/manager.rs` (extended)

- [x] **B3: UI — Server list sidebar**
  - Sidebar with server name + status indicator, "Add Server" button
  - Files: `src/ui/server_list.rs`

- [x] **B4: UI — Add/Edit Server dialog**
  - Form dialog with all ServerConfig fields, validation, inline errors
  - Files: `src/ui/add_server_dialog.rs`

- [x] **B5: Wire — Server lifecycle UI**
  - Start/Stop buttons wired to ProcessManager, status updates in real-time
  - Files: `src/window.rs`, `src/app.rs`

- [x] **B6: Server delete + confirmation**
  - Remove button deletes server from config and list
  - Files: `src/ui/server_list.rs` (extended)

## Phase C — MCP Integration (✅ Complete)

- [x] **C1: MCP protocol types**
  - JSON-RPC 2.0 types for initialize, tools/list, resources/list, prompts/list
  - Files: `src/mcp/mod.rs`, `src/mcp/types.rs`

- [x] **C2: MCP client — handshake**
  - Initialize handshake, receive capabilities
  - Files: `src/mcp/client.rs`

- [x] **C3: MCP client — tool and resource discovery**
  - tools/list, resources/list, prompts/list with pagination
  - Files: `src/mcp/client.rs` (extended)

- [x] **C4: Wire — server start triggers MCP discovery**
  - Auto-discovery on server start, results via ProcessEvent
  - Files: `src/window.rs` (handle_process_event)

- [ ] **C5: UI — Tools tab in detail pane**
  - _Planned:_ Tools list with name + description columns

- [ ] **C6: UI — Resources tab in detail pane**
  - _Planned:_ Resources list with URI + name + MIME type columns

## Phase D — Monitoring & Polish (Partial)

- [x] **D1: Resource monitor — polling engine**
  - CPU/memory polling every 2 seconds, ResourceSnapshot events
  - Files: `src/process/monitor.rs`

- [x] **D2: UI — Monitor tab**
  - CPU bar, memory label, uptime in detail notebook tab
  - Files: `src/ui/resource_monitor.rs`

- [x] **D3: UI — Log viewer**
  - Live stdout/stderr in monospace text view, auto-scroll, line buffering
  - Files: `src/ui/log_viewer.rs`

- [x] **D4: System tray integration** (stub)
  - Stub struct ready for D-Bus StatusNotifierItem implementation
  - Files: `src/tray.rs`

- [x] **D5: Preferences persistence**
  - Window size, maximized state saved on close, restored on launch
  - Files: `src/window.rs`, `src/config/server_config.rs`

- [ ] **D6: Auto-start on app launch**
  - _Planned:_ Servers with `auto_start: true` start automatically

## Phase E — Hardening (Partial)

- [x] **E1: Error handling sweep**
  - thiserror types, anyhow propagation, `#![expect(dead_code)]` for WIP modules
  - Files: `src/error.rs`, all `src/` files

- [x] **E2: Unit tests — config**
  - Config round-trip, validation edge cases (inline `#[cfg(test)]`)
  - Files: `src/config/server_config.rs` (tests inline)

- [x] **E3: Integration tests — process lifecycle**
  - Spawn success/failure, kill, status tracking (3 tests)
  - Files: `src/process/manager.rs` (tests inline)

- [ ] **E4: Integration tests — MCP client**
  - _Planned:_ Handshake, tools/list parsing, timeout handling

- [x] **E5: Clippy + fmt pass**
  - Zero clippy warnings, nightly fmt for import ordering
  - CI-ready

- [x] **E6: Desktop file**
  - `com.mcpmanager.MCPManager.desktop` with correct exec, categories
  - Files: `data/com.mcpmanager.MCPManager.desktop`

- [x] **E7: README + docs**
  - README with badges, install, architecture, features
  - CONTRIBUTING.md, CHANGELOG.md, LICENSE
  - Files: `README.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, `LICENSE`

## Remaining Work (v0.2+)

| ID | Task | Priority |
|---|---|---|
| C5 | Tools tab UI in detail pane | High |
| C6 | Resources tab UI in detail pane | High |
| D4 | Full tray icon (D-Bus StatusNotifierItem) | Medium |
| D6 | Auto-start servers on app launch | Medium |
| E4 | MCP client integration tests | Medium |
| — | Flatpak distribution | Low |
| — | Dark/Light theme toggle | Low |
| — | Flatpak CI/CD | Low |

## Test Summary

```
19 tests, 0 benchmarks
- Config: serialize/deserialize round-trip, validation, defaults
- Process: spawn success, spawn failure, kill/stop, status tracking
```
