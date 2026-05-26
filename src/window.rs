use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, Mutex},
    time::Duration,
};

use gtk4 as gtk;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::{
    config::AppConfig,
    process::{ProcessEvent, ProcessManager},
    tray::TrayIcon,
    ui::{AddServerDialog, ImportDialog, LogViewer, ResourceMonitorWidget, ServerList},
};

/// Main application window.
pub struct MainWindow {
    window: adw::ApplicationWindow,
    config: RefCell<AppConfig>,
    process_mgr: RefCell<ProcessManager>,
    _tray: Option<TrayIcon>,
    _keep_alive: (Rc<ServerList>, Rc<LogViewer>, Rc<ResourceMonitorWidget>),
}

impl MainWindow {
    pub fn new(app: &adw::Application) -> Self {
        let config = AppConfig::load().unwrap_or_else(|e| {
            tracing::warn!("Failed to load config: {e}, using defaults");
            AppConfig::default()
        });

        let prefs = &config.preferences;

        // ── Window ────────────────────────────────────────────────
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("MCP Manager")
            .default_width(prefs.window_width.max(700))
            .default_height(prefs.window_height.max(480))
            .maximized(prefs.window_maximized)
            .build();

        // ── Header bar ────────────────────────────────────────────
        let header = adw::HeaderBar::new();

        let menu_button = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .tooltip_text("Menu")
            .build();

        header.pack_end(&menu_button);

        // ── UI widgets ────────────────────────────────────────────
        let server_list = Rc::new(ServerList::new());
        for server in &config.servers {
            server_list.add_server(&server.id, &server.name, "Stopped", false);
        }

        let log_viewer = Rc::new(LogViewer::new());
        let resource_monitor = Rc::new(ResourceMonitorWidget::new());

        // ── Process manager ───────────────────────────────────────
        let events: Arc<Mutex<Vec<ProcessEvent>>> = Arc::new(Mutex::new(Vec::new()));

        let process_mgr = {
            let events = Arc::clone(&events);
            ProcessManager::new(Arc::new(move |event: ProcessEvent| {
                events.lock().unwrap().push(event);
            }))
        };

        {
            let sl = Rc::clone(&server_list);
            let events = Arc::clone(&events);
            glib::timeout_add_local(Duration::from_millis(100), move || {
                let mut guard = events.lock().unwrap();
                for event in guard.drain(..) {
                    handle_process_event(&event, &sl);
                }
                glib::ControlFlow::Continue
            });
        }

        // ── Detail pane ───────────────────────────────────────────
        let detail_notebook = gtk::Notebook::new();
        detail_notebook.append_page(log_viewer.widget(), Some(&gtk::Label::new(Some("Output"))));
        detail_notebook.append_page(
            resource_monitor.widget(),
            Some(&gtk::Label::new(Some("Resources"))),
        );
        detail_notebook.set_vexpand(true);
        detail_notebook.set_hexpand(true);

        let detail_header = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .css_classes(["detail-header"])
            .build();
        let detail_title = gtk::Label::builder()
            .label("Server Details")
            .css_classes(["title"])
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        let detail_subtitle = gtk::Label::builder()
            .label("Select a server to view details")
            .css_classes(["subtitle"])
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        detail_header.append(&detail_title);
        detail_header.append(&detail_subtitle);

        // Clamp detail content to reasonable max width
        let detail_clamp = adw::Clamp::builder()
            .child(&detail_notebook)
            .maximum_size(900)
            .tightening_threshold(600)
            .build();

        let detail_pane = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .css_classes(["detail-pane"])
            .vexpand(true)
            .hexpand(true)
            .build();
        detail_pane.append(&detail_header);
        detail_pane.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        detail_pane.append(&detail_clamp);

        // ── Sidebar ───────────────────────────────────────────────
        let sidebar_content = gtk::ScrolledWindow::builder()
            .child(server_list.widget())
            .vexpand(true)
            .min_content_width(240)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .css_classes(["navigation-sidebar"])
            .build();

        let sidebar_title = gtk::Label::builder()
            .label("Servers")
            .css_classes(["heading"])
            .xalign(0.0)
            .hexpand(true)
            .build();

        let add_button = gtk::Button::builder()
            .icon_name("list-add-symbolic")
            .tooltip_text("Add Server")
            .css_classes(["flat"])
            .build();

        let scan_button = gtk::Button::builder()
            .icon_name("edit-find-symbolic")
            .tooltip_text("Scan Machine for Servers")
            .css_classes(["flat"])
            .build();

        let sidebar_header = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .css_classes(["toolbar"])
            .build();
        sidebar_header.append(&sidebar_title);
        sidebar_header.append(&scan_button);
        sidebar_header.append(&add_button);

        let sidebar_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .vexpand(true)
            .build();
        sidebar_box.append(&sidebar_header);
        sidebar_box.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        sidebar_box.append(&sidebar_content);

        // ── NavigationSplitView: adaptive sidebar ─────────────────
        // Auto-collapses sidebar on narrow windows (under ~720px).
        // Shows a back/panel button in the header when collapsed.
        let sidebar_page = adw::NavigationPage::new(&sidebar_box, "Servers");
        let content_page = adw::NavigationPage::new(&detail_pane, "Server Details");

        let split_view = adw::NavigationSplitView::builder()
            .sidebar(&sidebar_page)
            .content(&content_page)
            .collapsed(false)
            .min_sidebar_width(220.0)
            .max_sidebar_width(380.0)
            .sidebar_width_fraction(0.32)
            .build();

        // ── ToolbarView ────────────────────────────────────────────
        let toolbar_view = adw::ToolbarView::new();
        toolbar_view.add_top_bar(&header);
        toolbar_view.set_content(Some(&split_view));

        window.set_content(Some(&toolbar_view));

        // ── Wire add button ───────────────────────────────────────
        {
            let win = window.clone();
            add_button.connect_clicked(move |_| {
                let dialog = AddServerDialog::new();
                dialog.present(&win);
            });
        }

        // ── Wire scan button ──────────────────────────────────────
        {
            let win = window.clone();
            let config_clone = Rc::new(RefCell::new(config.clone()));
            scan_button.connect_clicked(move |_| {
                let dialog = ImportDialog::new();
                dialog.present(win.clone().upcast_ref::<gtk::Widget>());
                let imported = dialog.imported_servers();
                if !imported.is_empty() {
                    let mut cfg = config_clone.borrow_mut();
                    for server in imported {
                        if let Err(errs) = cfg.add_server(server) {
                            tracing::warn!("Failed to import server: {}", errs.join(", "));
                        }
                    }
                    if let Err(e) = cfg.save() {
                        tracing::error!("Failed to save config after import: {e}");
                    } else {
                        tracing::info!("Imported servers saved to config");
                    }
                }
            });
        }

        // ── Save prefs on close ───────────────────────────────────
        {
            let window_ref = window.clone();
            window.connect_close_request(move |win| {
                if let Err(e) = Self::save_window_state(win) {
                    tracing::error!("Failed to save window state: {e}");
                }
                glib::Propagation::Proceed
            });
            window_ref.connect_destroy(|_| {
                tracing::info!("MCP Manager shutting down");
            });
        }

        // ── System tray ───────────────────────────────────────────
        let (tray_tx, tray_rx) = std::sync::mpsc::channel::<()>();
        {
            let win = window.clone();
            glib::timeout_add_local(Duration::from_millis(250), move || {
                if tray_rx.try_recv().is_ok() {
                    win.present();
                }
                glib::ControlFlow::Continue
            });
        }

        let tray = TrayIcon::new(move || {
            let _ = tray_tx.send(());
        });

        Self {
            window,
            config: RefCell::new(config),
            process_mgr: RefCell::new(process_mgr),
            _tray: Some(tray),
            _keep_alive: (server_list, log_viewer, resource_monitor),
        }
    }

