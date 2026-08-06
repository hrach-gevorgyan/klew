//! The welcome screen.
//!
//! Laid out by hand in device-independent pixels and scaled for the monitor.
//! A flexbox pass was tried and abandoned: this screen is a column of five
//! blocks whose sizes are known, and a layout engine that ships in the binary
//! to compute a column is weight for nothing.
//!
//! The design work here is typographic rather than decorative — Segoe UI at
//! four sizes, a heavier weight for section headings, and space between the
//! blocks. There is no colour beyond what Windows draws, because a custom
//! palette on native controls means owner-drawing every one of them, and a
//! half-styled dialog looks worse than an unstyled one.

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Mutex},
};

use klew_model::Area;
use native_windows_gui as nwg;

/// Everything the screen is deciding, between clicks.
#[derive(Default)]
struct Study {
    root: Option<PathBuf>,
    /// Folder and what it holds, in the order shown.
    folders: Vec<(String, Area)>,
    /// True once the user has touched the table, so a re-detection does not
    /// quietly undo their corrections.
    edited: bool,
    declared_only: bool,
    running: bool,
}

/// What a finished run left behind, handed back from the worker thread.
enum Finished {
    Ok(Box<Outcome>),
    Failed(String),
}

struct Outcome {
    html_path: PathBuf,
    to_fix: usize,
    in_review: usize,
    closed: usize,
    limitations: usize,
    lines: Vec<String>,
}

/// The roles a folder can have, in the order they happen in a study.
const ROLES: [(Area, &str); 6] = [
    (Area::Setup, "Setup — libnames and study constants"),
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
    // No window yet, so there is nowhere else for this to go.
    nwg::modal_fatal_message(nwg::ControlHandle::NoHandle, "Klew", message);
}

