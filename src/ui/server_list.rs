use gtk4 as gtk;
use gtk4::prelude::*;

use super::ServerRow;

/// Sidebar widget showing the list of configured MCP servers.
pub struct ServerList {
    container: gtk::Box,
    list_view: gtk::ListView,
    model: gio::ListStore,
    selection: gtk::NoSelection,
    add_button: gtk::Button,
}

impl ServerList {
    pub fn new() -> Self {
        let model = gio::ListStore::with_type(ServerRow::static_type());

        // Wrap in selection model (required by GtkListView).
        // gtk4-rs 0.11: IsA bound requires owned ref, not &T.
        let selection = gtk::NoSelection::new(Some(model.clone()));

        // Factory: how to render each row
        let factory = gtk::SignalListItemFactory::new();
        factory.connect_setup(move |_factory, item| {
            let row = Self::create_row_widget();
            if let Some(list_item) = item.downcast_ref::<gtk::ListItem>() {
                list_item.set_child(Some(&row));
            }
        });

        factory.connect_bind(move |_factory, item| {
            let Some(list_item) = item.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let Some(row_data) = list_item
                .item()
                .and_then(|obj| obj.downcast::<ServerRow>().ok())
            else {
                return;
            };
            let Some(child) = list_item.child() else {
                return;
            };
            let Some(box_row) = child.downcast_ref::<gtk::Box>() else {
                return;
            };
            Self::bind_row(&row_data, box_row);
        });

        let list_view = gtk::ListView::builder()
            .model(&selection)
            .factory(&factory)
            .css_classes(["navigation-sidebar"])
            .build();

        let scrolled = gtk::ScrolledWindow::builder()
            .child(&list_view)
            .vexpand(true)
            .min_content_width(220)
            .build();

        // Header with title + add button
        let header = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .css_classes(["toolbar"])
            .build();

        let title = gtk::Label::builder()
            .label("Servers")
            .css_classes(["heading"])
            .xalign(0.0)
            .hexpand(true)
            .build();
        header.append(&title);

        let add_button = gtk::Button::builder()
            .icon_name("list-add-symbolic")
            .tooltip_text("Add Server")
            .css_classes(["flat"])
            .build();
        header.append(&add_button);

        let container = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .build();
        container.append(&header);
        container.append(&scrolled);

        Self {
            container,
            list_view,
            model,
            selection,
            add_button,
        }
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.container
    }

    /// Returns a clone of the add button for connecting signals.
    pub fn add_button(&self) -> gtk::Button {
        self.add_button.clone()
    }

    pub fn model(&self) -> &gio::ListStore {
        &self.model
    }

    pub fn list_view(&self) -> &gtk::ListView {
        &self.list_view
    }

    pub fn add_server(&self, id: &str, name: &str, status: &str, running: bool) {
        let row = ServerRow::new(id, name, status, running);
        self.model.append(&row);
    }

    pub fn remove_server(&self, id: &str) {
        if let Some(index) = self.find_row_position(id) {
            self.model.remove(index);
        }
    }

    pub fn update_status(&self, id: &str, status: &str, running: bool) {
        let Some(index) = self.find_row_position(id) else {
            return;
        };
        let Some(item) = self.model.item(index) else {
            return;
        };
        if let Ok(row) = item.downcast::<ServerRow>() {
            row.set_status(status);
            row.set_is_running(running);
        }
    }

    // --- Private helpers ---

    fn find_row_position(&self, id: &str) -> Option<u32> {
        let n = self.model.n_items();
        for i in 0..n {
            let Some(item) = self.model.item(i) else {
                continue;
            };
            let Ok(row) = item.downcast::<ServerRow>() else {
                continue;
            };
            if row.id() == id {
                return Some(i);
            }
        }
        None
    }

    fn create_row_widget() -> gtk::Box {
        // Status dot (colored circle)
        let status_dot = gtk::DrawingArea::builder()
            .content_width(8)
            .content_height(8)
            .css_classes(["status-dot"])
            .build();

        let name_label = gtk::Label::builder()
            .xalign(0.0)
            .css_classes(["body"])
            .build();

        let detail_label = gtk::Label::builder()
            .css_classes(["caption", "dimmed"])
            .xalign(0.0)
            .build();

        let text_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(1)
            .build();
        text_box.append(&name_label);
        text_box.append(&detail_label);

        let row = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(10)
            .margin_top(4)
            .margin_bottom(4)
            .css_classes(["server-row"])
            .build();
        row.append(&status_dot);
        row.append(&text_box);

        row
    }

    fn bind_row(row_data: &ServerRow, row_widget: &gtk::Box) {
        // Status dot (first child)
        let Some(dot) = row_widget
            .first_child()
            .and_then(|c| c.downcast::<gtk::DrawingArea>().ok())
        else {
            return;
        };

        // Update CSS class based on running state
        dot.remove_css_class("running");
        dot.remove_css_class("stopped");
        dot.remove_css_class("error");
        if row_data.is_running() {
            dot.add_css_class("running");
        } else {
            dot.add_css_class("stopped");
        }

        // Text box with name + detail labels
        let Some(text_box) = row_widget
            .last_child()
            .and_then(|c| c.downcast::<gtk::Box>().ok())
        else {
            return;
        };

        if let Some(name_label) = text_box
            .first_child()
            .and_then(|c| c.downcast::<gtk::Label>().ok())
        {
            name_label.set_label(&row_data.name());
        }
        if let Some(detail_label) = text_box
            .last_child()
            .and_then(|c| c.downcast::<gtk::Label>().ok())
        {
            let detail = if row_data.is_running() {
                format!("● {}", row_data.status())
            } else {
                row_data.status().clone()
            };
            detail_label.set_label(&detail);
        }
    }
}

impl Default for ServerList {
    fn default() -> Self {
        Self::new()
    }
}
