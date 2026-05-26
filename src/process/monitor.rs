use std::sync::Arc;

use sysinfo::{Pid, System};

/// Snapshot of resource usage for a single server process.
#[derive(Debug, Clone)]
pub struct ResourceSnapshot {
    pub server_id: String,
    pub pid: u32,
    pub cpu_percent: f32,
    pub memory_mb: u64,
    pub uptime_secs: u64,
}

/// Polls process resource usage and emits snapshots to a callback.
pub struct ResourceMonitor {
    /// Timer source ID for cancelling.
    source_id: Option<glib::SourceId>,
}

impl ResourceMonitor {
    /// Start monitoring all system processes. Every `interval` seconds,
    /// `on_snapshot` is called on the GTK main thread with current usage.
    ///
    /// # Panics
    ///
    /// Panics if `interval_secs` exceeds `u32::MAX`.
    pub fn start<F>(interval_secs: u64, on_snapshot: F) -> Self
    where
        F: Fn(ResourceSnapshot) + 'static,
    {
        let on_snapshot = Arc::new(on_snapshot);
        let mut sys = System::new_all();

        let interval_u32 = u32::try_from(interval_secs).expect("interval too large");

        let source_id = glib::timeout_add_seconds_local(interval_u32, move || {
            sys.refresh_all();

            let pids: Vec<(u32, Pid)> = sys
                .processes()
                .keys()
                .map(|pid| (pid.as_u32(), *pid))
                .collect();

            for (pid_u32, pid) in pids {
                if let Some(proc) = sys.process(pid) {
                    let cpu = proc.cpu_usage();
                    let mem = proc.memory() / 1024 / 1024;
                    let uptime = proc.run_time();

                    on_snapshot(ResourceSnapshot {
                        server_id: String::new(),
                        pid: pid_u32,
                        cpu_percent: cpu,
                        memory_mb: mem,
                        uptime_secs: uptime,
                    });
                }
            }

            glib::ControlFlow::Continue
        });

        Self {
            source_id: Some(source_id),
        }
    }

    /// Start monitoring specific server PIDs. Every `interval` seconds,
    /// `on_snapshot` is called on the GTK main thread with current usage.
    ///
    /// # Panics
    ///
    /// Panics if `interval_secs` exceeds `u32::MAX`.
    pub fn start_for_servers<F>(
        pids: Vec<(String, u32)>,
        interval_secs: u64,
        on_snapshot: F,
    ) -> Self
    where
        F: Fn(ResourceSnapshot) + 'static,
    {
        let on_snapshot = Arc::new(on_snapshot);
        let pids = Arc::new(pids);

        let interval_u32 = u32::try_from(interval_secs).expect("interval too large");

        let source_id = glib::timeout_add_seconds_local(interval_u32, move || {
            let mut sys = System::new_all();
            sys.refresh_all();

            for (server_id, pid_u32) in pids.iter() {
                let pid = Pid::from_u32(*pid_u32);
                if let Some(proc) = sys.process(pid) {
                    let cpu = proc.cpu_usage();
                    let mem = proc.memory() / 1024 / 1024;
                    let uptime = proc.run_time();

                    on_snapshot(ResourceSnapshot {
                        server_id: server_id.clone(),
                        pid: *pid_u32,
                        cpu_percent: cpu,
                        memory_mb: mem,
                        uptime_secs: uptime,
                    });
                }
            }

            glib::ControlFlow::Continue
        });

        Self {
            source_id: Some(source_id),
        }
    }
}
