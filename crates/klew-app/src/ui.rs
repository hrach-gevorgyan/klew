//! The window: choose a study, audit it, work through the findings.
//!
//! Native Win32 controls. No embedded browser, no HTML engine, no GPU — the
//! controls Windows already draws, on a machine with no admin rights and no
//! graphics card (`CONSTRAINTS.md` C2 and the environment above it).
//!
//! The review happens here, in the application. The HTML report is still
//! written on every run and still holds the decisions, but it is now the thing
//! you *send* — to QA, to the TMF, to somebody without Klew — rather than the
//! thing you work in. That split is what let the browser go.
//!
//! Everything this file decides is in `rows.rs` and `review.rs`, which have no
//! window in them and are tested. What is left here is placement and wiring,
//! which no test can check and which needs somebody to look at it.

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Mutex},
};

use klew_model::{Area, AuditResult, ReviewStatus};
use native_windows_gui as nwg;

use crate::{
    review::{today, Decisions, Refused},
    rows::{self, Row, Showing},
};

/// What the user has set up, and what came back.
#[derive(Default)]
struct State {
    root: Option<PathBuf>,
    output: Option<PathBuf>,
    folders: Vec<(String, Area)>,
    declared_only: bool,
    running: bool,

    audit: Option<AuditResult>,
    rows: Vec<Row>,
    /// Indices into `rows`, in the order the list shows them.
    shown: Vec<usize>,
    decisions: Decisions,
    report: Option<PathBuf>,
}

enum Finished {
    Ok(Box<AuditResult>, PathBuf),
    Failed(String),
}

const ROLES: [(Area, &str); 6] = [
    (Area::Setup, "Setup — libnames and constants"),
    (Area::Macros, "Macros — shared code"),
    (Area::Programs, "Programs — SDTM, ADaM, TLF"),
    (Area::Qc, "QC — independent checking"),
    (Area::Logs, "Logs — .log files from a run"),
    (Area::Output, "Output — what ships"),
];

fn role_label(area: Area) -> &'static str {
    ROLES
        .iter()
        .find(|(role, _)| *role == area)
        .map(|(_, label)| *label)
        .unwrap_or("Programs — SDTM, ADaM, TLF")
}

pub fn fatal(message: &str) {
    nwg::modal_fatal_message(nwg::ControlHandle::NoHandle, "Klew", message);
}

pub fn run() -> Result<(), String> {
    nwg::init().map_err(|e| format!("cannot start the window: {e}"))?;
    nwg::enable_visual_styles();
    Ui::build()?;
    nwg::dispatch_thread_events();
    Ok(())
}

/// Where things sit, in device-independent pixels.
const EDGE: i32 = 18;
const LINE: i32 = 28;
const GAP: i32 = 12;
const WIDE: i32 = 1180;
const TALL: i32 = 860;

struct Ui {
    window: nwg::Window,
    tabs: nwg::TabsContainer,
    /// Held, not dropped. Every control on a page is parented to one of
    /// these, and dropping an nwg control destroys its window — which left the
    /// application showing two empty tabs over a blank rectangle.
    _study_tab: nwg::Tab,
    _findings_tab: nwg::Tab,

    root_box: nwg::TextInput,
    browse: nwg::Button,
    out_box: nwg::TextInput,
    browse_out: nwg::Button,
    table: nwg::ListView,
    role_box: nwg::ComboBox<&'static str>,
    set_role: nwg::Button,
    add_folder: nwg::Button,
    drop_folder: nwg::Button,
    scan_box: nwg::ComboBox<&'static str>,
    audit_button: nwg::Button,
    progress: nwg::ProgressBar,
    status: nwg::Label,

    show_box: nwg::ComboBox<&'static str>,
    counts: nwg::Label,
    list: nwg::ListView,
    detail: nwg::TextBox,
    source: nwg::TextBox,
    who: nwg::TextInput,
    reason: nwg::TextInput,
    open_it: nwg::Button,
    in_review: nwg::Button,
    close_it: nwg::Button,
    save: nwg::Button,
    export: nwg::Button,
    note: nwg::Label,