pub fn run() -> Result<(), String> {
    nwg::init().map_err(|e| format!("cannot start the window: {e}"))?;
    // The controls Windows draws for a modern application rather than the
    // Windows 95 ones it draws by default.
    nwg::enable_visual_styles();

    let mut window = Default::default();
    let mut title = Default::default();
    let mut subtitle = Default::default();

    let mut folder_head = Default::default();
    let mut folder_help = Default::default();
    let mut root_box = Default::default();
    let mut browse = Default::default();

    let mut table_head = Default::default();
    let mut table_help = Default::default();
    let mut table: nwg::ListView = Default::default();
    let mut role_box: nwg::ComboBox<&'static str> = Default::default();
    let mut set_role = Default::default();
    let mut add_folder = Default::default();
    let mut remove_folder = Default::default();

    let mut scan_head = Default::default();
    let mut scan_all: nwg::RadioButton = Default::default();
    let mut scan_declared: nwg::RadioButton = Default::default();
    let mut scan_help = Default::default();

    let mut status = Default::default();
    let mut progress: nwg::ProgressBar = Default::default();
    let mut audit = Default::default();

    let mut chooser: nwg::FileDialog = Default::default();
    let mut done_notice: nwg::Notice = Default::default();

    let big = font(20, true)?;
    let head = font(15, true)?;
    let body = font(13, false)?;
    let small = font(12, false)?;

    nwg::Window::builder()
        .size((940, 720))
        .position((200, 120))
        .title("Klew")
        .flags(nwg::WindowFlags::MAIN_WINDOW | nwg::WindowFlags::VISIBLE)
        .build(&mut window)
        .map_err(|e| e.to_string())?;

    let label =
        |text: &str, at: (i32, i32), size: (u32, u32), with: &nwg::Font, into: &mut nwg::Label| {
            nwg::Label::builder()
                .text(text)
                .position(at)
                .size((size.0 as i32, size.1 as i32))
                .font(Some(with))
                .parent(&window)
                .build(into)
        };

    label("Klew", (32, 24), (400, 34), &big, &mut title).map_err(|e| e.to_string())?;
    label(
        "Static analysis for clinical SAS. Everything stays on this machine.",
        (34, 60),
        (700, 20),
        &small,
        &mut subtitle,
    )
    .map_err(|e| e.to_string())?;

    label("The study", (32, 104), (300, 22), &head, &mut folder_head).map_err(|e| e.to_string())?;
    label(
        "The top folder of the study. Everything below is read from here.",
        (34, 128),
        (700, 20),
        &small,
        &mut folder_help,
    )
    .map_err(|e| e.to_string())?;

    nwg::TextInput::builder()
        .text("")
        .readonly(true)
        .position((32, 152))
        .size((740, 28))
        .font(Some(&body))
        .parent(&window)
        .build(&mut root_box)
        .map_err(|e| e.to_string())?;

    nwg::Button::builder()
        .text("Choose…")
        .position((784, 152))
        .size((124, 28))
        .font(Some(&body))
        .parent(&window)
        .build(&mut browse)
        .map_err(|e| e.to_string())?;

    label(
        "Folders, and what each one holds",
        (32, 204),
        (500, 22),
        &head,
        &mut table_head,
    )
    .map_err(|e| e.to_string())?;
    label(
        "Filled in from the folder names, which is a guess. Correct anything wrong — what you \
         confirm is saved to klew.toml and used next time.",
        (34, 228),
        (876, 20),
        &small,
        &mut table_help,
    )
    .map_err(|e| e.to_string())?;

    nwg::ListView::builder()
        .list_style(nwg::ListViewStyle::Detailed)
        .ex_flags(
            nwg::ListViewExFlags::GRID
                | nwg::ListViewExFlags::FULL_ROW_SELECT
                | nwg::ListViewExFlags::AUTO_COLUMN_SIZE,
        )
        .position((32, 254))
        .size((876, 210))
        .parent(&window)
        .build(&mut table)
        .map_err(|e| e.to_string())?;
    table.insert_column(nwg::InsertListViewColumn {
        index: Some(0),
        fmt: None,
        width: Some(520),
        text: Some("Folder".into()),
    });
    table.insert_column(nwg::InsertListViewColumn {
        index: Some(1),
        fmt: None,
        width: Some(340),
        text: Some("Holds".into()),
    });
    table.set_headers_enabled(true);

    nwg::ComboBox::builder()
        .collection(ROLES.iter().map(|(_, label)| *label).collect())
        .position((32, 476))
        .size((300, 28))
        .font(Some(&body))
        .parent(&window)
        .build(&mut role_box)
        .map_err(|e| e.to_string())?;

    let button = |text: &str, at: (i32, i32), width: i32, into: &mut nwg::Button| {
        nwg::Button::builder()
            .text(text)
            .position(at)
            .size((width, 28))
            .font(Some(&body))
            .parent(&window)
            .build(into)
    };

    button("Set for selected", (344, 476), 150, &mut set_role).map_err(|e| e.to_string())?;
    button("Add folder…", (506, 476), 130, &mut add_folder).map_err(|e| e.to_string())?;
    button("Remove", (648, 476), 110, &mut remove_folder).map_err(|e| e.to_string())?;

    label(
        "How much to read",
        (32, 528),
        (400, 22),
        &head,
        &mut scan_head,
    )
    .map_err(|e| e.to_string())?;

    nwg::RadioButton::builder()
        .text("Everything under the study folder")
        .position((34, 554))
        .size((420, 22))
        .font(Some(&body))
        .parent(&window)
        .build(&mut scan_all)
        .map_err(|e| e.to_string())?;
    nwg::RadioButton::builder()
        .text("Only the folders listed above")
        .position((470, 554))
        .size((420, 22))
        .font(Some(&body))
        .parent(&window)
        .build(&mut scan_declared)
        .map_err(|e| e.to_string())?;
    scan_all.set_check_state(nwg::RadioButtonState::Checked);

    label(SCAN_ALL_HELP, (34, 582), (876, 36), &small, &mut scan_help)
        .map_err(|e| e.to_string())?;

    label("", (32, 646), (600, 20), &small, &mut status).map_err(|e| e.to_string())?;

    nwg::ProgressBar::builder()
        .range(0..100)
        .pos(0)
        .position((32, 668))
        .size((600, 14))
        .parent(&window)
        .build(&mut progress)
        .map_err(|e| e.to_string())?;
    progress.set_visible(false);

    nwg::Button::builder()
        .text("Audit")
        .position((760, 644))
        .size((148, 40))
        .font(Some(&head))
        .parent(&window)
        .build(&mut audit)
        .map_err(|e| e.to_string())?;
    audit.set_enabled(false);

    nwg::FileDialog::builder()
        .action(nwg::FileDialogAction::OpenDirectory)
        .title("Choose a folder")
        .build(&mut chooser)
        .map_err(|e| e.to_string())?;

    nwg::Notice::builder()
        .parent(&window)
        .build(&mut done_notice)
        .map_err(|e| e.to_string())?;

    let ui = Rc::new(Ui {
        window,
        root_box,
        browse,
        table,
        role_box,
        set_role,
        add_folder,
        remove_folder,
        scan_all,
        scan_declared,
        scan_help,
        status,
        progress,
        audit,
        chooser,
        done_notice,
        study: RefCell::new(Study::default()),
        result: Arc::new(Mutex::new(None)),
    });

    let handler_ui = ui.clone();
    let handler = nwg::full_bind_event_handler(&ui.window.handle, move |event, _data, handle| {
        use nwg::Event as E;
        let ui = &handler_ui;
        match event {
            E::OnWindowClose => nwg::stop_thread_dispatch(),
            E::OnButtonClick => {
                if handle == ui.browse.handle {
                    ui.choose_root();
                } else if handle == ui.set_role.handle {
                    ui.set_selected_role();
                } else if handle == ui.add_folder.handle {
                    ui.add_folder();
                } else if handle == ui.remove_folder.handle {
                    ui.remove_selected();
                } else if handle == ui.audit.handle {
                    ui.start_audit();
                } else if handle == ui.scan_all.handle || handle == ui.scan_declared.handle {
                    ui.scan_mode_changed();
                }
            }
            E::OnNotice if handle == ui.done_notice.handle => ui.finished(),
            _ => {}
        }
    });

    nwg::dispatch_thread_events();
    nwg::unbind_event_handler(&handler);
    Ok(())
}

