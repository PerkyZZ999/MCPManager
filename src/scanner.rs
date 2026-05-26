//! Machine scanner — discovers MCP servers from configs, package managers, and PATH.

use std::{collections::HashMap, path::PathBuf};

use crate::config::ServerConfig;

/// A discovered MCP server ready for the user to import.
#[derive(Debug, Clone)]
pub struct DiscoveredServer {
    pub config: ServerConfig,
    /// Human-readable source description (e.g. "Claude Desktop Config")
    pub source: String,
}

impl DiscoveredServer {
    fn new(name: &str, command: &str, args: Vec<String>, source: &str) -> Self {
        let id = slugify(name);
        Self {
            config: ServerConfig {
                id,
                name: name.into(),
                command: command.into(),
                args,
                env: HashMap::new(),
                working_dir: None,
                auto_start: false,
                handshake_timeout_secs: 10,
            },
            source: source.into(),
        }
    }
}

/// Slugify a name into a valid server ID.
fn slugify(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

// ── Claude Desktop Config ────────────────────────────────────────

fn claude_config_paths() -> Vec<PathBuf> {
    let home = dirs::home_dir().unwrap_or_default();
    vec![
        home.join(".config/Claude/claude_desktop_config.json"),
        home.join(".config/claude/claude_desktop_config.json"),
        home.join(".config/claude-desktop/config.json"),
    ]
}

#[derive(serde::Deserialize)]
struct ClaudeDesktopConfig {
    #[serde(rename = "mcpServers", default)]
    mcp_servers: HashMap<String, ClaudeMcpServer>,
}

#[derive(serde::Deserialize)]
struct ClaudeMcpServer {
    command: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    env: HashMap<String, String>,
}

fn scan_claude_config() -> Vec<DiscoveredServer> {
    let mut found = Vec::new();

    for path in &claude_config_paths() {
        if !path.exists() {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(path) else {
            continue;
        };
        let Ok(config): Result<ClaudeDesktopConfig, _> = serde_json::from_str(&content) else {
            continue;
        };

        for (name, server) in &config.mcp_servers {
            found.push(DiscoveredServer::new(
                name,
                &server.command,
                server.args.clone(),
                &format!(
                    "Claude Desktop ({})",
                    path.file_name().unwrap_or_default().to_string_lossy()
                ),
            ));
        }
    }

    found
}

// ── Hermes Agent Config ──────────────────────────────────────────

fn hermes_config_path() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join(".hermes/config.yaml"))
}

fn scan_hermes_config() -> Vec<DiscoveredServer> {
    let Some(path) = hermes_config_path() else {
        return Vec::new();
    };
    if !path.exists() {
        return Vec::new();
    }
    let Ok(content) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };

    let mut found = Vec::new();
    let mut in_mcp = false;
    let mut current_name = String::new();

    for line in content.lines() {
        let trimmed = line.trim();

        // Detect top-level "mcp:" or "mcpServers:"
        if trimmed == "mcp:" || trimmed == "mcpServers:" || trimmed == "mcp_servers:" {
            in_mcp = true;
            continue;
        }

        // Exit mcp section on next top-level key
        if in_mcp && !trimmed.starts_with("  ") && !trimmed.is_empty() && !trimmed.starts_with('#')
        {
            in_mcp = false;
        }

        if in_mcp {
            // Server name — indented, ends with ':'
            if let Some(name) = trimmed.strip_suffix(':')
                && !name.starts_with('#')
                && !name.contains(' ')
            {
                current_name = name.trim().to_string();
            }

            // command: ...
            if let Some(cmd) = trimmed.strip_prefix("command:") {
                let cmd = cmd.trim().trim_matches('"').to_string();
                if !cmd.is_empty() && !current_name.is_empty() {
                    found.push(DiscoveredServer::new(
                        &current_name,
                        &cmd,
                        Vec::new(),
                        "Hermes Agent Config",
                    ));
                }
            }
        }
    }

    found
}

// ── npm Global Packages ──────────────────────────────────────────