    chooser: nwg::FileDialog,
    saver: nwg::FileDialog,
    done: nwg::Notice,
    result: Arc<Mutex<Option<Finished>>>,
    state: RefCell<State>,
}

impl Ui {
    fn build() -> Result<(), String> {
        let body = font(15, false)?;
        let head = font(16, true)?;
        let code = mono(14)?;

        let mut window = Default::default();
        nwg::Window::builder()
            .size((WIDE, TALL))
            .position((120, 40))
            .title("Klew")
            .flags(nwg::WindowFlags::MAIN_WINDOW | nwg::WindowFlags::VISIBLE)
            .build(&mut window)
            .map_err(|e| e.to_string())?;

        let mut tabs = Default::default();
        // Sized explicitly. A container with no size is zero pixels wide, and
        // the window opens blank with two empty tab stubs on it — which is
        // exactly what it did.
        nwg::TabsContainer::builder()
            .position((0, 0))
            .size((WIDE, TALL))
            .font(Some(&body))
            .parent(&window)
            .build(&mut tabs)
            .map_err(|e| e.to_string())?;

        let mut study_tab = Default::default();
        nwg::Tab::builder()
            .text("Study")
            .parent(&tabs)
            .build(&mut study_tab)
            .map_err(|e| e.to_string())?;

        let mut findings_tab = Default::default();
        nwg::Tab::builder()
            .text("Findings")
            .parent(&tabs)
            .build(&mut findings_tab)
            .map_err(|e| e.to_string())?;

        // ------------------------------------------------------------- study
        let mut root_box = Default::default();
        let mut browse = Default::default();
        let mut out_box = Default::default();
        let mut browse_out = Default::default();
        let mut table = Default::default();
        let mut role_box = Default::default();
        let mut set_role = Default::default();
        let mut add_folder = Default::default();
        let mut drop_folder = Default::default();
        let mut scan_box = Default::default();
        let mut audit_button = Default::default();
        let mut progress = Default::default();
        let mut status = Default::default();

        let mut y = EDGE;
        label(&study_tab, &head, "The study folder", (EDGE, y), (400, 22))?;
        y += 24;
        label(
            &study_tab,
            &body,
            "Everything below it is read from here.",
            (EDGE, y),
            (700, 20),
        )?;
        y += 24;
        text_input(&study_tab, &body, (EDGE, y), 860, true, &mut root_box)?;
        button(&study_tab, &body, "Choose…", (890, y), 150, &mut browse)?;

        y += LINE + GAP + 8;
        label(
            &study_tab,
            &head,
            "Folders, and what each one holds",
            (EDGE, y),
            (500, 22),
        )?;
        y += 24;
        label(
            &study_tab,
            &body,
            "Guessed from the names — correct anything wrong. Saved to klew.toml and reused.",
            (EDGE, y),
            (1000, 20),
        )?;
        y += 24;
        nwg::ListView::builder()
            .list_style(nwg::ListViewStyle::Detailed)
            .ex_flags(nwg::ListViewExFlags::GRID | nwg::ListViewExFlags::FULL_ROW_SELECT)
            .position((EDGE, y))
            .size((1022, 230))
            .parent(&study_tab)
            .build(&mut table)
            .map_err(|e| e.to_string())?;
        column(&table, 0, 560, "Folder");
        column(&table, 1, 450, "Holds");
        table.set_headers_enabled(true);

        y += 230 + GAP;
        nwg::ComboBox::builder()
            .collection(ROLES.iter().map(|(_, text)| *text).collect())
            .position((EDGE, y))
            .size((300, LINE))
            .font(Some(&body))
            .parent(&study_tab)
            .build(&mut role_box)
            .map_err(|e| e.to_string())?;
        button(
            &study_tab,
            &body,
            "Set for selected",
            (330, y),
            160,
            &mut set_role,
        )?;
        button(
            &study_tab,
            &body,
            "Add folder…",
            (500, y),
            140,
            &mut add_folder,
        )?;
        button(&study_tab, &body, "Remove", (650, y), 120, &mut drop_folder)?;

        y += LINE + GAP + 8;
        label(&study_tab, &head, "How much to read", (EDGE, y), (400, 22))?;
        y += 26;
        nwg::ComboBox::builder()
            .collection(vec![
                "Everything under the study folder",
                "Only the folders listed above",
            ])
            .selected_index(Some(0))
            .position((EDGE, y))
            .size((420, LINE))
            .font(Some(&body))
            .parent(&study_tab)
            .build(&mut scan_box)
            .map_err(|e| e.to_string())?;

        label(
            &study_tab,
            &head,
            "Where the report goes",
            (500, y - 26),
            (400, 22),
        )?;
        text_input(&study_tab, &body, (500, y), 390, true, &mut out_box)?;
        out_box.set_text("The study folder");
        button(&study_tab, &body, "Choose…", (900, y), 140, &mut browse_out)?;

        y += LINE + GAP + 14;
        nwg::Button::builder()
            .text("Run the audit")
            .position((EDGE, y))
            .size((200, 40))
            .font(Some(&head))
            .parent(&study_tab)
            .build(&mut audit_button)
            .map_err(|e| e.to_string())?;
        audit_button.set_enabled(false);

        nwg::ProgressBar::builder()
            .range(0..100)
            .position((236, y + 13))
            .size((280, 14))
            .parent(&study_tab)
            .build(&mut progress)
            .map_err(|e| e.to_string())?;
        progress.set_visible(false);

        nwg::Label::builder()
            .text("Choose a study folder to begin.")
            .position((536, y + 12))
            .size((500, 20))
            .font(Some(&body))
            .parent(&study_tab)
            .build(&mut status)
            .map_err(|e| e.to_string())?;

        // ---------------------------------------------------------- findings
        let mut show_box = Default::default();
        let mut counts = Default::default();
        let mut list = Default::default();
        let mut detail = Default::default();
        let mut source = Default::default();
        let mut who = Default::default();
        let mut reason = Default::default();
        let mut open_it = Default::default();
        let mut in_review = Default::default();
        let mut close_it = Default::default();
        let mut save = Default::default();
        let mut export = Default::default();
        let mut note = Default::default();

        let mut fy = EDGE;
        nwg::ComboBox::builder()
            .collection(Showing::all().iter().map(|s| s.label()).collect())
            .selected_index(Some(0))
            .position((EDGE, fy))
            .size((380, LINE))
            .font(Some(&body))
            .parent(&findings_tab)
            .build(&mut show_box)
            .map_err(|e| e.to_string())?;

        nwg::Label::builder()
            .text("Run an audit first.")
            .position((410, fy + 5))
            .size((640, 20))
            .font(Some(&body))
            .parent(&findings_tab)
            .build(&mut counts)
            .map_err(|e| e.to_string())?;

        fy += LINE + GAP;
        nwg::ListView::builder()
            .list_style(nwg::ListViewStyle::Detailed)
            .ex_flags(nwg::ListViewExFlags::GRID | nwg::ListViewExFlags::FULL_ROW_SELECT)
            .position((EDGE, fy))
            .size((1022, 300))
            .parent(&findings_tab)
            .build(&mut list)
            .map_err(|e| e.to_string())?;
        column(&list, 0, 96, "Severity");
        column(&list, 1, 96, "Status");
        column(&list, 2, 300, "Check");
        column(&list, 3, 270, "Where");
        column(&list, 4, 250, "What");
        list.set_headers_enabled(true);

        fy += 300 + GAP;
        text_area(&findings_tab, &body, (EDGE, fy), (500, 200), &mut detail)?;
        text_area(&findings_tab, &code, (532, fy), (508, 200), &mut source)?;

        fy += 200 + GAP;
        label(&findings_tab, &body, "Your name", (EDGE, fy + 6), (90, 20))?;
        text_input(&findings_tab, &body, (110, fy), 200, false, &mut who)?;
        label(&findings_tab, &body, "Why", (326, fy + 6), (40, 20))?;
        text_input(&findings_tab, &body, (370, fy), 670, false, &mut reason)?;

        fy += LINE + GAP;
        button(&findings_tab, &body, "Open", (EDGE, fy), 110, &mut open_it)?;
        button(
            &findings_tab,
            &body,
            "In review",
            (138, fy),
            130,
            &mut in_review,
        )?;
        button(
            &findings_tab,
            &body,
            "Closed",
            (286, fy),
            110,
            &mut close_it,
        )?;
        button(
            &findings_tab,
            &body,
            "Save into the report",
            (700, fy),
            180,
            &mut save,
        )?;
        button(
            &findings_tab,
            &body,
            "Export a copy…",
            (890, fy),
            150,
            &mut export,
        )?;

        fy += LINE + 6;
        nwg::Label::builder()
            .text("")
            .position((EDGE, fy))
            .size((1022, 36))
            .font(Some(&body))
            .parent(&findings_tab)
            .build(&mut note)
            .map_err(|e| e.to_string())?;

        let mut chooser = Default::default();
        nwg::FileDialog::builder()
            .action(nwg::FileDialogAction::OpenDirectory)
            .title("Choose a folder")
            .build(&mut chooser)
            .map_err(|e| e.to_string())?;

        let mut saver = Default::default();
        nwg::FileDialog::builder()
            .action(nwg::FileDialogAction::Save)
            .title("Export a copy of the report")
            .build(&mut saver)
            .map_err(|e| e.to_string())?;

        let mut done = Default::default();
        nwg::Notice::builder()
            .parent(&window)
            .build(&mut done)
            .map_err(|e| e.to_string())?;

        let ui = Rc::new(Ui {
            window,
            tabs,
            _study_tab: study_tab,
            _findings_tab: findings_tab,
            root_box,
            browse,
            out_box,
            browse_out,
            table,
            role_box,
            set_role,
            add_folder,
            drop_folder,
            scan_box,
            audit_button,
            progress,
            status,
            show_box,
            counts,
            list,
            detail,
            source,
            who,
            reason,
            open_it,
            in_review,
            close_it,
            save,
            export,
            note,
            chooser,
            saver,
            done,
            result: Arc::new(Mutex::new(None)),
            state: RefCell::new(State::default()),
        });

        let events = ui.clone();
        let handler =
            nwg::full_bind_event_handler(&ui.window.handle, move |event, _data, handle| {
                use nwg::Event as E;
                let ui = &events;
                match event {
                    E::OnWindowClose => nwg::stop_thread_dispatch(),
                    E::OnListViewItemChanged if handle == ui.list.handle => ui.show_selected(),
                    E::OnComboxBoxSelection if handle == ui.show_box.handle => ui.refilter(),
                    E::OnComboxBoxSelection if handle == ui.scan_box.handle => {
                        ui.state.borrow_mut().declared_only = ui.scan_box.selection() == Some(1);
                    }
                    E::OnNotice if handle == ui.done.handle => ui.finished(),
                    E::OnButtonClick => {
                        if handle == ui.browse.handle {
                            ui.choose_root();
                        } else if handle == ui.browse_out.handle {
                            ui.choose_output();
                        } else if handle == ui.set_role.handle {
                            ui.set_selected_role();
                        } else if handle == ui.add_folder.handle {
                            ui.add_a_folder();
                        } else if handle == ui.drop_folder.handle {
                            ui.remove_selected_folder();
                        } else if handle == ui.audit_button.handle {
                            ui.start_audit();
                        } else if handle == ui.open_it.handle {
                            ui.decide(ReviewStatus::Open);
                        } else if handle == ui.in_review.handle {
                            ui.decide(ReviewStatus::InReview);
                        } else if handle == ui.close_it.handle {
                            ui.decide(ReviewStatus::Closed);
                        } else if handle == ui.save.handle {
                            ui.write_report(None);
                        } else if handle == ui.export.handle {
                            ui.export_report();
                        }
                    }
                    _ => {}
                }
            });

        // Both live as long as the window does, which is as long as the
        // process: dropping the handler unhooks every button, and dropping the
        // Ui destroys every control on the screen. The fonts need no such care
        // — nwg::Font is a handle wrapper with no Drop.
        std::mem::forget(handler);
        std::mem::forget(ui);
        Ok(())
    }

