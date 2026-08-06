//! The window: set a study up, audit it, hand the report to the browser.
//!
//! The flow this exists to serve:
//!
//!   1. open the application
//!   2. choose the study folder, what each folder holds, and where the report
//!      goes
//!   3. audit, with progress, then "the report is ready"
//!   4. open it — in the browser, with its JSON written beside it
//!   5. work through the findings there and save, in place
//!   6. tomorrow, open the same report and carry on
//!
//! So this window is a *setup screen*, not a viewer. The report is HTML and
//! browsers are what read HTML; there is nothing this process can add by
//! drawing it a second time, and everything it would cost — an embedded
//! browser to keep working, a second place for the design to go wrong.
//!
//! Step 5 is why `server.rs` exists. A page a browser opened from `file://` is
//! an opaque origin, and opaque origins are forbidden from writing to disk —
//! the most such a page can do is *download* a copy, which is not the file
//! beside the study. Served from `127.0.0.1` instead, the same page is an
//! ordinary origin and can hand its decisions back over the wire, and this
//! process rewrites the report where it already lives. The server exists only
//! while this window does, binds the loopback address only, and every request
//! must carry a token generated at startup — see `server.rs` for what that
//! costs and why it is still the honest choice.
//!
//! The window itself is a WebView2 because the welcome screen is the same HTML
//! and CSS as the report, so the two look like one product.
//!
//! Files are stamped with the moment of the run — `audit_2026-08-06_1432.html`
//! — so today's audit never overwrites the report somebody reviewed yesterday,
//! and the next run carries yesterday's decisions forward by reading the newest
//! report in the folder.

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};

use klew_model::{Area, AuditResult};
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use wry::WebViewBuilder;

use crate::server::{self, Shared};

const WELCOME: &str = include_str!("../../../viewer/welcome.html");

#[derive(Default)]
struct Study {
    root: Option<PathBuf>,
    output: Option<PathBuf>,
    folders: Vec<(String, Area)>,
    running: bool,
    /// The report this run wrote, so "open it" knows what to open.
    report: Option<PathBuf>,
}

/// Work that must not happen inside the IPC handler.
///
/// A modal dialog opened from there runs a nested message loop inside the
/// webview's own callback and the process dies. These are queued and carried
/// out on the event loop instead — which only works because the handler wakes
/// the loop afterwards.
enum Deferred {
    ChooseRoot,
    ChooseOutput,
    AddFolder,
    OpenReport,
}

enum Message {
    Finished(Box<Result<(AuditResult, PathBuf), String>>),
    /// Wakes the event loop because work was queued for it.
    ///
    /// Without this the loop sleeps in `ControlFlow::Wait` until some unrelated
    /// event arrives, and a click on "Choose folder" waited seconds for a mouse
    /// move to wake the window. Pushing onto a queue is not an event, so the
    /// handler has to say so.
    Poll,
}

const ROLES: [(Area, &str); 6] = [
    (Area::Setup, "Setup"),
    (Area::Macros, "Macros"),
    (Area::Programs, "Programs"),
    (Area::Qc, "Qc"),
    (Area::Logs, "Logs"),
    (Area::Output, "Output"),
];

pub fn fatal(message: &str) {
    rfd::MessageDialog::new()
        .set_title("Klew")
        .set_description(message)
        .set_level(rfd::MessageLevel::Error)
        .show();
}