fn scan_npm_global() -> Vec<DiscoveredServer> {
    let mut found = Vec::new();

    let npm_root = std::process::Command::new("npm")
        .args(["root", "-g"])
        .output()
        .ok()
        .and_then(|o| {
            if o.status.success() {
                String::from_utf8(o.stdout).ok()
            } else {
                None
            }
        });

    let Some(root) = npm_root else {
        return found;
    };
    let root = PathBuf::from(root.trim());

    let org_dir = root.join("@modelcontextprotocol");
    if !org_dir.is_dir() {
        return found;
    }

    let Ok(entries) = std::fs::read_dir(&org_dir) else {
        return found;
    };

    for entry in entries.flatten() {
        let pkg_path = entry.path();
        let pkg_name = pkg_path.file_name().unwrap_or_default().to_string_lossy();

        if !pkg_name.starts_with("server-") {
            continue;
        }

        // Check for package.json to get real name
        let pkg_json = pkg_path.join("package.json");
        let display_name = std::fs::read_to_string(&pkg_json).ok().map_or_else(
            || pkg_name.to_string(),
            |content| {
                serde_json::from_str::<serde_json::Value>(&content)
                    .ok()
                    .and_then(|val| val["name"].as_str().map(String::from))
                    .unwrap_or_else(|| pkg_name.to_string())
            },
        );

        // Derive server name from package: "server-filesystem" → "Filesystem"
        let friendly = pkg_name
            .strip_prefix("server-")
            .unwrap_or(&pkg_name)
            .split('-')
            .map(|w| {
                let mut c = w.chars();
                match c.next() {
                    None => String::new(),
                    Some(first) => first.to_uppercase().collect::<String>() + c.as_str(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ");

        found.push(DiscoveredServer::new(
            &friendly,
            "npx",
            vec!["-y".into(), display_name],
            "npm global (@modelcontextprotocol)",
        ));
    }

    found
}

// ── PATH Binaries ────────────────────────────────────────────────

/// Known MCP server binary name patterns.
const KNOWN_MCP_BINARIES: &[&str] = &[
    "mcp-server-filesystem",
    "mcp-server-github",
    "mcp-server-git",
    "mcp-server-postgres",
    "mcp-server-sqlite",
    "mcp-server-puppeteer",
    "mcp-server-brave-search",
    "mcp-server-fetch",
    "mcp-server-memory",
    "mcp-server-sequential-thinking",
    "mcp-server-time",
    "mcp-server-everything",
    "mcp-server-playwright",
    "mcp-server-docker",
    "uvx",
];

fn scan_path_binaries() -> Vec<DiscoveredServer> {
    let mut found = Vec::new();
    let mut seen = std::collections::HashSet::new();

    let path_var = std::env::var("PATH").unwrap_or_default();

    for dir in path_var.split(':') {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };

        for entry in entries.flatten() {
            let fname = entry.file_name();
            let name = fname.to_string_lossy();

            let Some(&binary) = KNOWN_MCP_BINARIES.iter().find(|&&n| name.as_ref() == n) else {
                continue;
            };

            // Skip uvx — it's not a server itself
            if binary == "uvx" {
                continue;
            }

            if !seen.insert(name.to_string()) {
                continue;
            }

            let friendly = binary
                .strip_prefix("mcp-server-")
                .unwrap_or(binary)
                .split('-')
                .map(|w| {
                    let mut c = w.chars();
                    match c.next() {
                        None => String::new(),
                        Some(first) => first.to_uppercase().collect::<String>() + c.as_str(),
                    }
                })
                .collect::<Vec<_>>()
                .join(" ");

            found.push(DiscoveredServer::new(
                &friendly,
                binary,
                Vec::new(),
                "PATH (found in system)",
            ));
        }
    }

    // Scan for pipx-installed MCP servers
    if let Ok(output) = std::process::Command::new("pipx")
        .args(["list", "--json"])
        .output()
        && output.status.success()
        && let Ok(json) = serde_json::from_slice::<serde_json::Value>(&output.stdout)
        && let Some(venvs) = json["venvs"].as_object()
    {
        for (name, _venv) in venvs {
            if name.contains("mcp") || name.contains("server") {
                found.push(DiscoveredServer::new(
                    name,
                    "pipx",
                    vec!["run".into(), name.clone()],
                    "pipx (installed package)",
                ));
            }
        }
    }

    found
}

// ── Orchestrator ─────────────────────────────────────────────────

/// Run all scanners and return deduplicated results.
pub fn scan_all() -> Vec<DiscoveredServer> {
    let mut all = Vec::new();

    tracing::info!("Scanning for MCP servers...");

    let claude = scan_claude_config();
    tracing::info!("  Claude config: {} found", claude.len());
    all.extend(claude);

    let hermes = scan_hermes_config();
    tracing::info!("  Hermes config: {} found", hermes.len());
    all.extend(hermes);

    let npm = scan_npm_global();
    tracing::info!("  npm global: {} found", npm.len());
    all.extend(npm);

    let path_bins = scan_path_binaries();
    tracing::info!("  PATH binaries: {} found", path_bins.len());
    all.extend(path_bins);

    // Deduplicate by server ID
    let mut seen = std::collections::HashSet::new();
    all.retain(|s| seen.insert(s.config.id.clone()));

    tracing::info!("Scan complete: {} unique servers found", all.len());
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_basic() {
        assert_eq!(slugify("Filesystem"), "filesystem");
        assert_eq!(slugify("My Server"), "my-server");
        assert_eq!(slugify("Brave Search"), "brave-search");
        assert_eq!(slugify("  Spaces  "), "spaces");
    }

    #[test]
    fn discovered_server_new() {
        let ds = DiscoveredServer::new("Test", "cmd", vec!["arg1".into()], "test source");
        assert_eq!(ds.config.id, "test");
        assert_eq!(ds.config.name, "Test");
        assert_eq!(ds.config.command, "cmd");
        assert_eq!(ds.config.args, vec!["arg1"]);
        assert_eq!(ds.source, "test source");
    }
}
