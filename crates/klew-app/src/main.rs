//! `klew-desktop` — the welcome screen, and the run behind it.
//!
//! Plain Win32 controls, one static binary, no runtime and no admin rights
//! (`CONSTRAINTS.md` C2). No embedded browser: WebView2 is not on every
//! locked-down image and installing it needs admin, so the report opens in
//! whatever browser the machine already has. No GPU either — these are the
//! controls Notepad uses, drawn by the OS.
//!
//! The screen exists because folder structure cannot be guessed. Detection
//! fills the table in as a starting point and the user corrects it; what they
//! confirm is written to `klew.toml`, so the second audit of a study opens
//! with the real layout rather than another guess.

// The console window is for `klew.exe`. A double-clicked desktop app that
// flashes a black rectangle looks broken before it has drawn anything.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    // The welcome screen is Win32. Everything it drives is portable and lives
    // in klew-cli, which is the binary to use elsewhere.
    eprintln!("klew-desktop is a Windows application. Use `klew audit <folder>` instead.");
    std::process::exit(1);
}

#[cfg(windows)]
mod review;
#[cfg(windows)]
mod rows;
#[cfg(windows)]
mod ui;

#[cfg(windows)]
fn main() {
    if let Err(error) = ui::run() {
        // Before the window exists there is nowhere to show this but a message
        // box, and after it exists this cannot be reached.
        ui::fatal(&error);
    }
}