pub fn run() -> Result<(), String> {
    let event_loop = EventLoopBuilder::<Message>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("Klew")
        .with_inner_size(tao::dpi::LogicalSize::new(1100.0, 880.0))
        .with_min_inner_size(tao::dpi::LogicalSize::new(880.0, 600.0))
        .build(&event_loop)
        .map_err(|e| format!("cannot open a window: {e}"))?;

    let shared = Shared::new();
    // Not fatal if this fails — the report still works, read-only, opened
    // straight from disk. Only "save in place" is lost, and the reader is told
    // so rather than left guessing why Save downloaded instead.
    let serving = server::start(shared.clone())
        .map_err(|error| eprintln!("Klew: local server did not start: {error}"))
        .ok();

    let study = Rc::new(RefCell::new(Study::default()));
    let scripts: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let deferred: Rc<RefCell<Vec<Deferred>>> = Rc::new(RefCell::new(Vec::new()));

    let ipc_study = study.clone();
    let ipc_scripts = scripts.clone();
    let ipc_deferred = deferred.clone();
    let ipc_proxy = proxy.clone();

    let webview = WebViewBuilder::new()
        .with_html(WELCOME)
        .with_ipc_handler(move |request| {
            handle(
                request.body(),
                &ipc_study,
                &ipc_scripts,
                &ipc_deferred,
                &ipc_proxy,
            );
            // Whatever that queued, the loop is asleep until it is told.
            let _ = ipc_proxy.send_event(Message::Poll);
        })
        .build(&window)
        .map_err(|e| webview_error(&e.to_string()))?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        for action in deferred.borrow_mut().drain(..) {
            if let Some(reply) = carry_out(action, &study, serving.as_ref()) {
                scripts.borrow_mut().push(reply);
            }
        }
        for script in scripts.borrow_mut().drain(..) {
            let _ = webview.evaluate_script(&script);
        }

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control_flow = ControlFlow::Exit,

            // Queued work is drained above; waking us was the whole job.
            Event::UserEvent(Message::Poll) => {}

            Event::UserEvent(Message::Finished(result)) => {
                study.borrow_mut().running = false;
                match *result {
                    Ok((audit, report)) => {
                        let summary = summarise(&audit);
                        study.borrow_mut().report = Some(report.clone());
                        // Held here, not just in Study: the server thread reads
                        // and rewrites through this on every save request.
                        if let Ok(mut held) = shared.report.lock() {
                            *held = Some(report.clone());
                        }
                        if let Ok(mut held) = shared.audit.lock() {
                            *held = Some(audit);
                        }
                        let _ = webview.evaluate_script(&format!(
                            "window.klew.ready({}, {}, {});",
                            js_string(&report.to_string_lossy()),
                            js_string(&report.with_extension("json").to_string_lossy()),
                            js_string(&summary)
                        ));
                    }
                    Err(error) => {
                        let _ = webview.evaluate_script(&format!(
                            "window.klew.failed({});",
                            js_string(&error)
                        ));
                    }
                }
            }
            _ => {}
        }
    });
}

fn handle(
    body: &str,
    study: &Rc<RefCell<Study>>,
    scripts: &Rc<RefCell<Vec<String>>>,
    deferred: &Rc<RefCell<Vec<Deferred>>>,
    proxy: &tao::event_loop::EventLoopProxy<Message>,
) {
    let Some(command) = field(body, "cmd") else {
        return;
    };

    match command.as_str() {
        "choose-root" => deferred.borrow_mut().push(Deferred::ChooseRoot),
        "choose-out" => deferred.borrow_mut().push(Deferred::ChooseOutput),
        "add-folder" => deferred.borrow_mut().push(Deferred::AddFolder),
        "open-report" => deferred.borrow_mut().push(Deferred::OpenReport),

        "audit" => {
            if study.borrow().running {
                return;
            }
            let Some(root) = study.borrow().root.clone() else {
                return;
            };
            let declared = body.contains("\"declared\":true");
            let folders = folders_from(body);

            if declared && folders.is_empty() {
                scripts.borrow_mut().push(format!(
                    "window.klew.failed({});",
                    js_string(
                        "Nothing would be read: the table is empty and only the folders listed \
                         are set to be read."
                    )
                ));
                return;
            }
            if let Err(error) = write_config(&root, &folders, declared) {
                scripts
                    .borrow_mut()
                    .push(format!("window.klew.failed({});", js_string(&error)));
                return;
            }

            let output = study
                .borrow()
                .output
                .clone()
                .unwrap_or_else(|| root.clone());
            {
                let mut held = study.borrow_mut();
                held.folders = folders;
                held.running = true;
            }

            let now = crate::stamp::unix_now();
            let proxy = proxy.clone();
            std::thread::spawn(move || {
                let outcome = klew_cli::pipeline::run(
                    &root,
                    &klew_cli::pipeline::Options {
                        output_dir: output,
                        // Stamped, so today's run leaves yesterday's report —
                        // and the review written into it — where it was.
                        name: format!("audit_{}", crate::stamp::stamp(now)),
                        logs: logs_folder(&root),
                        review_from: None,
                        now,
                        include_snippets: true,
                        say: &|_line: &str| {},
                    },
                );
                let done = outcome.map(|outcome| (outcome.audit, outcome.html_path));
                let _ = proxy.send_event(Message::Finished(Box::new(done)));
            });
        }

        _ => {}
    }
}