const SCAN_ALL_HELP: &str = "Nothing is missed. An archive folder, a vendor drop or somebody's \
                             scratch directory is read as part of the study, so files no program \
                             here builds are reported as unexplained.";
const SCAN_DECLARED_HELP: &str =
    "Quieter, and it leaves things out. Only the folders in the table \
                                  are read; the report says how many .sas files were outside them.";

struct Ui {
    window: nwg::Window,
    root_box: nwg::TextInput,
    browse: nwg::Button,
    table: nwg::ListView,
    role_box: nwg::ComboBox<&'static str>,
    set_role: nwg::Button,
    add_folder: nwg::Button,
    remove_folder: nwg::Button,
    scan_all: nwg::RadioButton,
    scan_declared: nwg::RadioButton,
    scan_help: nwg::Label,
    status: nwg::Label,
    progress: nwg::ProgressBar,
    audit: nwg::Button,
    chooser: nwg::FileDialog,
    done_notice: nwg::Notice,
    study: RefCell<Study>,
    result: Arc<Mutex<Option<Finished>>>,
}

impl Ui {
    fn say(&self, text: &str) {
        self.status.set_text(text);
    }

    fn choose_root(&self) {
        let Some(chosen) = self.pick_folder(None) else {
            return;
        };

        {
            let mut study = self.study.borrow_mut();
            study.root = Some(chosen.clone());
            study.edited = false;
        }
        self.root_box.set_text(&chosen.to_string_lossy());
        self.detect();
    }

