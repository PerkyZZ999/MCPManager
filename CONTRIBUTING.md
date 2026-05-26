# Contributing to MCP Manager

Thanks for your interest in contributing!

## Getting Started

```bash
git clone https://github.com/YOUR_USER/mcp-manager.git
cd mcp-manager
cargo build
cargo test
```

## Code Style

- **Rust edition 2024** — all code targets the latest stable Rust
- **Formatting:** `cargo +nightly fmt` (nightly required for import ordering)
- **Linting:** `cargo clippy` — must pass with zero warnings
- **Naming:** `snake_case` for functions/variables, `PascalCase` for types, descriptive over abbreviated
- **Documentation:** All public items must have `///` doc comments
- **Error handling:** Use `anyhow` for app-level, custom error types via `thiserror` for library code
- **No `unwrap()`** outside test code — use `?` and proper error propagation
- **Logging:** Use `tracing` macros (`info!`, `warn!`, `error!`), never `println!`

## Before Submitting

```bash
cargo fmt --check        # Format check
cargo clippy             # Zero warnings
cargo test               # All 19 tests pass
cargo build --release    # Release build succeeds
```

## Pull Request Process

1. **Branch:** Create from `main` with a descriptive name (`feat/`, `fix/`, `docs/`, `refactor/`)
2. **Scope:** Keep PRs focused — one feature or fix per PR
3. **Tests:** Add tests for new functionality
4. **Documentation:** Update relevant docs if API or behavior changes
5. **Commit style:** Use present-tense, descriptive messages:

```
feat: add server auto-start on app launch
fix: prevent sidebar width from going below minimum
docs: update README with Flatpak install instructions
```

## Architecture Decisions

- **GTK main thread:** All UI updates happen on the GTK main thread. Background work uses glib channels (`glib::timeout_add_local`) to communicate back.
- **Process management:** Child processes are spawned with piped stdout/stderr. Reader threads push lines into channels consumed by the UI on the main thread.
- **Config persistence:** Single JSON file at `~/.config/mcp-manager/servers.json`. Schema versioned for future migrations.
- **System tray:** Currently a stub. Full implementation planned via D-Bus StatusNotifierItem (avoids GTK3/GTK4 type conflicts with `tray-icon`/`libappindicator`).
- **Responsive layout:** `AdwNavigationSplitView` provides adaptive sidebar that auto-collapses on narrow windows (~720px threshold).

## Questions?

Open an issue on GitHub.
