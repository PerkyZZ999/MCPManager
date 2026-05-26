use gtk4 as gtk;
use gtk4::prelude::*;
use libadwaita as adw;

use crate::window::MainWindow;

const APP_ID: &str = "com.mcpmanager.MCPManager";

/// The GTK Application subclass for MCP Manager.
pub struct App {
    app: adw::Application,
}

impl App {
    pub fn new() -> Self {
        let app = adw::Application::builder()
            .application_id(APP_ID)
            .flags(gio::ApplicationFlags::empty())
            .build();

        app.connect_startup(|app| {
            Self::on_startup(app);
        });
        app.connect_activate(|app| {
            Self::on_activate(app);
        });

        Self { app }
    }

    pub fn run(&self) -> glib::ExitCode {
        self.app.run()
    }

    fn on_startup(_app: &adw::Application) {
        // Initialize tracing
        tracing_subscriber::fmt()
            .with_env_filter(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
            )
            .init();

        tracing::info!("MCP Manager starting up");

        // Force dark theme
        let style_mgr = adw::StyleManager::default();
        style_mgr.set_color_scheme(adw::ColorScheme::ForceDark);
        tracing::info!("Dark theme applied");

        // Load CSS styling
        let provider = gtk::CssProvider::new();
        provider.load_from_string(include_str!("style.css"));

        if let Some(display) = gtk::gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
            tracing::info!("Custom stylesheet loaded");
        }
    }

    fn on_activate(app: &adw::Application) {
        // Reuse existing window or create a new one
        if let Some(window) = app.active_window() {
            window.present();
            return;
        }

        let window = MainWindow::new(app);
        window.present();
    }
}