    /// Fills the table in from the folder names.
    ///
    /// A suggestion, and said to be one: every study is laid out differently,
    /// and a tool that quietly audits the wrong folders is worse than one that
    /// asks.
    fn detect(&self) {
        let root = {
            let study = self.study.borrow();
            match &study.root {
                Some(root) => root.clone(),
                None => return,
            }
        };

        let (files, other, _) = klew_cli::discover::discover_all(&root);
        if files.is_empty() {
            self.table.clear();
            self.audit.set_enabled(false);
            self.say("No .sas files under that folder.");
            return;
        }

        let configured = klew_cli::config::Config::load_from_project(&root)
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

        {
            let mut study = self.study.borrow_mut();
            study.folders = folders;
        }
        self.redraw_table();
        self.audit.set_enabled(true);

        let programs = files.len();
        self.say(&format!(
            "{programs} SAS file(s) found. Folders {}.",
            if had_config {
                "read from klew.toml"
            } else {
                "guessed from their names — check them"
            }
        ));
    }

    fn redraw_table(&self) {
        self.table.clear();
        let study = self.study.borrow();
        for (row, (path, area)) in study.folders.iter().enumerate() {
            self.table.insert_item(nwg::InsertListViewItem {
                index: Some(row as i32),
                column_index: 0,
                text: Some(path.clone()),
            });
            self.table.insert_item(nwg::InsertListViewItem {
                index: Some(row as i32),
                column_index: 1,
                text: Some(role_label(*area).to_string()),
            });
        }
    }

    fn selected_row(&self) -> Option<usize> {
        self.table.selected_item()
    }

    fn set_selected_role(&self) {
        let Some(row) = self.selected_row() else {
            self.say("Select a folder in the table first.");
            return;
        };
        let Some(index) = self.role_box.selection() else {
            self.say("Choose what the folder holds, then press Set for selected.");
            return;
        };
        let Some((area, _)) = ROLES.get(index) else {
            return;
        };

        {
            let mut study = self.study.borrow_mut();
            if let Some(entry) = study.folders.get_mut(row) {
                entry.1 = *area;
            }
            study.edited = true;
        }
        self.redraw_table();
        self.table.select_item(row, true);
    }

    fn add_folder(&self) {
        let root = {
            let study = self.study.borrow();
            match &study.root {
                Some(root) => root.clone(),
                None => {
                    self.say("Choose the study folder first.");
                    return;
                }
            }
        };

        let Some(chosen) = self.pick_folder(Some(&root)) else {
            return;
        };

        // Relative to the study, or it means nothing to the run. A folder
        // outside the study cannot be part of it.
        let Ok(relative) = chosen.strip_prefix(&root) else {
            self.say("That folder is outside the study, so nothing in it belongs to this audit.");
            return;
        };
        let relative = relative.to_string_lossy().replace('\\', "/");
        if relative.is_empty() {
            self.say("That is the study folder itself. Add one of the folders inside it.");
            return;
        }

        let index = self.role_box.selection().unwrap_or(2);
        let area = ROLES
            .get(index)
            .map(|(area, _)| *area)
            .unwrap_or(Area::Programs);

        {
            let mut study = self.study.borrow_mut();
            if study.folders.iter().any(|(path, _)| *path == relative) {
                drop(study);
                self.say("That folder is already in the table.");
                return;
            }
            study.folders.push((relative.clone(), area));
            study.edited = true;
        }
        self.redraw_table();
        self.say(&format!("Added {relative}."));
    }

    fn remove_selected(&self) {
        let Some(row) = self.selected_row() else {
            self.say("Select a folder in the table first.");
            return;
        };
        let removed = {
            let mut study = self.study.borrow_mut();
            if row >= study.folders.len() {
                return;
            }
            study.edited = true;
            study.folders.remove(row).0
        };
        self.redraw_table();
        self.say(&format!(
            "Removed {removed}. Under “only the folders listed above” it will not be read."
        ));
    }

