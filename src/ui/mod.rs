//! User interface widgets for MCP Manager.
//!
//! Built with GTK 4 and libadwaita following GNOME HIG patterns.

use glib::{prelude::*, subclass::prelude::*};

mod add_server_dialog;
mod import_dialog;
mod log_viewer;
mod resource_monitor;
mod server_list;

pub use add_server_dialog::AddServerDialog;
pub use import_dialog::ImportDialog;
pub use log_viewer::LogViewer;
pub use resource_monitor::ResourceMonitorWidget;
pub use server_list::ServerList;

/// `GObject` representing a single row in the server list.
mod imp {
    use std::cell::RefCell;

    use glib::{Properties, prelude::*, subclass::prelude::*};

    #[derive(Debug, Default, Properties)]
    #[properties(wrapper_type = super::ServerRow)]
    pub struct ServerRow {
        #[property(get, set)]
        id: RefCell<String>,
        #[property(get, set)]
        name: RefCell<String>,
        #[property(get, set)]
        status: RefCell<String>,
        #[property(get, set)]
        is_running: RefCell<bool>,
        #[property(get, set)]
        cpu_pct: RefCell<f64>,
        #[property(get, set)]
        memory_mb: RefCell<u64>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ServerRow {
        const NAME: &'static str = "McpServerRow";
        type Type = super::ServerRow;
    }

    impl ObjectImpl for ServerRow {}
}

glib::wrapper! {
    pub struct ServerRow(ObjectSubclass<imp::ServerRow>);
}

impl Default for ServerRow {
    fn default() -> Self {
        glib::Object::builder().build()
    }
}

impl ServerRow {
    pub fn new(id: &str, name: &str, status: &str, is_running: bool) -> Self {
        glib::Object::builder()
            .property("id", id)
            .property("name", name)
            .property("status", status)
            .property("is-running", is_running)
            .build()
    }
}
