//! One window: the welcome screen, then the report, in the same place.
//!
//! The window is a WebView2 because the report is HTML and the reader should
//! not be handed to another application to see it — and because a page in a
//! browser can only *download* a file, never write over the one it was opened
//! from, so "Save" there produced `audit (1).html` in Downloads. Here the page
//! hands the bytes to this process and this process writes them where the
//! report already lives.
//!
//! WebView2 ships with Edge on current Windows. Where it is genuinely missing
//! the app says so and points at the command line, rather than opening a blank
//! window — a blank window is the worst thing it could do on the one machine
//! that matters.
//!
//! The welcome screen is HTML for the same reason the report is: they are one
//! product met ten seconds apart, and native controls could not be made to
//! look like it.

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};

use klew_model::Area;
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use wry::WebViewBuilder;

const WELCOME: &str = include_str!("../../../viewer/welcome.html");

/// What the screen is deciding, between messages.
#[derive(Default)]
struct Study {
    root: Option<PathBuf>,
    folders: Vec<(String, Area)>,
    running: bool,
    /// Where the report goes. The study folder unless the user says otherwise.
    output: Option<PathBuf>,
    /// Where the report was written, so Save knows what it is overwriting.
    report: Option<PathBuf>,
}

enum Message {
    Finished(Box<Result<Done, String>>),
}

struct Done {
    html_path: PathBuf,
    summary: String,
}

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
        .with_inner_size(tao::dpi::LogicalSize::new(1120.0, 860.0))
        .with_min_inner_size(tao::dpi::LogicalSize::new(860.0, 600.0))
        .build(&event_loop)
        .map_err(|e| format!("cannot open a window: {e}"))?;

    let study = Rc::new(RefCell::new(Study::default()));
    let ipc_study = study.clone();
    let ipc_proxy = proxy.clone();
    // The webview cannot be borrowed from inside its own IPC handler, so a
    // reply is left here and run on the next turn of the loop.
    let pending: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let ipc_pending = pending.clone();

    let webview = WebViewBuilder::new()
        .with_html(WELCOME)
        .with_ipc_handler(move |request| {
            if let Some(script) = handle(request.body(), &ipc_study, &ipc_proxy) {
                ipc_pending.borrow_mut().push(script);
            }
        })
        .build(&window)
        .map_err(|e| webview_error(&e.to_string()))?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        for script in pending.borrow_mut().drain(..) {
            let _ = webview.evaluate_script(&script);
        }

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control_flow = ControlFlow::Exit,

            Event::UserEvent(Message::Finished(result)) => {
                study.borrow_mut().running = false;
                match *result {
                    Ok(done) => {
                        study.borrow_mut().report = Some(done.html_path.clone());
                        // Same window. This is the whole point of the webview.
                        let _ = webview.load_url(&as_file_url(&done.html_path));
                        let _ = webview.evaluate_script(&banner(&done.summary));
                    }
                    Err(error) => {
                        let _ = webview.evaluate_script(&format!(
                            "window.klew && window.klew.failed({});",
                            json_string(&error)
                        ));
                    }
                }
            }
            _ => {}
        }
    });
}