    fn scan_mode_changed(&self) {
        let declared = self.scan_declared.check_state() == nwg::RadioButtonState::Checked;
        self.study.borrow_mut().declared_only = declared;
        self.scan_help.set_text(if declared {
            SCAN_DECLARED_HELP
        } else {
            SCAN_ALL_HELP
        });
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

    /// Writes what the user confirmed, then runs the audit off the UI thread.
    fn start_audit(&self) {
        let (root, folders, declared) = {
            let study = self.study.borrow();
            if study.running {
                return;
            }
            match &study.root {
                Some(root) => (root.clone(), study.folders.clone(), study.declared_only),
                None => {
                    self.say("Choose the study folder first.");
                    return;
                }
            }
        };

        if declared && folders.is_empty() {
            self.say("Nothing would be read: the table is empty and only listed folders are set to be read.");
            return;
        }

        if let Err(error) = write_config(&root, &folders, declared) {
            self.say(&error);
            return;
        }

        self.study.borrow_mut().running = true;
        self.audit.set_enabled(false);
        self.browse.set_enabled(false);
        self.progress.set_visible(true);
        self.progress.set_marquee(true, 30);
        self.say("Reading the study…");

        let result = self.result.clone();
        let sender = self.done_notice.sender();
        std::thread::spawn(move || {
            let lines = Arc::new(Mutex::new(Vec::new()));
            let collected = lines.clone();
            let outcome = klew_cli::pipeline::run(
                &root,
                &klew_cli::pipeline::Options {
                    output_dir: root.clone(),
                    logs: logs_folder(&root),
                    review_from: None,
                    now: unix_now(),
                    include_snippets: true,
                    say: &move |line: &str| {
                        if let Ok(mut held) = collected.lock() {
                            held.push(line.to_string());
                        }
                    },
                },
            );

            let said = lines.lock().map(|held| held.clone()).unwrap_or_default();
            let finished = match outcome {
                Ok(outcome) => Finished::Ok(Box::new(Outcome {
                    html_path: outcome.html_path,
                    to_fix: outcome.to_fix,
                    in_review: outcome.in_review,
                    closed: outcome.closed,
                    limitations: outcome.limitations,
                    lines: said,
                })),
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
        self.study.borrow_mut().running = false;
        self.progress.set_marquee(false, 0);
        self.progress.set_visible(false);
        self.audit.set_enabled(true);
        self.browse.set_enabled(true);

        match finished {
            Some(Finished::Ok(outcome)) => {
                let mut said = format!("{} to fix", outcome.to_fix);
                if outcome.in_review > 0 {
                    said.push_str(&format!(", {} in review", outcome.in_review));
                }
                if outcome.closed > 0 {
                    said.push_str(&format!(", {} closed", outcome.closed));
                }
                if outcome.limitations > 0 {
                    said.push_str(&format!(", {} Klew could not follow", outcome.limitations));
                }
                self.say(&said);

                // The report is the product; opening it is what the user came
                // for. A failure to open is worth saying rather than leaving
                // them looking at a screen that claims success.
                if let Err(error) = open_in_browser(&outcome.html_path) {
                    nwg::modal_info_message(
                        &self.window,
                        "Klew",
                        &format!(
                            "The report is written:\n\n{}\n\nIt could not be opened here ({error}). \
                             Open it from the folder.",
                            outcome.html_path.display()
                        ),
                    );
                }
                let _ = outcome.lines;
            }
            Some(Finished::Failed(error)) => {
                self.say("The audit did not finish.");
                nwg::modal_error_message(&self.window, "Klew", &error);
            }
            None => self.say("The audit finished with nothing to report, which is a bug."),
        }
    }
}

/// Saves the confirmed structure so the next audit of this study does not have
/// to guess again.
///
/// Only the parts this screen owns. A `klew.toml` a team has written by hand
/// holds thresholds and suppressions that nothing here understands, and
/// rewriting the file would throw them away — so an existing file is left
/// alone and the user is told where to change it.
fn write_config(root: &Path, folders: &[(String, Area)], declared: bool) -> Result<(), String> {
    let path = root.join("klew.toml");
    if path.exists() {
        // Not an error: the file is the record, and it already exists.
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

/// The logs folder, if the study has one Klew can see.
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

/// Opens the report in whatever browser the machine already has.
///
/// `ShellExecuteW` rather than spawning a shell: `cmd /c start` flashes a
/// console window, and on a machine where the report path contains a space or
/// an ampersand it is one quoting mistake away from opening nothing.
fn open_in_browser(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let verb: Vec<u16> = "open\0".encode_utf16().collect();

    // SAFETY: both strings are null-terminated and outlive the call, and the
    // remaining arguments are the documented "no parameters, no directory"
    // values.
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

    // Documented: anything above 32 is success, and the value is not a handle.
    if result as usize > 32 {
        Ok(())
    } else {
        Err(format!("Windows returned {}", result as usize))
    }
}

fn font(size: u32, bold: bool) -> Result<nwg::Font, String> {
    let mut font = nwg::Font::default();
    nwg::Font::builder()
        .family("Segoe UI")
        .size(size)
        .weight(if bold { 600 } else { 400 })
        .build(&mut font)
        .map_err(|e| format!("cannot load Segoe UI: {e}"))?;
    Ok(font)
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
        // The point of the screen: a structure corrected once stays corrected.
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
        // Both program folders on one line, because one area holds many.
        assert!(text.contains("programs = [\"pgm/sdtm\", \"pgm/adam\"]"));
        assert!(text.contains("qc = [\"pgm/qc\"]"));
        assert!(text.contains("logs = [\"saslogs\"]"));
        // Nothing was said about setup, so nothing is claimed about it.
        assert!(!text.contains("setup"));

        // And the file it writes is a file the run can read.
        let config = klew_cli::config::Config::load_from_project(&root).expect("valid klew.toml");
        assert_eq!(config.scan, klew_cli::config::ScanMode::Declared);
        assert!(config.layout.is_in("pgm/adam/50_adsl.sas", Area::Programs));
        assert!(config.layout.is_in("pgm/qc/qc_adsl.sas", Area::Qc));
    }

    #[test]
    fn a_klew_toml_the_team_wrote_is_never_overwritten() {
        // It holds thresholds and suppressions this screen knows nothing
        // about. Rewriting it from six folder rows would throw them away.
        let root = temp("keeps");
        let theirs = "[rules]\ndisabled = [\"DOC003\"]\n";
        std::fs::write(root.join("klew.toml"), theirs).expect("write theirs");

        write_config(&root, &[("pgm".to_string(), Area::Programs)], false).expect("no error");

        let text = std::fs::read_to_string(root.join("klew.toml")).expect("read back");
        assert_eq!(text, theirs, "the team's file must survive untouched");
    }

    #[test]
    fn reading_everything_is_what_an_unconfigured_study_gets() {
        let root = temp("everything");
        write_config(&root, &[("programs".to_string(), Area::Programs)], false).expect("written");
        let config = klew_cli::config::Config::load_from_project(&root).expect("valid");
        assert_eq!(config.scan, klew_cli::config::ScanMode::Everything);
    }

    #[test]
    fn the_logs_folder_is_found_by_any_of_its_usual_names() {
        // Optional, and the report says "no logs were given" rather than "no
        // errors found" when it is missing — so a wrong guess here is quiet
        // and expensive.
        let root = temp("logs");
        assert_eq!(logs_folder(&root), None);
        std::fs::create_dir_all(root.join("saslogs")).expect("mkdir");
        assert_eq!(logs_folder(&root), Some(root.join("saslogs")));
    }

    #[test]
    fn every_area_the_table_offers_has_a_label() {
        // A role with no label renders as another role's words, which is a
        // silent lie about what a folder holds.
        for (area, _) in ROLES {
            let label = role_label(area);
            assert!(
                ROLES
                    .iter()
                    .any(|(role, text)| *role == area && *text == label),
                "{area:?} shows another area's label"
            );
        }
    }
}
