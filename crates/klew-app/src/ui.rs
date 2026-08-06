//! One window: the welcome screen, then the report, in the same place.
//!
//! The window is a WebView2. The report is HTML and the person reading it
//! should not be handed to another application to see it — and a page in a
//! browser can only *download* a file, never write over the one it was opened
//! from, so "Save" there produced `audit (1).html` in Downloads.
//!
//! Two rules here exist because breaking them crashed the application:
//!
//!   - **Nothing large crosses the IPC channel.** The first version handed the
//!     whole 1.26 MB report back as one string on every save. The page sends
//!     its decisions — a few KB — and this process, which already holds the
//!     `AuditResult`, renders and writes the report itself.
//!   - **No dialog opens inside the IPC handler.** A modal file dialog run
//!     from inside the webview's own callback re-enters its message pump.
//!     Requests are queued and carried out on the event loop instead.
//!
//! Where WebView2 is genuinely missing the app says so and points at the
//! command line, rather than opening a blank window.

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};

use klew_model::{Area, AuditResult, ReviewStatus};
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use wry::WebViewBuilder;

use crate::review::Decisions;

const WELCOME: &str = include_str!("../../../viewer/welcome.html");

/// What the screen is deciding, between messages.
#[derive(Default)]
struct Study {
    root: Option<PathBuf>,
    output: Option<PathBuf>,
    folders: Vec<(String, Area)>,
    running: bool,
    /// The audit itself, so the report can be rewritten without the page ever
    /// having to send it back.
    audit: Option<AuditResult>,
    /// Where the report was written, so a save knows what it is replacing.
    report: Option<PathBuf>,
}

/// Work that must not happen inside the IPC handler.
///
/// A file dialog opened from there runs a nested message loop inside the
/// webview's own callback, and the process dies. These are queued instead and
/// carried out on the next turn of the event loop.
enum Deferred {
    ChooseRoot,
    ChooseOutput,
    AddFolder,
    Export(String),
}

enum Message {
    Finished(Box<Result<(AuditResult, PathBuf), String>>),
    /// Wakes the event loop because there is queued work for it.
    ///
    /// Without this the loop sleeps in `ControlFlow::Wait` until some
    /// unrelated event arrives — a mouse move, a repaint — and a click on
    /// "Choose folder" sat in the queue for seconds before the dialog opened.
    /// The IPC handler runs on its own thread and pushing to a queue is not an
    /// event, so it has to say so.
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
        .with_inner_size(tao::dpi::LogicalSize::new(1180.0, 900.0))
        .with_min_inner_size(tao::dpi::LogicalSize::new(900.0, 620.0))
        .build(&event_loop)
        .map_err(|e| format!("cannot open a window: {e}"))?;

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
            // Whatever that queued — a dialog to open, a reply to run — the
            // loop is asleep and will not notice until it is woken.
            let _ = ipc_proxy.send_event(Message::Poll);
        })
        .build(&window)
        .map_err(|e| webview_error(&e.to_string()))?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        // Anything the IPC handler could not do itself. Dialogs live here.
        for action in deferred.borrow_mut().drain(..) {
            let reply = carry_out(action, &study);
            if let Some(reply) = reply {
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

            // Queued work is drained at the top of every turn, so this
            // variant needs no arm of its own beyond having woken us.
            Event::UserEvent(Message::Poll) => {}

            Event::UserEvent(Message::Finished(result)) => {
                study.borrow_mut().running = false;
                match *result {
                    Ok((audit, report)) => {
                        let summary = summarise(&audit);
                        {
                            let mut held = study.borrow_mut();
                            held.report = Some(report.clone());
                            held.audit = Some(audit);
                        }
                        // Same window. This is the point of the webview.
                        let _ = webview.load_url(&as_file_url(&report));
                        let _ = webview.evaluate_script(&banner(&summary));
                    }
                    Err(error) => {
                        let _ = webview.evaluate_script(&format!(
                            "window.klew && window.klew.failed({});",
                            js_string(&error)
                        ));
                    }
                }
            }
            _ => {}
        }
    });
}

/// A message from the page.
///
/// Anything needing a dialog is queued rather than done here; anything that is
/// pure computation replies straight away.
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

        // The page sends only what it decided. The report is rebuilt here from
        // the audit this process is already holding.
        "save-report" => {
            let decisions = section(body, "reviews").unwrap_or_else(|| "[]".to_string());
            let path = study.borrow().report.clone();
            let said = match path {
                Some(path) => write_report(study, &decisions, &path),
                None => "Run an audit first.".to_string(),
            };
            scripts.borrow_mut().push(format!(
                "window.klewSaved && window.klewSaved({});",
                js_string(&said)
            ));
        }

        "export-report" => {
            let decisions = section(body, "reviews").unwrap_or_else(|| "[]".to_string());
            deferred.borrow_mut().push(Deferred::Export(decisions));
        }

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
                let done = outcome.map(|outcome| (outcome.audit, outcome.html_path));
                let _ = proxy.send_event(Message::Finished(Box::new(done)));
            });
        }

        _ => {}
    }
}