/// A message from the page, and the script to run in reply.
fn handle(
    body: &str,
    study: &Rc<RefCell<Study>>,
    proxy: &tao::event_loop::EventLoopProxy<Message>,
) -> Option<String> {
    match field(body, "cmd")?.as_str() {
        "choose-root" => {
            let chosen = rfd::FileDialog::new()
                .set_title("Choose the study folder")
                .pick_folder()?;
            let (folders, note) = detect(&chosen);
            {
                let mut study = study.borrow_mut();
                study.root = Some(chosen.clone());
                study.folders = folders.clone();
            }
            Some(format!(
                "window.klew.chose({}, {}, {});",
                json_string(&chosen.to_string_lossy()),
                folders_json(&folders),
                json_string(&note)
            ))
        }

        "add-folder" => {
            let root = study.borrow().root.clone()?;
            let chosen = rfd::FileDialog::new()
                .set_directory(&root)
                .set_title("Add a folder from this study")
                .pick_folder()?;

            // Relative to the study, or it means nothing to the run.
            let note = match chosen.strip_prefix(&root) {
                Err(_) => {
                    "That folder is outside the study, so nothing in it belongs to this audit."
                        .to_string()
                }
                Ok(relative) => {
                    let relative = relative.to_string_lossy().replace('\\', "/");
                    if relative.is_empty() {
                        "That is the study folder itself. Add one of the folders inside it."
                            .to_string()
                    } else {
                        let mut study = study.borrow_mut();
                        if study.folders.iter().any(|(path, _)| *path == relative) {
                            format!("{relative} is already listed.")
                        } else {
                            study.folders.push((relative.clone(), Area::Programs));
                            format!("Added {relative}. Set what it holds.")
                        }
                    }
                }
            };

            let folders = study.borrow().folders.clone();
            Some(format!(
                "window.klew.added({}, {});",
                folders_json(&folders),
                json_string(&note)
            ))
        }

        "choose-out" => {
            let start = study.borrow().root.clone();
            let mut dialog = rfd::FileDialog::new().set_title("Where the report should go");
            if let Some(start) = &start {
                dialog = dialog.set_directory(start);
            }
            let chosen = dialog.pick_folder()?;
            study.borrow_mut().output = Some(chosen.clone());
            Some(format!(
                "window.klew.output({});",
                json_string(&chosen.to_string_lossy())
            ))
        }

        "audit" => {
            if study.borrow().running {
                return None;
            }
            let root = study.borrow().root.clone()?;
            let declared = body.contains("\"declared\":true");
            let folders = folders_from(body);

            if declared && folders.is_empty() {
                return Some(format!(
                    "window.klew.failed({});",
                    json_string(
                        "Nothing would be read: the table is empty and only the folders listed \
                         are set to be read."
                    )
                ));
            }

            if let Err(error) = write_config(&root, &folders, declared) {
                return Some(format!("window.klew.failed({});", json_string(&error)));
            }

            {
                let mut study = study.borrow_mut();
                study.folders = folders;
                study.running = true;
            }

            let output = study
                .borrow()
                .output
                .clone()
                .unwrap_or_else(|| root.clone());
            let proxy = proxy.clone();
            std::thread::spawn(move || {
                let outcome = klew_cli::pipeline::run(
                    &root,
                    &klew_cli::pipeline::Options {
                        output_dir: output,
                        logs: logs_folder(&root),
                        review_from: None,
                        now: unix_now(),
                        include_snippets: true,
                        say: &|_line: &str| {},
                    },
                );
                let done = outcome.map(|outcome| Done {
                    summary: summarise(&outcome),
                    html_path: outcome.html_path,
                });
                let _ = proxy.send_event(Message::Finished(Box::new(done)));
            });
            None
        }

        // The report handing back its own bytes, with the review inside them.
        // Written where the report already is: no download, no second copy in
        // the user's Downloads folder for the next run to miss.
        "save-report" => {
            let html = field(body, "html")?;
            let path = study.borrow().report.clone()?;
            let said = match std::fs::write(&path, html.as_bytes()) {
                Ok(()) => format!("Saved to {}", path.display()),
                Err(error) => format!("Could not save: {error}"),
            };
            Some(format!(
                "window.klewSaved && window.klewSaved({});",
                json_string(&said)
            ))
        }

        // A copy somewhere else: a validation folder, a shared drive, an
        // attachment. The original stays where it is and keeps being what the
        // next run reads.
        "export-report" => {
            let html = field(body, "html")?;
            let from = study.borrow().report.clone();
            let suggested = from
                .as_ref()
                .and_then(|path| path.file_name())
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| "audit.html".to_string());

            let chosen = rfd::FileDialog::new()
                .set_title("Export a copy of this report")
                .set_file_name(&suggested)
                .add_filter("Report", &["html"])
                .save_file()?;

            let said = match std::fs::write(&chosen, html.as_bytes()) {
                Ok(()) => format!("Exported to {}", chosen.display()),
                Err(error) => format!("Could not save: {error}"),
            };
            Some(format!(
                "window.klewExported && window.klewExported({});",
                json_string(&said)
            ))
        }

        _ => None,
    }
}

/// The folder structure, as a starting point that says it is one.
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
    let folders: Vec<(String, Area)> = layout
        .entries()
        .iter()
        .map(|(area, prefix)| (prefix.clone(), *area))
        .collect();

    let note = format!(
        "{} SAS file(s) found. Folders {}.",
        files.len(),
        if had_config {
            "read from klew.toml"
        } else {
            "guessed from their names — check them"
        }
    );
    (folders, note)
}

fn summarise(outcome: &klew_cli::pipeline::Outcome) -> String {
    let mut said = format!("{} to fix", outcome.to_fix);
    if outcome.in_review > 0 {
        said.push_str(&format!("  ·  {} in review", outcome.in_review));
    }
    if outcome.closed > 0 {
        said.push_str(&format!("  ·  {} closed", outcome.closed));
    }
    if outcome.limitations > 0 {
        said.push_str(&format!(
            "  ·  {} Klew could not follow",
            outcome.limitations
        ));
    }
    said
}

/// A strip across the top of the report, to get back without restarting.
///
/// Injected rather than written into the report, because the report is also a
/// file people send to each other, and a "new audit" button means nothing in
/// somebody else's inbox.
fn banner(summary: &str) -> String {
    format!(
        r#"(function () {{
  if (document.getElementById('klew-app-bar')) return;
  var bar = document.createElement('div');
  bar.id = 'klew-app-bar';
  bar.setAttribute('style', 'position:fixed;top:0;left:0;right:0;z-index:60;display:flex;'
    + 'align-items:center;gap:16px;padding:9px 20px;font:13px/1.4 "Segoe UI",system-ui,sans-serif;'
    + 'background:Canvas;color:GrayText;border-bottom:1px solid rgba(128,128,128,0.28)');
  var back = document.createElement('button');
  back.textContent = '\u2190 Audit another study';
  back.setAttribute('style', 'font:inherit;border:1px solid rgba(128,128,128,0.35);'
    + 'border-radius:8px;background:transparent;color:inherit;padding:5px 12px;cursor:pointer');
  back.addEventListener('click', function () {{
    window.ipc && window.ipc.postMessage(JSON.stringify({{ cmd: 'welcome' }}));
  }});
  var said = document.createElement('span');
  said.textContent = {summary};
  bar.appendChild(back);
  bar.appendChild(said);
  document.body.appendChild(bar);
  document.body.style.paddingTop = '48px';
}})();"#,
        summary = json_string(summary)
    )
}

