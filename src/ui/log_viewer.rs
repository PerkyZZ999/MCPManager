use std::{cell::RefCell, rc::Rc};

use gtk4 as gtk;
use gtk4::prelude::*;

/// Maximum lines to keep in the log buffer.
const DEFAULT_MAX_LINES: usize = 2000;

/// Live log viewer with auto-scroll and line cap.
pub struct LogViewer {
    container: gtk::Box,
    text_view: gtk::TextView,
    buffer: gtk::TextBuffer,
    line_count: Rc<RefCell<usize>>,
    max_lines: usize,
}

impl LogViewer {
    pub fn new() -> Self {
        Self::with_max_lines(DEFAULT_MAX_LINES)
    }

    pub fn with_max_lines(max_lines: usize) -> Self {
        let buffer = gtk::TextBuffer::builder().build();

        let text_view = gtk::TextView::builder()
            .buffer(&buffer)
            .editable(false)
            .monospace(true)
            .vexpand(true)
            .hexpand(true)
            .css_classes(["view"])
            .build();

        let scrolled = gtk::ScrolledWindow::builder()
            .child(&text_view)
            .vexpand(true)
            .hexpand(true)
            .build();

        let header = gtk::Label::builder()
            .label("Output")
            .css_classes(["heading"])
            .xalign(0.0)
            .margin_start(12)
            .margin_top(6)
            .margin_bottom(6)
            .build();

        let clear_btn = gtk::Button::builder()
            .label("Clear")
            .css_classes(["flat"])
            .halign(gtk::Align::End)
            .margin_end(12)
            .build();

        let toolbar = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .hexpand(true)
            .build();
        toolbar.append(&header);
        toolbar.append(&clear_btn);

        let container = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .build();
        container.append(&toolbar);
        container.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        container.append(&scrolled);

        // Wire clear button
        let line_count = Rc::new(RefCell::new(0_usize));
        let lc = line_count.clone();
        let buf_clone = buffer.clone();
        clear_btn.connect_clicked(move |_| {
            buf_clone.set_text("");
            *lc.borrow_mut() = 0;
        });

        Self {
            container,
            text_view,
            buffer,
            line_count,
            max_lines,
        }
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.container
    }

    /// Append a line of text. Auto-scrolls if at the bottom.
    /// Trims old lines if over `max_lines`.
    pub fn append_line(&self, text: &str) {
        let mut line_count = self.line_count.borrow_mut();
        *line_count += 1;

        // Trim from beginning if we've exceeded max_lines
        if *line_count > self.max_lines {
            let mut start = self.buffer.start_iter();
            let mut end = start;
            end.forward_lines(1);
            self.buffer.delete(&mut start, &mut end);
            *line_count = self.max_lines;
        }

        // Append at end
        let mut end = self.buffer.end_iter();
        let timestamp = chrono_now();
        let line = format!("[{timestamp}] {text}\n");
        self.buffer.insert(&mut end, &line);

        // Auto-scroll to bottom if already there
        if let Some(adj) = self.text_view.vadjustment() {
            let was_at_bottom = adj.value() + adj.page_size() >= adj.upper() - 10.0;
            if was_at_bottom {
                let mark = self
                    .buffer
                    .create_mark(None, &self.buffer.end_iter(), false);
                self.text_view.scroll_to_mark(&mark, 0.0, false, 0.0, 0.0);
                self.buffer.delete_mark(&mark);
            }
        }
    }

    /// Clear all log content.
    pub fn clear(&self) {
        self.buffer.set_text("");
        *self.line_count.borrow_mut() = 0;
    }
}

impl Default for LogViewer {
    fn default() -> Self {
        Self::new()
    }
}

/// Quick timestamp string (HH:MM:SS). Avoids pulling in chrono as a dep.
fn chrono_now() -> String {
    use std::time::SystemTime;

    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();

    let secs = now.as_secs();
    let hours = (secs / 3600) % 24;
    let minutes = (secs % 3600) / 60;
    let seconds = secs % 60;

    format!("{hours:02}:{minutes:02}:{seconds:02}")
}