/// The queued work, run on the event loop where a dialog is safe.
fn carry_out(action: Deferred, study: &Rc<RefCell<Study>>) -> Option<String> {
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

        Deferred::Export(decisions) => {
            let suggested = study
                .borrow()
                .report
                .as_ref()
                .and_then(|path| path.file_name())
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| "audit.html".to_string());
            let start = study.borrow().root.clone();

            let mut dialog = rfd::FileDialog::new()
                .set_title("Export a copy of this report")
                .set_file_name(&suggested);
            if let Some(start) = &start {
                dialog = dialog.set_directory(start);
            }
            let mut chosen = dialog.save_file()?;
            if chosen.extension().is_none() {
                chosen.set_extension("html");
            }

            let said = write_report(study, &decisions, &chosen);
            Some(format!(
                "window.klewExported && window.klewExported({});",
                js_string(&said)
            ))
        }
    }
}

/// Rewrites the report with the page's decisions in it.
///
/// The bytes never travel: the page sends what it decided, and the report is
/// rendered here from the audit this process has held since the run finished.
fn write_report(study: &Rc<RefCell<Study>>, decisions: &str, path: &Path) -> String {
    let Some(mut audit) = study.borrow().audit.clone() else {
        return "Run an audit first.".to_string();
    };

    let mut held = Decisions::from_audit(&audit);
    let recorded = apply(&mut held, decisions);
    held.apply(&mut audit);

    let html = match klew_report::render_html(&audit) {
        Ok(html) => html,
        Err(error) => return format!("Could not build the report: {error}"),
    };
    if let Err(error) = std::fs::write(path, html) {
        return format!("Could not save: {error}");
    }
    // The JSON beside it is what a machine reads, and it would otherwise hold
    // the decisions from before this session.
    if let Ok(json) = klew_report::render_json(&audit) {
        let _ = std::fs::write(path.with_extension("json"), json);
    }

    format!(
        "Saved to {} — {} decision(s) in it",
        path.display(),
        recorded
    )
}

/// Reads the page's decisions into the record.
///
/// Hand-read for the same reason the messages are: four fields this file
/// defines. A malformed entry is skipped rather than guessed at — one bad
/// decision must not cost the rest of them.
fn apply(into: &mut Decisions, decisions: &str) -> usize {
    let mut count = 0;
    let mut rest = decisions;
    while let Some(at) = rest.find("\"key\":") {
        rest = &rest[at..];
        let Some(key) = field(rest, "key") else { break };
        let status = match field(rest, "status").as_deref() {
            Some("in_review") => ReviewStatus::InReview,
            Some("closed") => ReviewStatus::Closed,
            _ => ReviewStatus::Open,
        };
        let who = field(rest, "who").unwrap_or_default();
        let reason = field(rest, "reason").unwrap_or_default();
        let date = field(rest, "date").unwrap_or_else(crate::review::today);

        if into.set(&key, status, &who, &reason, &date).is_ok() {
            count += 1;
        }
        rest = &rest["\"key\":".len()..];
    }
    count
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

/// A strip across the top of the report, to get back without restarting.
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
        summary = js_string(summary)
    )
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

/// The raw text of an array field, brackets included.
fn section(body: &str, name: &str) -> Option<String> {
    let key = format!("\"{name}\":");
    let start = body.find(&key)? + key.len();
    let rest = body.get(start..)?.trim_start();
    if !rest.starts_with('[') {
        return None;
    }

    // Counted rather than searched for the last bracket: a reason containing
    // one would otherwise cut the list short.
    let mut depth = 0i32;
    let mut inside = false;
    let mut escaped = false;
    for (index, ch) in rest.char_indices() {
        if inside {
            match ch {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => inside = false,
                _ => {}
            }
            continue;
        }
        match ch {
            '"' => inside = true,
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(rest[..=index].to_string());
                }
            }
            _ => {}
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
    fn the_decisions_list_is_read_whole() {
        // The list is taken by counting brackets, not by looking for the last
        // one: a reason mentioning "]" would otherwise cut it short and the
        // decisions after it would be silently lost.
        let body = r#"{"cmd":"save-report","reviews":[
            {"key":"A|a.sas|x","status":"closed","reason":"see appendix [2]","who":"L","date":"2026-08-06"},
            {"key":"B|b.sas|y","status":"in_review","reason":"","who":"L","date":"2026-08-06"}
        ]}"#;
        let list = section(body, "reviews").expect("the whole list");
        assert!(list.ends_with(']'));
        assert!(list.contains("B|b.sas|y"), "the second decision survived");

        let mut decisions = Decisions::default();
        assert_eq!(apply(&mut decisions, &list), 2);
        assert_eq!(decisions.status("A|a.sas|x"), ReviewStatus::Closed);
        assert_eq!(decisions.status("B|b.sas|y"), ReviewStatus::InReview);
    }

    #[test]
    fn a_close_with_no_reason_is_refused_rather_than_written() {
        // The run refuses to load one, so the window must not produce one —
        // and one bad entry must not cost the good ones beside it.
        let list = r#"[{"key":"A|a.sas|x","status":"closed","reason":"","who":"L","date":"d"},
                       {"key":"B|b.sas|y","status":"closed","reason":"checked","who":"L","date":"d"}]"#;
        let mut decisions = Decisions::default();
        assert_eq!(apply(&mut decisions, list), 1, "only the sound one");
        assert_eq!(decisions.status("A|a.sas|x"), ReviewStatus::Open);
        assert_eq!(decisions.status("B|b.sas|y"), ReviewStatus::Closed);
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

    #[test]
    fn a_windows_path_becomes_a_url_the_webview_will_load() {
        assert_eq!(
            as_file_url(Path::new("C:\\studies\\xyz001\\audit.html")),
            "file:///C:/studies/xyz001/audit.html"
        );
    }
}