    pub fn present(&self) {
        self.window.present();
    }

    fn save_window_state(win: &adw::ApplicationWindow) -> anyhow::Result<()> {
        let mut config = AppConfig::load().unwrap_or_default();
        let is_maximized = win.is_maximized();
        config.preferences.window_maximized = is_maximized;
        if !is_maximized {
            let size = win.default_size();
            config.preferences.window_width = size.0;
            config.preferences.window_height = size.1;
        }
        config.save()?;
        Ok(())
    }
}

/// Handle a process event on the GTK main thread.
fn handle_process_event(event: &ProcessEvent, server_list: &ServerList) {
    match event {
        ProcessEvent::Started { id, .. } => {
            server_list.update_status(id, "Running", true);
        }
        ProcessEvent::Stopped { id } => {
            server_list.update_status(id, "Stopped", false);
        }
        ProcessEvent::Error { id, message } => {
            server_list.update_status(id, &format!("Error: {message}"), false);
        }
        ProcessEvent::ServerAdded { id, name } => {
            server_list.add_server(id, name, "Running", true);
        }
        ProcessEvent::ServerRemoved { id } => {
            server_list.remove_server(id);
        }
        ProcessEvent::Stdout { id, line } => {
            tracing::debug!(server_id = %id, "stdout: {line}");
        }
        ProcessEvent::Stderr { id, line } => {
            tracing::debug!(server_id = %id, "stderr: {line}");
        }
        ProcessEvent::DiscoveryCompleted { id, result } => {
            let status = format!(
                "Running · {} tools · {} resources",
                result.tools.len(),
                result.resources.len()
            );
            server_list.update_status(id, &status, true);
        }
    }
}
