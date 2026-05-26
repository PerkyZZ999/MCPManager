use std::{cell::RefCell, rc::Rc};

use gtk4 as gtk;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::{
    config::ServerConfig,
    scanner::{DiscoveredServer, scan_all},
};

/// Dialog showing discovered MCP servers for import.
pub struct ImportDialog {
    dialog: adw::Dialog,
    /// List of checkable server rows.
    checks: Rc<RefCell<Vec<gtk::CheckButton>>>,
    /// Discovered servers (kept alive so references stay valid).
    _servers: Rc<Vec<DiscoveredServer>>,
    /// Imported configs (populated after import).
    imported: Rc<RefCell<Vec<ServerConfig>>>,
}

impl ImportDialog {
    /// Scan the machine and present discovered servers in a dialog.
    pub fn new() -> Self {
        let servers = Rc::new(scan_all());
        let checks: Rc<RefCell<Vec<gtk::CheckButton>>> = Rc::new(RefCell::new(Vec::new()));
        let imported: Rc<RefCell<Vec<ServerConfig>>> = Rc::new(RefCell::new(Vec::new()));

        // ── Status label ─────────────────────────────────────────
        let status_label = if servers.is_empty() {
            "No MCP servers found on this machine.\n\nSources checked: Claude Desktop config, Hermes Agent config,\nnpm global packages, PATH binaries, pipx packages."
        } else {
            &format!(
                "Found {} server{} — select which to import:",
                servers.len(),
                if servers.len() == 1 { "" } else { "s" }
            )
        };

        // ── Server list ──────────────────────────────────────────
        let list_box = gtk::ListBox::builder()
            .css_classes(["rich-list"])
            .selection_mode(gtk::SelectionMode::None)
            .build();

        for server in servers.iter() {
            let check = gtk::CheckButton::builder().active(true).build();

            let name_label = gtk::Label::builder()
                .label(&server.config.name)
                .css_classes(["server-name"])
                .xalign(0.0)
                .hexpand(true)
                .build();

            let cmd_text = if server.config.args.is_empty() {
                server.config.command.clone()
            } else {
                format!("{} {}", server.config.command, server.config.args.join(" "))
            };
            let cmd_label = gtk::Label::builder()
                .label(&cmd_text)
                .css_classes(["command-preview"])
                .xalign(0.0)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build();

            let source_label = gtk::Label::builder()
                .label(&server.source)
                .css_classes(["source-tag"])
                .xalign(0.0)
                .build();

            let text_box = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(2)
                .hexpand(true)
                .build();
            text_box.append(&name_label);
            text_box.append(&cmd_label);
            text_box.append(&source_label);

            let row_box = gtk::Box::builder()
                .orientation(gtk::Orientation::Horizontal)
                .spacing(10)
                .css_classes(["server-row"])
                .build();
            row_box.append(&check);
            row_box.append(&text_box);

            list_box.append(&row_box);
            checks.borrow_mut().push(check);
        }

        // ── Scroll the list ──────────────────────────────────────
        let scrolled = gtk::ScrolledWindow::builder()
            .child(&list_box)
            .vexpand(true)
            .min_content_height(280)
            .build();

        // ── Select all / none ────────────────────────────────────
        let select_all_btn = gtk::Button::with_label("Select All");
        let select_none_btn = gtk::Button::with_label("Deselect All");

        {
            let checks = Rc::clone(&checks);
            select_all_btn.connect_clicked(move |_| {
                for c in checks.borrow().iter() {
                    c.set_active(true);
                }
            });
        }
        {
            let checks = Rc::clone(&checks);
            select_none_btn.connect_clicked(move |_| {
                for c in checks.borrow().iter() {
                    c.set_active(false);
                }
            });
        }

        let select_btn_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(6)
            .halign(gtk::Align::Start)
            .margin_top(8)
            .build();
        select_btn_box.append(&select_all_btn);
        select_btn_box.append(&select_none_btn);

        // ── Action buttons ───────────────────────────────────────
        let cancel_btn = gtk::Button::with_label("Cancel");
        let import_btn = gtk::Button::builder()
            .label("Import Selected")
            .css_classes(["suggested-action"])
            .sensitive(!servers.is_empty())
            .build();

        let button_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(8)
            .halign(gtk::Align::End)
            .margin_top(16)
            .hexpand(true)
            .build();
        button_box.append(&cancel_btn);
        button_box.append(&import_btn);

        // ── Main content ─────────────────────────────────────────
        let info_label = gtk::Label::builder()
            .label(status_label)
            .xalign(0.0)
            .margin_bottom(12)
            .wrap(true)
            .build();

        let content = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .vexpand(true)
            .margin_top(18)
            .margin_bottom(18)
            .margin_start(20)
            .margin_end(20)
            .build();
        content.append(&info_label);
        content.append(&scrolled);
        if !servers.is_empty() {
            content.append(&select_btn_box);
        }
        content.append(&button_box);

        // ── Dialog ───────────────────────────────────────────────
        let title_bar = adw::WindowTitle::new("Scan for MCP Servers", "");

        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&title_bar);
        toolbar.set_content(Some(&content));

        let dialog = adw::Dialog::builder()
            .child(&toolbar)
            .content_width(540)
            .content_height(500)
            .title("Scan for MCP Servers")
            .build();

        // ── Wire buttons ─────────────────────────────────────────
        {
            let dialog_ref = dialog.clone();
            cancel_btn.connect_clicked(move |_| {
                dialog_ref.force_close();
            });
        }

        {
            let dialog_ref = dialog.clone();
            let checks = Rc::clone(&checks);
            let servers = Rc::clone(&servers);
            let imported = Rc::clone(&imported);
            import_btn.connect_clicked(move |_| {
                let selected: Vec<ServerConfig> = checks
                    .borrow()
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.is_active())
                    .filter_map(|(i, _)| servers.get(i))
                    .map(|s| s.config.clone())
                    .collect();

                *imported.borrow_mut() = selected;
                dialog_ref.force_close();
            });
        }

        Self {
            dialog,
            checks,
            _servers: servers,
            imported,
        }
    }

    /// Present the dialog to the user.
    pub fn present(&self, parent: &impl IsA<gtk::Widget>) {
        self.dialog.present(Some(parent));
    }

    /// Return the list of server configs the user selected for import.
    pub fn imported_servers(&self) -> Vec<ServerConfig> {
        self.imported.borrow().clone()
    }
}
