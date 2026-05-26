# MCP Manager

**Native Linux desktop application to manage MCP (Model Context Protocol) servers.**

Built with Rust, GTK4, and libadwaita. MCP 2025-11-25 spec compliant.

[![Rust](https://img.shields.io/badge/rust-1.95+-orange.svg)](https://www.rust-lang.org)
[![GTK](https://img.shields.io/badge/GTK-4.22+-blue.svg)](https://gtk.org)
[![libadwaita](https://img.shields.io/badge/libadwaita-1.9+-blueviolet.svg)](https://gnome.pages.gitlab.gnome.org/libadwaita/)
[![MCP](https://img.shields.io/badge/MCP-2025--11--25-purple.svg)](https://modelcontextprotocol.io)
[![License](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)

MCP Manager replaces the tedious workflow of managing MCP servers via terminal with a clean, native GTK4 GUI. Add, configure, start, stop, and monitor your MCP servers — all from one window.

> **Screenshot coming soon**

## Features

- **Server Management** — Add, edit, remove, start, and stop MCP servers with a clean form dialog
- **Machine Scanner** — Auto-discovers MCP servers from Claude Desktop config, Hermes Agent config, npm global packages, PATH binaries, and pipx
- **Live Monitoring** — Real-time CPU and memory usage per server process
- **Log Viewer** — Live stdout/stderr streaming with auto-scroll and line buffering
- **MCP Discovery** — Auto-discovers tools, resources, and prompts on server start
- **Responsive Layout** — Adaptive sidebar that auto-collapses on narrow windows
- **System Tray** — Background operation via StatusNotifierItem (KDE, GNOME, etc.)
- **XDG Compliant** — Config stored in `~/.config/mcp-manager/servers.json`

## Quick Start

### Prerequisites

- **Rust** 1.95+ (install via [rustup](https://rustup.rs))
- **GTK 4.22+** and **libadwaita 1.9+**

```bash
# Arch / CachyOS
sudo pacman -S gtk4 libadwaita

# Ubuntu / Debian
sudo apt install libgtk-4-dev libadwaita-1-dev

# Fedora
sudo dnf install gtk4-devel libadwaita-devel
```

### Build & Run

```bash
git clone https://github.com/YOUR_USER/mcp-manager.git
cd mcp-manager
cargo build --release
cargo run
```

### Install

```bash
# Install binary
sudo cp target/release/mcp-manager /usr/local/bin/

# Install desktop entry
cp data/com.mcpmanager.MCPManager.desktop ~/.local/share/applications/
```

## Architecture

```
src/
├── main.rs              # Entry point, module declarations
├── app.rs               # AdwApplication: CSS, tracing, theme
├── window.rs            # Main window: NavigationSplitView layout
├── tray.rs              # System tray icon (StatusNotifierItem stub)
├── error.rs             # Error types (thiserror)
├── scanner.rs           # Machine scanner: auto-discover MCP servers
├── style.css            # Design system CSS (378 lines)
├── config/
│   ├── mod.rs
│   └── server_config.rs # JSON persistence via XDG_CONFIG_HOME
├── process/
│   ├── mod.rs
│   ├── manager.rs       # Spawn, kill, monitor child processes
│   └── monitor.rs       # CPU/memory polling (sysinfo)
├── mcp/
│   ├── mod.rs
│   ├── types.rs         # MCP 2025-11-25 protocol types (JSON-RPC 2.0)
│   └── client.rs        # Initialize, tools/list, resources/list
└── ui/
    ├── mod.rs
    ├── server_list.rs        # Sidebar ListView with GObject model
    ├── add_server_dialog.rs  # Modal form dialog with validation
    ├── import_dialog.rs      # Scan & import discovered servers
    ├── resource_monitor.rs   # CPU bar, memory, uptime display
    └── log_viewer.rs         # Live log with auto-scroll + line cap
```

### Tech Stack

| Layer | Choice |
|---|---|
| Language | Rust (edition 2024) |
| GUI | GTK 4.22+ + libadwaita 1.9+ |
| Serialization | serde / serde_json |
| Process monitoring | sysinfo |
| Async runtime | tokio (timers, channels) |
| System tray | tray-icon (StatusNotifierItem) |
| Logging | tracing / tracing-subscriber |
| Error handling | anyhow / thiserror |

### Design System

Dark theme with a minimal, professional aesthetic:

| Token | Value | Usage |
|---|---|---|
| `bg-primary` | `#121214` | Window background |
| `bg-secondary` | `#1C1C1F` | Elevated surfaces |
| `accent` | `#2563EB` | Royal blue highlights |
| `text-primary` | `#FAFAFA` | Headings, labels |
| `text-secondary` | `#A1A1AA` | Descriptions, captions |
| `success` | `#22C55E` | Running status |
| `danger` | `#EF4444` | Error status, destructive actions |

## MCP Protocol Compliance

Implements MCP **2025-11-25** specification:

- JSON-RPC 2.0 framing
- `initialize` → `notifications/initialized` handshake
- `tools/list`, `resources/list`, `prompts/list` discovery
- Pagination support (`cursor` / `nextCursor`)
- Expanded tool/resource metadata (titles, icons, annotations, execution hints)
- Full client capability declaration (roots, sampling, elicitation, tasks)

## Development

```bash
cargo build              # Debug build
cargo run                # Run directly
cargo test               # Run all tests (21 tests)
cargo clippy             # Lint
cargo +nightly fmt       # Format with nightly import ordering
```

### Environment Variables

| Variable | Default | Description |
|---|---|---|
| `RUST_LOG` | `info` | Tracing log level (`trace`, `debug`, `info`, `warn`, `error`) |
| `GTK_DEBUG` | — | Set to `interactive` for GTK Inspector |

## Roadmap

- [x] Machine scanner (Claude Desktop, Hermes, npm, PATH, pipx)
- [x] Server management (add, edit, remove, start, stop)
- [x] Live log viewer with auto-scroll
- [x] Resource monitoring (CPU, memory)
- [x] MCP protocol handshake + discovery
- [x] Responsive adaptive layout
- [x] System tray integration (stub)
- [ ] Full tray icon (D-Bus StatusNotifierItem)
- [ ] Server detail pane (tools, resources, config tabs)
- [ ] Auto-start on app launch
- [ ] Flatpak distribution
- [ ] Dark/Light theme toggle

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines on code style, PR process, and testing requirements.

## License

MIT — see [LICENSE](LICENSE) for details.