    fn say(&self, text: &str) {
        self.status.set_text(text);
    }

    fn choose_root(&self) {
        let Some(chosen) = self.pick_folder(None) else {
            return;
        };
        self.root_box.set_text(&chosen.to_string_lossy());

        let (folders, note) = detect(&chosen);
        {
            let mut state = self.state.borrow_mut();
            state.root = Some(chosen);
            state.folders = folders;
        }
        self.draw_folders();
        self.audit_button.set_enabled(true);
        self.say(&note);
    }

    fn choose_output(&self) {
        let start = self.state.borrow().root.clone();
        let Some(chosen) = self.pick_folder(start.as_deref()) else {
            return;
        };
        self.out_box.set_text(&chosen.to_string_lossy());
        self.state.borrow_mut().output = Some(chosen);
    }

    fn pick_folder(&self, under: Option<&Path>) -> Option<PathBuf> {
        if let Some(under) = under {
            let _ = self.chooser.set_default_folder(&under.to_string_lossy());
        }
        if !self.chooser.run(Some(&self.window)) {
            return None;
        }
        self.chooser.get_selected_item().ok().map(PathBuf::from)
    }

    fn draw_folders(&self) {
        self.table.clear();
        let state = self.state.borrow();
        for (row, (path, area)) in state.folders.iter().enumerate() {
            insert(&self.table, row, 0, path);
            insert(&self.table, row, 1, role_label(*area));
        }
    }

