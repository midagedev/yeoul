//! A shell in a window. What matters is in `pty.rs`: how its output gets to the page.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod pty;

fn main() {
    tauri::Builder::default()
        .manage(pty::Sessions::default())
        .invoke_handler(tauri::generate_handler![pty::open, pty::write, pty::resize, pty::acknowledge])
        .run(tauri::generate_context!())
        .expect("the window");
}