fn carry_out(
    action: Deferred,
    study: &Rc<RefCell<Study>>,
    serving: Option<&server::Serving>,
) -> Option<String> {
    match action {
        Deferred::ChooseRoot => {
            let chosen = rfd::FileDialog::new()
                .set_title("Choose the study folder")
                .pick_folder()?;
            let (folders, note) = detect(&chosen);
            {
                let mut held = study.borrow_mut();
                held.root = Some(chosen.clone());
                held.folders = folders.clone();
            }
            Some(format!(
                "window.klew.chose({}, {}, {});",
                js_string(&chosen.to_string_lossy()),
                folders_json(&folders),
                js_string(&note)
            ))
        }

        Deferred::ChooseOutput => {
            let start = study.borrow().root.clone();
            let mut dialog = rfd::FileDialog::new().set_title("Where the report should go");
            if let Some(start) = &start {
                dialog = dialog.set_directory(start);
            }
            let chosen = dialog.pick_folder()?;
            study.borrow_mut().output = Some(chosen.clone());
            Some(format!(
                "window.klew.output({});",
                js_string(&chosen.to_string_lossy())
            ))
        }

        Deferred::AddFolder => {
            let root = study.borrow().root.clone()?;
            let chosen = rfd::FileDialog::new()
                .set_directory(&root)
                .set_title("Add a folder from this study")
                .pick_folder()?;

            let note = match chosen.strip_prefix(&root) {
                Err(_) => "That folder is outside the study, so nothing in it belongs to this \
                           audit."
                    .to_string(),
                Ok(relative) => {
                    let relative = relative.to_string_lossy().replace('\\', "/");
                    if relative.is_empty() {
                        "That is the study folder itself. Add one of the folders inside it."
                            .to_string()
                    } else {
                        let mut held = study.borrow_mut();
                        if held.folders.iter().any(|(path, _)| *path == relative) {
                            format!("{relative} is already listed.")
                        } else {
                            held.folders.push((relative.clone(), Area::Programs));
                            format!("Added {relative}. Set what it holds.")
                        }
                    }
                }
            };
            let folders = study.borrow().folders.clone();
            Some(format!(
                "window.klew.added({}, {});",
                folders_json(&folders),
                js_string(&note)
            ))
        }

        Deferred::OpenReport => {
            let report = study.borrow().report.clone()?;

            // Served, so the page can save back into the same folder — the
            // whole reason server.rs exists. A file:// fallback if the server
            // never started: the report still reads, only saving in place is
            // lost, and the page notices the missing token and downloads
            // instead rather than failing silently.
            let url = match serving {
                Some(serving) => {
                    let name = report
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    format!(
                        "http://127.0.0.1:{}/{name}?t={}",
                        serving.port, serving.token
                    )
                }
                None => as_file_url(&report),
            };

            match open_in_browser(&url) {
                Ok(()) => None,
                Err(error) => Some(format!(
                    "window.klew.failed({});",
                    js_string(&format!(
                        "The report is written:\n\n{}\n\nIt could not be opened ({error}). Open \
                         it from the folder.",
                        report.display()
                    ))
                )),
            }
        }
    }
}

fn as_file_url(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    format!("file:///{}", text.trim_start_matches('/'))
}