    fn set_selected_role(&self) {
        let Some(row) = self.table.selected_item() else {
            self.say("Select a folder in the table first.");
            return;
        };
        let Some(index) = self.role_box.selection() else {
            self.say("Choose what it holds, then press Set for selected.");
            return;
        };
        if let Some((area, _)) = ROLES.get(index) {
            let mut state = self.state.borrow_mut();
            if let Some(entry) = state.folders.get_mut(row) {
                entry.1 = *area;
            }
        }
        self.draw_folders();
    }

    fn add_a_folder(&self) {
        let root = match self.state.borrow().root.clone() {
            Some(root) => root,
            None => {
                self.say("Choose the study folder first.");
                return;
            }
        };
        let Some(chosen) = self.pick_folder(Some(&root)) else {
            return;
        };

        let said = match chosen.strip_prefix(&root) {
            Err(_) => "That folder is outside the study, so nothing in it belongs to this audit."
                .to_string(),
            Ok(relative) => {
                let relative = relative.to_string_lossy().replace('\\', "/");
                if relative.is_empty() {
                    "That is the study folder itself. Add one of the folders inside it.".to_string()
                } else {
                    let mut state = self.state.borrow_mut();
                    if state.folders.iter().any(|(path, _)| *path == relative) {
                        format!("{relative} is already listed.")
                    } else {
                        state.folders.push((relative.clone(), Area::Programs));
                        format!("Added {relative}. Set what it holds.")
                    }
                }
            }
        };
        self.draw_folders();
        self.say(&said);
    }

