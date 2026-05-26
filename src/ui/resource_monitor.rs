use gtk4 as gtk;
use gtk4::prelude::*;

use crate::process::ResourceSnapshot;

/// Widget showing live CPU/memory/uptime for a server.
pub struct ResourceMonitorWidget {
    container: gtk::Box,
    cpu_bar: gtk::LevelBar,
    cpu_label: gtk::Label,
    mem_label: gtk::Label,
    uptime_label: gtk::Label,
    pid_label: gtk::Label,
}

impl ResourceMonitorWidget {
    pub fn new() -> Self {
        let container = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(16)
            .margin_start(24)
            .margin_end(24)
            .margin_top(24)
            .build();

        // CPU section
        let cpu_header = gtk::Label::builder()
            .label("CPU Usage")
            .css_classes(["heading"])
            .xalign(0.0)
            .build();

        let cpu_bar = gtk::LevelBar::builder()
            .min_value(0.0)
            .max_value(100.0)
            .width_request(300)
            .build();

        let cpu_label = gtk::Label::builder()
            .label("0%")
            .css_classes(["caption"])
            .xalign(0.0)
            .build();

        let cpu_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(4)
            .build();
        cpu_box.append(&cpu_header);
        cpu_box.append(&cpu_bar);
        cpu_box.append(&cpu_label);
        container.append(&cpu_box);

        // Memory section
        let mem_header = gtk::Label::builder()
            .label("Memory")
            .css_classes(["heading"])
            .xalign(0.0)
            .build();
        let mem_label = gtk::Label::builder().label("—").xalign(0.0).build();
        let mem_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(4)
            .build();
        mem_box.append(&mem_header);
        mem_box.append(&mem_label);
        container.append(&mem_box);

        // Uptime section
        let uptime_header = gtk::Label::builder()
            .label("Uptime")
            .css_classes(["heading"])
            .xalign(0.0)
            .build();
        let uptime_label = gtk::Label::builder().label("—").xalign(0.0).build();
        let uptime_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(4)
            .build();
        uptime_box.append(&uptime_header);
        uptime_box.append(&uptime_label);
        container.append(&uptime_box);

        // PID section
        let pid_header = gtk::Label::builder()
            .label("Process ID")
            .css_classes(["heading"])
            .xalign(0.0)
            .build();
        let pid_label = gtk::Label::builder().label("—").xalign(0.0).build();
        let pid_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(4)
            .build();
        pid_box.append(&pid_header);
        pid_box.append(&pid_label);
        container.append(&pid_box);

        Self {
            container,
            cpu_bar,
            cpu_label,
            mem_label,
            uptime_label,
            pid_label,
        }
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.container
    }

    /// Update display with a new resource snapshot.
    pub fn update(&self, snapshot: &ResourceSnapshot) {
        self.cpu_bar.set_value(f64::from(snapshot.cpu_percent));
        self.cpu_label
            .set_label(&format!("{:.1}%", snapshot.cpu_percent));
        self.mem_label
            .set_label(&format!("{} MB", snapshot.memory_mb));

        let secs = snapshot.uptime_secs;
        let hours = secs / 3600;
        let minutes = (secs % 3600) / 60;
        let seconds = secs % 60;
        self.uptime_label
            .set_label(&format!("{hours:02}:{minutes:02}:{seconds:02}"));

        self.pid_label.set_label(&snapshot.pid.to_string());
    }
}

impl Default for ResourceMonitorWidget {
    fn default() -> Self {
        Self::new()
    }
}
