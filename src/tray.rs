//! System tray icon for MCP Manager via D-Bus StatusNotifierItem.
//!
//! Implements the freedesktop.org StatusNotifierItem specification
//! using `zbus` (blocking). Communication with the GTK main thread
//! goes through a `glib::Sender` channel.

use std::sync::{Arc, Mutex};
use std::thread;

use zbus::blocking::Connection;
use zbus::interface;

const SNI_PATH: &str = "/org/ayatana/NotificationItem/mcp_manager";
const SNI_IFACE: &str = "org.kde.StatusNotifierItem";
const SNI_WATCHER_SERVICE: &str = "org.kde.StatusNotifierWatcher";
const SNI_WATCHER_PATH: &str = "/StatusNotifierWatcher";
const SNI_WATCHER_IFACE: &str = "org.kde.StatusNotifierWatcher";
const APP_ID: &str = "com.mcpmanager.MCPManager";

/// System tray icon that shows/hides the main window via D-Bus StatusNotifierItem.
pub struct TrayIcon {
    /// Join handle for the D-Bus thread.
    _thread: Option<thread::JoinHandle<()>>,
    /// Shared quit flag.
    quit: Arc<Mutex<bool>>,
}

impl TrayIcon {
    /// Create and register a StatusNotifierItem tray icon.
    /// `activate_cb` is called on the GTK main thread when the user clicks the tray icon.
    pub fn new(activate_cb: impl Fn() + Send + 'static) -> Self {
        let quit = Arc::new(Mutex::new(false));
        let quit_clone = Arc::clone(&quit);

        // Wrap the callback in Arc<Mutex> so we can share it across threads
        let cb = Arc::new(Mutex::new(activate_cb));

        let thread = thread::spawn(move || {
            if let Err(e) = run_tray(cb, quit_clone) {
                tracing::warn!("Tray icon error: {e}");
            }
            tracing::info!("Tray icon thread exiting");
        });

        Self {
            _thread: Some(thread),
            quit: Arc::clone(&quit),
        }
    }

    pub fn is_active(&self) -> bool {
        !*self.quit.lock().unwrap()
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        *self.quit.lock().unwrap() = true;
    }
}

/// Run the tray D-Bus loop on a dedicated thread.
fn run_tray(
    activate_cb: Arc<Mutex<dyn Fn() + Send>>,
    quit: Arc<Mutex<bool>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let conn = Connection::session()?;

    // Request a well-known name so we're reachable on the bus
    conn.request_name(APP_ID)?;

    // ── Register the StatusNotifierItem interface ──────────────
    let iface = TrayInterface {
        activate: activate_cb,
    };
    conn.object_server().at(SNI_PATH, iface)?;

    // ── Register with StatusNotifierWatcher ────────────────────
    let service_name = conn
        .unique_name()
        .map(|n| n.to_string())
        .unwrap_or_default();
    let sni_address = format!("{}{}", service_name, SNI_PATH);

    let proxy = zbus::blocking::Proxy::new(
        &conn,
        SNI_WATCHER_SERVICE,
        SNI_WATCHER_PATH,
        SNI_WATCHER_IFACE,
    )?;

    let _: () = proxy.call("RegisterStatusNotifierItem", &(sni_address.as_str()))?;

    tracing::info!("Tray icon registered successfully");

    // ── Event loop: process D-Bus messages ─────────────────────
    while !*quit.lock().unwrap() {
        // Process next D-Bus message (blocks for up to 500ms)
        match conn.process(Some(std::time::Duration::from_millis(500))) {
            Ok(true) => {} // processed a message
            Ok(false) => {} // timeout, no message
            Err(e) => {
                tracing::warn!("D-Bus process error: {e}");
                break;
            }
        }
    }

    Ok(())
}

/// Interface object for the D-Bus StatusNotifierItem.
///
/// The `activate` callback is `Arc<Mutex<dyn Fn() + Send>>` so
/// it can be shared between the D-Bus thread and zbus's async runtime.
struct TrayInterface {
    activate: Arc<Mutex<dyn Fn() + Send>>,
}

#[interface(name = "org.kde.StatusNotifierItem")]
impl TrayInterface {
    /// User left-clicked the tray icon.
    #[zbus(name = "Activate")]
    fn activate(&self, _x: i32, _y: i32) {
        if let Ok(cb) = self.activate.lock() {
            cb();
        }
    }

    /// User middle/right-clicked the tray icon.
    #[zbus(name = "SecondaryActivate")]
    fn secondary_activate(&self, _x: i32, _y: i32) {
        if let Ok(cb) = self.activate.lock() {
            cb();
        }
    }

    /// User scrolled on the tray icon.
    #[zbus(name = "Scroll")]
    fn scroll(&self, _delta: i32, _orientation: &str) {}

    /// Context menu requested (DBusMenu path).
    #[zbus(name = "ContextMenu")]
    fn context_menu(&self, _x: i32, _y: i32) {}

    // ── Properties ──────────────────────────────────────────

    #[zbus(property)]
    fn category(&self) -> &str {
        "ApplicationStatus"
    }

    #[zbus(property)]
    fn id(&self) -> &str {
        APP_ID
    }

    #[zbus(property)]
    fn title(&self) -> &str {
        "MCP Manager"
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        "Active"
    }

    #[zbus(property)]
    fn window_id(&self) -> i32 {
        0
    }

    #[zbus(property)]
    fn icon_name(&self) -> &str {
        "network-server-symbolic"
    }

    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }
}