    fn remove_selected_folder(&self) {
        let Some(row) = self.table.selected_item() else {
            self.say("Select a folder in the table first.");
            return;
        };
        let removed = {
            let mut state = self.state.borrow_mut();
            if row >= state.folders.len() {
                return;
            }
            state.folders.remove(row).0
        };
        self.draw_folders();
        self.say(&format!(
            "Removed {removed}. Under \"only the folders listed above\" it will not be read."
        ));
    }

    fn start_audit(&self) {
        let (root, folders, declared, output) = {
            let state = self.state.borrow();
            if state.running {
                return;
            }
            match &state.root {
                Some(root) => (
                    root.clone(),
                    state.folders.clone(),
                    state.declared_only,
                    state.output.clone().unwrap_or_else(|| root.clone()),
                ),
                None => {
                    self.say("Choose the study folder first.");
                    return;
                }
            }
        };

        if declared && folders.is_empty() {
            self.say("Nothing would be read: the table is empty and only listed folders count.");
            return;
        }
        if let Err(error) = write_config(&root, &folders, declared) {
            self.say(&error);
            return;
        }

        self.state.borrow_mut().running = true;
        self.audit_button.set_enabled(false);
        self.progress.set_visible(true);
        self.progress.set_marquee(true, 30);
        self.say("Reading the study…");

        let result = self.result.clone();
        let sender = self.done.sender();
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
            let finished = match outcome {
                Ok(outcome) => Finished::Ok(Box::new(outcome.audit), outcome.html_path),
                Err(error) => Finished::Failed(error),
            };
            if let Ok(mut slot) = result.lock() {
                *slot = Some(finished);
            }
            sender.notice();
        });
    }

    fn finished(&self) {
        let finished = self.result.lock().ok().and_then(|mut slot| slot.take());
        self.state.borrow_mut().running = false;
        self.progress.set_marquee(false, 0);
        self.progress.set_visible(false);
        self.audit_button.set_enabled(true);

        match finished {
            Some(Finished::Ok(audit, report)) => {
                {
                    let mut state = self.state.borrow_mut();
                    state.decisions = Decisions::from_audit(&audit);
                    state.rows = rows::build(&audit);
                    state.report = Some(report);
                    state.audit = Some(*audit);
                }
                self.refilter();
                self.say("Done. The findings are on the next tab.");
                self.tabs.set_selected_tab(1);
            }
            Some(Finished::Failed(error)) => {
                self.say("The audit did not finish.");
                nwg::modal_error_message(&self.window, "Klew", &error);
            }
            None => self.say("The audit finished with nothing to report, which is a bug."),
        }
    }

    /// Redraws the list for the current filter, and the counts above it.
    fn refilter(&self) {
        let showing = Showing::all()
            .get(self.show_box.selection().unwrap_or(0))
            .copied()
            .unwrap_or_default();

        self.list.clear();
        let mut shown = Vec::new();
        {
            let state = self.state.borrow();
            for (index, row) in state.rows.iter().enumerate() {
                if showing.keeps(row, &state.decisions) {
                    shown.push(index);
                }
            }
            for (line, index) in shown.iter().enumerate() {
                let row = &state.rows[*index];
                let status = row.status(&state.decisions);
                insert(&self.list, line, 0, rows::severity_word(row.severity));
                insert(&self.list, line, 1, rows::status_word(status));
                insert(&self.list, line, 2, &row.check);
                insert(&self.list, line, 3, &row.where_it_is);
                insert(&self.list, line, 4, &row.title);
            }
        }

        self.state.borrow_mut().shown = shown;
        self.recount();
    }

    fn recount(&self) {
        let said = {
            let state = self.state.borrow();
            let (in_review, closed) = state.decisions.counts();
            let to_fix = state
                .rows
                .iter()
                .filter(|row| Showing::ToFix.keeps(row, &state.decisions))
                .count();

            let mut said = format!(
                "{} shown  ·  {to_fix} still to fix  ·  {in_review} in review  ·  {closed} closed",
                state.shown.len()
            );
            // Never silent about this: a decision that exists only in this
            // window is one nobody else can see.
            let unsaved = state.decisions.unsaved();
            if unsaved > 0 {
                said.push_str(&format!("  ·  {unsaved} not yet written to the report"));
            }
            said
        };
        self.counts.set_text(&said);
    }

    fn selected_row(&self) -> Option<usize> {
        let line = self.list.selected_item()?;
        self.state.borrow().shown.get(line).copied()
    }

    fn show_selected(&self) {
        let Some(index) = self.selected_row() else {
            return;
        };
        let (said, code) = {
            let state = self.state.borrow();
            let Some(row) = state.rows.get(index) else {
                return;
            };

            // The rule id is how a reader ties this row to the catalogue and
            // to the same finding in the HTML report.
            let mut said = format!(
                "{}  ·  {}\r\n\r\n{}\r\n\r\n{}",
                row.rule,
                rows::severity_word(row.severity),
                row.title,
                row.detail
            );
            if !row.remedy.is_empty() {
                said.push_str(&format!("\r\n\r\nTo do: {}", row.remedy));
            }
            if let Some(review) = state.decisions.get(&row.key) {
                said.push_str(&format!(
                    "\r\n\r\n{} by {} on {}",
                    rows::status_word(review.status),
                    review.who,
                    review.date
                ));
                if !review.reason.is_empty() {
                    said.push_str(&format!("\r\n{}", review.reason));
                }
            }

            // The code itself, so nobody has to open the .sas to judge a row.
            let code = state
                .audit
                .as_ref()
                .zip(row.at.as_ref())
                .map(|(audit, span)| source_around(audit, span))
                .unwrap_or_default();
            (said, code)
        };

        self.detail.set_text(&said);
        self.source.set_text(&code);
    }

    fn decide(&self, status: ReviewStatus) {
        let Some(index) = self.selected_row() else {
            self.note.set_text("Select a finding in the list first.");
            return;
        };
        let who = self.who.text();
        let reason = self.reason.text();
        let key = match self.state.borrow().rows.get(index) {
            Some(row) => row.key.clone(),
            None => return,
        };

        let outcome = self
            .state
            .borrow_mut()
            .decisions
            .set(&key, status, &who, &reason, &today());

        match outcome {
            Err(Refused::NoName) => {
                self.note
                    .set_text("A disposition needs a name against it. Fill in Your name.");
                return;
            }
            Err(Refused::NoReason) => {
                self.note.set_text(
                    "Closing needs a reason. It is the part an inspector reads, and a run \
                     refuses a close without one.",
                );
                return;
            }
            Ok(()) => {}
        }

        self.note.set_text("");
        self.reason.set_text("");
        let line = self.list.selected_item();
        self.refilter();
        // Keep the reader where they were: working down a list must not send
        // them back to the top on every decision.
        if let Some(line) = line {
            self.list.select_item(line, true);
        }
        self.show_selected();
    }

    /// Writes the report, with this session's decisions inside it.
    fn write_report(&self, elsewhere: Option<PathBuf>) {
        let (mut audit, path) = {
            let state = self.state.borrow();
            match (&state.audit, &state.report) {
                (Some(audit), Some(report)) => (
                    audit.clone(),
                    elsewhere.clone().unwrap_or_else(|| report.clone()),
                ),
                _ => {
                    self.note.set_text("Run an audit first.");
                    return;
                }
            }
        };

        self.state.borrow().decisions.apply(&mut audit);

        let html = match klew_report::render_html(&audit) {
            Ok(html) => html,
            Err(error) => {
                self.note
                    .set_text(&format!("Could not build the report: {error}"));
                return;
            }
        };
        if let Err(error) = std::fs::write(&path, html) {
            self.note
                .set_text(&format!("Could not write {}: {error}", path.display()));
            return;
        }

        // Only writing over the report itself means the decisions are on disk.
        // An exported copy is a copy, and the original still holds the old
        // ones — so it does not clear the unsaved count.
        let exported = elsewhere.is_some();
        if !exported {
            self.state.borrow_mut().decisions.now_saved();
            // The JSON beside it is what a machine reads, and it would
            // otherwise still hold the decisions from before this session.
            if let Ok(json) = klew_report::render_json(&audit) {
                let _ = std::fs::write(path.with_extension("json"), json);
            }
        }
        self.recount();
        self.note.set_text(&format!(
            "{} {}",
            if exported { "Exported to" } else { "Saved to" },
            path.display()
        ));
    }

    fn export_report(&self) {
        if self.state.borrow().audit.is_none() {
            self.note.set_text("Run an audit first.");
            return;
        }
        if let Some(root) = self.state.borrow().root.clone() {
            let _ = self.saver.set_default_folder(&root.to_string_lossy());
        }
        if !self.saver.run(Some(&self.window)) {
            return;
        }
        let Ok(chosen) = self.saver.get_selected_item() else {
            return;
        };
        let mut path = PathBuf::from(chosen);
        if path.extension().is_none() {
            path.set_extension("html");
        }
        self.write_report(Some(path));
    }
}

