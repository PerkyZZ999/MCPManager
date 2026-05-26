use std::{cell::RefCell, collections::HashMap, rc::Rc};

use gtk4 as gtk;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::config::ServerConfig;

/// Dialog for adding a new or editing an existing MCP server.
pub struct AddServerDialog {
    dialog: adw::Dialog,
    name_entry: gtk::Entry,
    id_entry: gtk::Entry,
    command_entry: gtk::Entry,
    args_entry: gtk::Entry,
    working_dir_entry: gtk::Entry,
    auto_start_switch: gtk::Switch,
    timeout_spin: gtk::SpinButton,
    was_saved: Rc<RefCell<bool>>,
    result: Rc<RefCell<Option<ServerConfig>>>,
}

/// Holds all form field widgets together.
struct FormFields {
    name_entry: gtk::Entry,
    id_entry: gtk::Entry,
    command_entry: gtk::Entry,
    args_entry: gtk::Entry,
    working_dir_entry: gtk::Entry,
    auto_start_switch: gtk::Switch,
    timeout_spin: gtk::SpinButton,
}

impl AddServerDialog {
    /// Create a dialog for adding a new server.
    pub fn new() -> Self {
        Self::build(None)
    }

    /// Create a dialog for editing an existing server (pre-filled).
    pub fn edit(existing: &ServerConfig) -> Self {
        Self::build(Some(existing))
    }

    fn build(existing: Option<&ServerConfig>) -> Self {
        let is_edit = existing.is_some();
        let title = if is_edit { "Edit Server" } else { "Add Server" };

        let fields = Self::create_fields(existing);

        let form = Self::build_form(&fields);

        let was_saved = Rc::new(RefCell::new(false));
        let result: Rc<RefCell<Option<ServerConfig>>> = Rc::new(RefCell::new(None));

        // Action buttons
        let cancel_button = gtk::Button::with_label("Cancel");
        let save_button = gtk::Button::builder()
            .label(if is_edit { "Save" } else { "Add" })
            .css_classes(["suggested-action"])
            .build();

        let action_bar = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(8)
            .halign(gtk::Align::End)
            .margin_start(24)
            .margin_end(24)
            .margin_bottom(12)
            .build();
        action_bar.append(&cancel_button);
        action_bar.append(&save_button);

        let content = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .build();
        content.append(&Self::separator());
        content.append(&form);
        content.append(&Self::separator());
        content.append(&action_bar);

        let dialog = adw::Dialog::builder()
            .title(title)
            .child(&content)
            .presentation_mode(adw::DialogPresentationMode::Floating)
            .build();

        Self::wire_buttons(
            &dialog,
            &cancel_button,
            &save_button,
            &was_saved,
            &result,
            &fields,
        );

        let FormFields {
            name_entry,
            id_entry,
            command_entry,
            args_entry,
            working_dir_entry,
            auto_start_switch,
            timeout_spin,
        } = fields;

        Self {
            dialog,
            name_entry,
            id_entry,
            command_entry,
            args_entry,
            working_dir_entry,
            auto_start_switch,
            timeout_spin,
            was_saved,
            result,
        }
    }

    // ── Private helpers ──────────────────────────────────────────

    fn create_fields(existing: Option<&ServerConfig>) -> FormFields {
        let name_text = existing.map_or("", |s| s.name.as_str());
        let id_text = existing.map_or("", |s| s.id.as_str());
        let cmd_text = existing.map_or("", |s| s.command.as_str());
        let args_text = existing.map_or(String::new(), |s| s.args.join(" "));
        let wd_text = existing.map_or(String::new(), |s| {
            s.working_dir
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        });

        FormFields {
            name_entry: gtk::Entry::builder()
                .placeholder_text("My MCP Server")
                .text(name_text)
                .build(),
            id_entry: gtk::Entry::builder()
                .placeholder_text("my-server")
                .text(id_text)
                .build(),
            command_entry: gtk::Entry::builder()
                .placeholder_text("npx -y @modelcontextprotocol/server-filesystem /tmp")
                .text(cmd_text)
                .build(),
            args_entry: gtk::Entry::builder()
                .placeholder_text("--arg1 --arg2 (space-separated)")
                .text(args_text)
                .build(),
            working_dir_entry: gtk::Entry::builder()
                .placeholder_text("/home/user/project (optional)")
                .text(wd_text)
                .build(),
            auto_start_switch: gtk::Switch::builder()
                .active(existing.is_some_and(|s| s.auto_start))
                .build(),
            timeout_spin: {
                let adjustment = gtk::Adjustment::builder()
                    .lower(1.0)
                    .upper(60.0)
                    .step_increment(1.0)
                    .value(existing.map_or(10.0, |s| f64::from(s.handshake_timeout_secs)))
                    .build();
                gtk::SpinButton::builder()
                    .adjustment(&adjustment)
                    .digits(0)
                    .build()
            },
        }
    }