/// Hands a URL to whatever browser the machine already has.
///
/// `ShellExecuteW` rather than spawning a shell: `cmd /c start` flashes a
/// console window, and a URL containing a space or an ampersand is one
/// quoting mistake away from opening nothing.
fn open_in_browser(url: &str) -> Result<(), String> {
    let wide: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    let verb: Vec<u16> = "open\0".encode_utf16().collect();

    // SAFETY: both strings are null-terminated and outlive the call, and the
    // rest are the documented "no parameters, no directory" values.
    let result = unsafe {
        winapi::um::shellapi::ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            wide.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            winapi::um::winuser::SW_SHOWNORMAL,
        )
    };

    // Documented: anything above 32 is success, and it is not a handle.
    if result as usize > 32 {
        Ok(())
    } else {
        Err(format!("Windows returned {}", result as usize))
    }
}

fn summarise(audit: &AuditResult) -> String {
    let to_fix = audit
        .findings
        .iter()
        .filter(|f| f.kind == klew_model::FindingKind::Problem && !f.is_closed())
        .count();
    let limits = audit
        .findings
        .iter()
        .filter(|f| f.kind == klew_model::FindingKind::Limitation)
        .count();

    let mut said = format!("{to_fix} to fix");
    if limits > 0 {
        said.push_str(&format!("  ·  {limits} Klew could not follow"));
    }
    said
}

fn detect(root: &Path) -> (Vec<(String, Area)>, String) {
    let (files, other, _) = klew_cli::discover::discover_all(root);
    if files.is_empty() {
        return (Vec::new(), "No .sas files under that folder.".to_string());
    }

    let configured = klew_cli::config::Config::load_from_project(root)
        .map(|config| config.layout)
        .unwrap_or_default();
    let had_config = !configured.is_empty();

    let paths: Vec<String> = files.iter().map(|f| f.path.clone()).collect();
    let layout = klew_cli::layout::resolve(&configured, &paths, &other);
    let folders = layout
        .entries()
        .iter()
        .map(|(area, prefix)| (prefix.clone(), *area))
        .collect();

    (
        folders,
        format!(
            "{} SAS file(s) found. Folders {}.",
            files.len(),
            if had_config {
                "read from klew.toml"
            } else {
                "guessed from their names — check them"
            }
        ),
    )
}

/// Saves the confirmed structure so the next audit does not have to guess.
/// An existing `klew.toml` is left alone: it holds thresholds and suppressions
/// this screen knows nothing about.
fn write_config(root: &Path, folders: &[(String, Area)], declared: bool) -> Result<(), String> {
    let path = root.join("klew.toml");
    if path.exists() {
        return Ok(());
    }

    let mut lines = vec![
        "# Written by Klew from the folders confirmed on the welcome screen.".to_string(),
        "# Edit freely — this file is read on every run and never overwritten.".to_string(),
        String::new(),
        "[layout]".to_string(),
        format!(
            "mode = \"{}\"",
            if declared { "declared" } else { "everything" }
        ),
    ];
    for (area, key) in [
        (Area::Setup, "setup"),
        (Area::Macros, "macros"),
        (Area::Programs, "programs"),
        (Area::Qc, "qc"),
        (Area::Logs, "logs"),
        (Area::Output, "output"),
    ] {
        let mine: Vec<String> = folders
            .iter()
            .filter(|(_, role)| *role == area)
            .map(|(path, _)| format!("\"{path}\""))
            .collect();
        if !mine.is_empty() {
            lines.push(format!("{key} = [{}]", mine.join(", ")));
        }
    }

    std::fs::write(&path, lines.join("\n") + "\n")
        .map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn logs_folder(root: &Path) -> Option<PathBuf> {
    ["logs", "log", "saslogs"]
        .iter()
        .map(|name| root.join(name))
        .find(|candidate| candidate.is_dir())
}

fn webview_error(detail: &str) -> String {
    format!(
        "The window could not start ({detail}).\n\nThis usually means the WebView2 runtime is \
         missing. Klew still audits from the command line:\n\n    klew audit <study folder>"
    )
}

/// One string field out of the page's JSON.
fn field(body: &str, name: &str) -> Option<String> {
    let key = format!("\"{name}\":");
    let start = body.find(&key)? + key.len();
    let rest = body.get(start..)?.trim_start();
    let mut chars = rest.char_indices();
    if chars.next()?.1 != '"' {
        return None;
    }

    let mut out = String::new();
    let mut escaped = false;
    for (_, ch) in chars {
        if escaped {
            out.push(match ch {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                other => other,
            });
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(out);
        } else {
            out.push(ch);
        }
    }
    None
}

fn folders_from(body: &str) -> Vec<(String, Area)> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(at) = rest.find("\"path\":") {
        rest = &rest[at..];
        let Some(path) = field(rest, "path") else {
            break;
        };
        let role = field(rest, "role").unwrap_or_default();
        out.push((path, area_from(&role)));
        rest = &rest["\"path\":".len()..];
    }
    out
}