/// A few lines of the file around the span, numbered as the file numbers them.
fn source_around(audit: &AuditResult, span: &klew_model::SourceSpan) -> String {
    let Some(entry) = audit.files.iter().find(|file| file.id == span.file) else {
        return String::new();
    };
    let Some(source) = &entry.source else {
        return format!("{}: the source was not carried in this report.", entry.path);
    };

    let lines: Vec<&str> = source.lines().collect();
    let first = span.line_start.saturating_sub(6).max(1) as usize;
    let last = (span.line_end.saturating_add(6) as usize).min(lines.len());

    let mut out = format!("{}\r\n\r\n", entry.path);
    for number in first..=last {
        let Some(text) = lines.get(number - 1) else {
            break;
        };
        let here = number as u32 >= span.line_start && number as u32 <= span.line_end;
        out.push_str(&format!(
            "{}{number:>5} | {text}\r\n",
            if here { ">" } else { " " }
        ));
    }
    out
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

fn write_config(root: &Path, folders: &[(String, Area)], declared: bool) -> Result<(), String> {
    let path = root.join("klew.toml");
    if path.exists() {
        return Ok(());
    }

    let mut lines = vec![
        "# Written by Klew from the folders confirmed on the Study tab.".to_string(),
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

fn label(
    parent: &nwg::Tab,
    with: &nwg::Font,
    text: &str,
    at: (i32, i32),
    size: (i32, i32),
) -> Result<(), String> {
    let mut made = Default::default();
    nwg::Label::builder()
        .text(text)
        .position(at)
        .size(size)
        .font(Some(with))
        .parent(parent)
        .build(&mut made)
        .map_err(|e| e.to_string())?;
    // The window owns it; nothing ever reads it back.
    std::mem::forget(made);
    Ok(())
}

fn button(
    parent: &nwg::Tab,
    with: &nwg::Font,
    text: &str,
    at: (i32, i32),
    width: i32,
    into: &mut nwg::Button,
) -> Result<(), String> {
    nwg::Button::builder()
        .text(text)
        .position(at)
        .size((width, LINE))
        .font(Some(with))
        .parent(parent)
        .build(into)
        .map_err(|e| e.to_string())
}

fn text_input(
    parent: &nwg::Tab,
    with: &nwg::Font,
    at: (i32, i32),
    width: i32,
    readonly: bool,
    into: &mut nwg::TextInput,
) -> Result<(), String> {
    nwg::TextInput::builder()
        .readonly(readonly)
        .position(at)
        .size((width, LINE))
        .font(Some(with))
        .parent(parent)
        .build(into)
        .map_err(|e| e.to_string())
}

fn text_area(
    parent: &nwg::Tab,
    with: &nwg::Font,
    at: (i32, i32),
    size: (i32, i32),
    into: &mut nwg::TextBox,
) -> Result<(), String> {
    nwg::TextBox::builder()
        .readonly(true)
        .flags(nwg::TextBoxFlags::VISIBLE | nwg::TextBoxFlags::VSCROLL)
        .position(at)
        .size(size)
        .font(Some(with))
        .parent(parent)
        .build(into)
        .map_err(|e| e.to_string())
}

fn column(list: &nwg::ListView, index: i32, width: i32, text: &str) {
    list.insert_column(nwg::InsertListViewColumn {
        index: Some(index),
        fmt: None,
        width: Some(width),
        text: Some(text.to_string()),
    });
}

fn insert(list: &nwg::ListView, row: usize, column: i32, text: &str) {
    list.insert_item(nwg::InsertListViewItem {
        index: Some(row as i32),
        column_index: column,
        text: Some(text.to_string()),
    });
}

fn font(size: u32, bold: bool) -> Result<nwg::Font, String> {
    let mut made = nwg::Font::default();
    nwg::Font::builder()
        .family("Segoe UI")
        .size(size)
        .weight(if bold { 700 } else { 400 })
        .build(&mut made)
        .map_err(|e| format!("cannot load Segoe UI: {e}"))?;
    Ok(made)
}

fn mono(size: u32) -> Result<nwg::Font, String> {
    let mut made = nwg::Font::default();
    nwg::Font::builder()
        .family("Consolas")
        .size(size)
        .build(&mut made)
        .map_err(|e| format!("cannot load Consolas: {e}"))?;
    Ok(made)
}
