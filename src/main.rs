// TODO(#1): Remove when all modules are wired to the UI.
#![expect(dead_code)]
#![expect(unused_imports)]

mod app;
mod config;
mod error;
mod mcp;
mod process;
mod scanner;
mod tray;
mod ui;
mod window;

fn main() -> glib::ExitCode {
    let app = app::App::new();
    app.run()
}