fn area_from(name: &str) -> Area {
    ROLES
        .iter()
        .find(|(_, label)| *label == name)
        .map(|(area, _)| *area)
        .unwrap_or(Area::Programs)
}

fn area_name(area: Area) -> &'static str {
    ROLES
        .iter()
        .find(|(role, _)| *role == area)
        .map(|(_, label)| *label)
        .unwrap_or("Programs")
}

fn folders_json(folders: &[(String, Area)]) -> String {
    let items: Vec<String> = folders
        .iter()
        .map(|(path, area)| {
            format!(
                "{{\"path\":{},\"role\":\"{}\"}}",
                js_string(path),
                area_name(*area)
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// A Rust string as a JavaScript string literal.
///
/// Every value crossing into `evaluate_script` goes through this. A study
/// folder is named by somebody else, and a path containing a quote would
/// otherwise end the literal and run whatever followed it.
fn js_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003c"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            other if (other as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", other as u32)),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join("klew_app_test").join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn the_confirmed_folders_are_written_so_the_next_run_does_not_guess() {
        let root = temp("writes");
        let folders = vec![
            ("pgm/sdtm".to_string(), Area::Programs),
            ("pgm/adam".to_string(), Area::Programs),
            ("pgm/qc".to_string(), Area::Qc),
        ];
        write_config(&root, &folders, true).expect("written");

        let text = std::fs::read_to_string(root.join("klew.toml")).expect("read back");
        assert!(text.contains("mode = \"declared\""));
        assert!(text.contains("programs = [\"pgm/sdtm\", \"pgm/adam\"]"));

        let config = klew_cli::config::Config::load_from_project(&root).expect("valid klew.toml");
        assert_eq!(config.scan, klew_cli::config::ScanMode::Declared);
        assert!(config.layout.is_in("pgm/qc/qc_adsl.sas", Area::Qc));
    }

    #[test]
    fn a_klew_toml_the_team_wrote_is_never_overwritten() {
        let root = temp("keeps");
        let theirs = "[rules]\ndisabled = [\"DOC003\"]\n";
        std::fs::write(root.join("klew.toml"), theirs).expect("write theirs");
        write_config(&root, &[("pgm".to_string(), Area::Programs)], false).expect("no error");
        assert_eq!(
            std::fs::read_to_string(root.join("klew.toml")).expect("read back"),
            theirs
        );
    }

    #[test]
    fn the_table_survives_the_trip_to_the_page_and_back() {
        let folders = vec![
            ("pgm/adam".to_string(), Area::Programs),
            ("pgm/qc".to_string(), Area::Qc),
            ("logs".to_string(), Area::Logs),
        ];
        let sent = folders_json(&folders);
        let back = folders_from(&format!("{{\"cmd\":\"audit\",\"folders\":{sent}}}"));
        assert_eq!(back, folders);
    }

    #[test]
    fn a_quote_in_a_path_cannot_run_as_code() {
        let literal = js_string("C:/studies/\"; window.close(); //");
        let inside = &literal[1..literal.len() - 1];
        let mut escaped = false;
        for ch in inside.chars() {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else {
                assert_ne!(ch, '"', "an unescaped quote ends the literal early");
            }
        }
        assert!(!literal.contains('<'), "a script tag must not survive");
    }
}