    fn build_form(fields: &FormFields) -> gtk::Box {
        let form = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(12)
            .margin_start(24)
            .margin_end(24)
            .margin_top(12)
            .margin_bottom(12)
            .build();

        form.append(&Self::form_row("Name", &fields.name_entry));
        form.append(&Self::form_row("ID", &fields.id_entry));
        form.append(&Self::form_row("Command", &fields.command_entry));
        form.append(&Self::form_row("Arguments", &fields.args_entry));
        form.append(&Self::form_row(
            "Working Directory",
            &fields.working_dir_entry,
        ));
        form.append(&Self::form_row(
            "Auto-start",
            &Self::switch_row(&fields.auto_start_switch),
        ));
        form.append(&Self::form_row(
            "Handshake Timeout (s)",
            &fields.timeout_spin,
        ));

        form
    }

    fn wire_buttons(
        dialog: &adw::Dialog,
        cancel_button: &gtk::Button,
        save_button: &gtk::Button,
        was_saved: &Rc<RefCell<bool>>,
        result: &Rc<RefCell<Option<ServerConfig>>>,
        fields: &FormFields,
    ) {
        let dialog_ref = dialog.clone();
        let was_saved_c = Rc::clone(was_saved);
        cancel_button.connect_clicked(move |_| {
            *was_saved_c.borrow_mut() = false;
            dialog_ref.close();
        });

        let dialog_ref = dialog.clone();
        let name_e = fields.name_entry.clone();
        let id_e = fields.id_entry.clone();
        let cmd_e = fields.command_entry.clone();
        let args_e = fields.args_entry.clone();
        let wd_e = fields.working_dir_entry.clone();
        let auto = fields.auto_start_switch.clone();
        let tmo = fields.timeout_spin.clone();
        let was_saved_c = Rc::clone(was_saved);
        let result_c = Rc::clone(result);

        save_button.connect_clicked(move |_| {
            let config = ServerConfig {
                id: id_e.text().to_string(),
                name: name_e.text().to_string(),
                command: cmd_e.text().to_string(),
                args: args_e
                    .text()
                    .split_whitespace()
                    .map(String::from)
                    .filter(|s| !s.is_empty())
                    .collect(),
                env: HashMap::new(),
                working_dir: {
                    let wd = wd_e.text().to_string();
                    if wd.is_empty() {
                        None
                    } else {
                        Some(std::path::PathBuf::from(wd))
                    }
                },
                auto_start: auto.is_active(),
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "spinbutton value capped at 60"
                )]
                handshake_timeout_secs: tmo.value() as u32,
            };

            if let Err(errors) = config.validate() {
                let error_msg = errors.join("\n");
                let msg_dialog = adw::AlertDialog::builder()
                    .heading("Validation Error")
                    .body(&error_msg)
                    .build();
                msg_dialog.add_response("ok", "OK");
                msg_dialog.present(Some(&dialog_ref));
                return;
            }

            *was_saved_c.borrow_mut() = true;
            *result_c.borrow_mut() = Some(config);
            dialog_ref.close();
        });
    }

    /// Show the dialog (requires parent widget for libadwaita 0.9+).
    pub fn present(&self, parent: &impl IsA<gtk::Widget>) {
        self.dialog.present(Some(parent));
    }

    /// Check if the dialog was saved (vs cancelled).
    pub fn was_saved(&self) -> bool {
        *self.was_saved.borrow()
    }

    /// Get the server config if dialog was saved.
    pub fn into_config(self) -> Option<ServerConfig> {
        self.result.take()
    }

    fn form_row(label: &str, widget: &impl IsA<gtk::Widget>) -> gtk::Box {
        let lbl = gtk::Label::builder()
            .label(label)
            .xalign(0.0)
            .css_classes(["heading"])
            .build();

        let row = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(4)
            .build();
        row.append(&lbl);
        row.append(widget);

        row
    }

    fn switch_row(widget: &impl IsA<gtk::Widget>) -> gtk::Box {
        let row = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(4)
            .build();
        row.append(widget);
        row
    }

    fn separator() -> gtk::Separator {
        gtk::Separator::builder()
            .orientation(gtk::Orientation::Horizontal)
            .build()
    }
}