/// Saves the confirmed structure so the next audit does not have to guess.
///
/// An existing `klew.toml` is left alone: it holds thresholds and suppressions
/// this screen knows nothing about, and rewriting it from a folder table would
/// throw them away.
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
    for name in ["logs", "log", "saslogs"] {
        let candidate = root.join(name);
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    None
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs() as i64)
        .unwrap_or(0)
}

fn as_file_url(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    format!("file:///{}", text.trim_start_matches('/'))
}

fn webview_error(detail: &str) -> String {
    format!(
        "The window could not start ({detail}).\n\nThis usually means the WebView2 runtime is \
         missing. Klew still audits from the command line:\n\n    klew audit <study folder>"
    )
}

/// One string field out of the page's JSON.
///
/// Hand-read rather than deserialized: the messages are four shapes this file
/// defines. Anything unrecognised returns `None` and is ignored, which is the
/// right answer for a message this app did not send itself.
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

/// The folder table, as the page sent it back.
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
    match name {
        "Setup" => Area::Setup,
        "Macros" => Area::Macros,
        "Qc" => Area::Qc,
        "Logs" => Area::Logs,
        "Output" => Area::Output,
        _ => Area::Programs,
    }
}

fn area_name(area: Area) -> &'static str {
    match area {
        Area::Setup => "Setup",
        Area::Macros => "Macros",
        Area::Qc => "Qc",
        Area::Logs => "Logs",
        Area::Output => "Output",
        _ => "Programs",
    }
}

fn folders_json(folders: &[(String, Area)]) -> String {
    let items: Vec<String> = folders
        .iter()
        .map(|(path, area)| {
            format!(
                "{{\"path\":{},\"role\":\"{}\"}}",
                json_string(path),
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
fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            // A closing script tag inside a literal would end a script block,
            // and U+2028/9 are line terminators in JavaScript but not in JSON.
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
            ("saslogs".to_string(), Area::Logs),
        ];
        write_config(&root, &folders, true).expect("written");

        let text = std::fs::read_to_string(root.join("klew.toml")).expect("read back");
        assert!(text.contains("mode = \"declared\""));
        assert!(text.contains("programs = [\"pgm/sdtm\", \"pgm/adam\"]"));
        assert!(text.contains("qc = [\"pgm/qc\"]"));
        assert!(!text.contains("setup"));

        // And the file it writes is a file the run can read.
        let config = klew_cli::config::Config::load_from_project(&root).expect("valid klew.toml");
        assert_eq!(config.scan, klew_cli::config::ScanMode::Declared);
        assert!(config.layout.is_in("pgm/adam/50_adsl.sas", Area::Programs));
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
    fn the_logs_folder_is_found_by_any_of_its_usual_names() {
        let root = temp("logs");
        assert_eq!(logs_folder(&root), None);
        std::fs::create_dir_all(root.join("saslogs")).expect("mkdir");
        assert_eq!(logs_folder(&root), Some(root.join("saslogs")));
    }

    #[test]
    fn the_table_survives_the_trip_to_the_page_and_back() {
        // The page is handed the folders as JSON and hands them back the same
        // way. A role that changed in transit would silently audit a QC folder
        // as production code.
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
        // A folder is named by somebody else. Left unescaped it would end the
        // string literal and execute whatever came after it.
        let hostile = "C:/studies/\"; window.close(); //";
        let literal = json_string(hostile);

        // The requirement is that the literal ends where it is meant to end.
        // An escaped quote inside it is correct and expected; an unescaped one
        // is the whole problem, so that is what is asserted.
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
        assert!(literal.starts_with('"') && literal.ends_with('"'));
        assert!(!literal.contains('<'), "a script tag must not survive");
    }

    #[test]
    fn a_message_the_app_did_not_send_is_ignored() {
        assert_eq!(field("not json at all", "cmd"), None);
        assert_eq!(field("{\"cmd\":123}", "cmd"), None);
        assert_eq!(
            field("{\"cmd\":\"save-report\"}", "cmd").as_deref(),
            Some("save-report")
        );
    }

    #[test]
    fn a_windows_path_becomes_a_url_the_webview_will_load() {
        assert_eq!(
            as_file_url(Path::new("C:\\studies\\xyz001\\audit.html")),
            "file:///C:/studies/xyz001/audit.html"
        );
    }
}
