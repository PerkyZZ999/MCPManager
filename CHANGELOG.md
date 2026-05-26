# Changelog

## [0.1.0] — Unreleased

### Added

- Machine scanner: auto-discovers MCP servers from:
  - **Claude Desktop** config (`~/.config/Claude/claude_desktop_config.json`)
  - **Hermes Agent** config (`~/.hermes/config.yaml`)
  - **npm global** packages (`@modelcontextprotocol/server-*`)
  - **PATH** binaries (14 known MCP server names)
  - **pipx** installed packages
- Import dialog with checkboxes, select-all/deselect-all, per-server source attribution
- Server management: add, edit, remove, start, stop MCP servers via GTK4 GUI
- Server list sidebar with status indicators (running/stopped/error)
- Add/Edit server dialog with form validation (name, ID, command, args, env, working dir)
- Live log viewer with auto-scroll and configurable line buffer
- Resource monitor: CPU usage bar, memory display, uptime per server
- MCP protocol handshake: `initialize` → `notifications/initialized`
- MCP discovery: auto-fetch tools and resources on server start (`tools/list`, `resources/list`)
- MCP 2025-11-25 spec compliance: JSON-RPC 2.0, pagination, expanded metadata, capability declaration
- Responsive layout via `AdwNavigationSplitView` (sidebar auto-collapses on narrow windows)
- Content width clamping via `AdwClamp` for readability on wide screens
- System tray icon stub (StatusNotifierItem planned)
- Window state persistence (size, maximized) across restarts
- XDG-compliant config storage (`~/.config/mcp-manager/servers.json`)
- Dark theme design system (378-line CSS)
- 19 unit and integration tests
- MIT License

### Architecture

- 19 source files across 5 modules (config, process, mcp, ui, tray)
- GTK 4.22+ / libadwaita 1.9+, Rust edition 2024
- Background process management via tokio + glib channel communication
- Process monitoring via `sysinfo` crate
