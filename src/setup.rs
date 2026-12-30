//! What the window is given from outside: where the compiler and the reference are, where an untitled program
//! lives, where the IDE keeps its own data, and how to ask the user. The real ones come from the system; a test gives
//! its own, so that it can drive the window with no `qb64rust` and no file dialog.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{App, PathPromptOptions, PromptButton, PromptLevel, Window};
use smol::channel::Receiver;

use crate::compiler;
use crate::health::{Probes, SystemProbes};
use crate::new_version::AskLatest;

/// The answer of a file dialog: the path chosen, `None` when the user cancelled, or the dialog's error.
pub type PathAnswer = Pin<Box<dyn Future<Output = Result<Option<PathBuf>, String>>>>;

/// What to do with a file's unsaved changes when its tab closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAnswer {
    /// Save them, then close.
    Save,
    /// Close without them.
    DontSave,
    /// Leave the tab open.
    Cancel,
}

/// The answer to come of the question about unsaved changes.
pub type CloseQuestion = Pin<Box<dyn Future<Output = CloseAnswer>>>;

/// What to do with the lines that include a renamed file by its old name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinesAnswer {
    /// Change them.
    Change,
    /// Leave them.
    Leave,
    /// Change them, and from now on with no question.
    Always,
}

/// The answer to come of a question that is answered with yes or no.
pub type YesOrNo = Pin<Box<dyn Future<Output = bool>>>;

/// The most lines that the question about them lists.
const LISTED: usize = 15;

/// How the window asks the user.
pub trait Dialogs {
    /// Asks where to save a program, starting in `folder` with `name` offered.
    fn save_path(&self, folder: &Path, name: &str, cx: &mut App) -> PathAnswer;
    /// Asks which program to open.
    fn open_path(&self, cx: &mut App) -> PathAnswer;
    /// Asks which folder to open.
    fn open_folder(&self, cx: &mut App) -> PathAnswer;
    /// Shows a file or a folder in the system's own window for files, selected.
    fn show_in_explorer(&self, path: &Path, cx: &mut App);
    /// Asks what to do with the unsaved changes of the file called `name`, whose tab closes.
    fn close_tab(&self, name: &str, window: &mut Window, cx: &mut App) -> CloseQuestion;
    /// Asks whether to delete the file or the folder called `name`.
    fn delete(&self, name: &str, folder: bool, window: &mut Window, cx: &mut App) -> YesOrNo;
    /// Moves a file or a folder to the Recycle Bin. The answer is whether it is gone, or why it could not be deleted.
    fn recycle(&self, path: &Path, cx: &mut App) -> Pin<Box<dyn Future<Output = Result<bool, String>>>>;
    /// Asks whether to move the file or the folder called `name` into the folder called `folder`.
    fn move_file(&self, name: &str, folder: &str, window: &mut Window, cx: &mut App) -> YesOrNo;
    /// Asks whether to change `lines`, which include a file by its old name `name`.
    fn change_lines(
        &self,
        name: &str,
        lines: &[String],
        window: &mut Window,
        cx: &mut App,
    ) -> Pin<Box<dyn Future<Output = LinesAnswer>>>;
}

/// The system's own file dialogs.
pub struct SystemDialogs;

impl Dialogs for SystemDialogs {
    /// The system's dialog to save a file.
    fn save_path(&self, folder: &Path, name: &str, cx: &mut App) -> PathAnswer {
        let chosen = cx.prompt_for_new_path(folder, Some(name));
        Box::pin(async move {
            match chosen.await {
                Ok(Ok(path)) => Ok(path),
                Ok(Err(error)) => Err(error.to_string()),
                Err(canceled) => Err(canceled.to_string()),
            }
        })
    }

    /// The system's dialog to open a file.
    fn open_path(&self, cx: &mut App) -> PathAnswer {
        ask_path(false, "Open a program", cx)
    }

    /// The system's dialog to choose a folder.
    fn open_folder(&self, cx: &mut App) -> PathAnswer {
        ask_path(true, "Open a folder", cx)
    }

    /// The Explorer on Windows, the Finder on macOS.
    fn show_in_explorer(&self, path: &Path, cx: &mut App) {
        cx.reveal_path(path);
    }

    /// The system's message box with three buttons. Esc and its close button are Cancel.
    fn close_tab(&self, name: &str, window: &mut Window, cx: &mut App) -> CloseQuestion {
        let question = format!("Save the changes to {name}?");
        let answers = [
            PromptButton::ok("Save"),
            PromptButton::new("Don't Save"),
            PromptButton::cancel("Cancel"),
        ];
        let detail = Some("Its tab closes. Changes that are not saved are lost.");
        let answer = window.prompt(PromptLevel::Warning, &question, detail, &answers, cx);
        Box::pin(async move {
            match answer.await {
                Ok(0) => CloseAnswer::Save,
                Ok(1) => CloseAnswer::DontSave,
                _ => CloseAnswer::Cancel,
            }
        })
    }

    /// The system's message box with two buttons.
    fn delete(&self, name: &str, folder: bool, window: &mut Window, cx: &mut App) -> YesOrNo {
        let detail = if folder {
            "Everything in the folder goes with it."
        } else {
            ""
        };
        ask_yes(
            &format!("Delete {name}?"),
            detail,
            "Move to the Recycle Bin",
            window,
            cx,
        )
    }

    /// Windows' Recycle Bin. Windows may ask something of its own there, so it has a thread of its own.
    fn recycle(&self, path: &Path, _cx: &mut App) -> Pin<Box<dyn Future<Output = Result<bool, String>>>> {
        #[cfg(windows)]
        // SAFETY: the function takes nothing and only looks which window is in front.
        let owner = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() } as isize;
        #[cfg(not(windows))]
        let owner = 0;
        let path = path.to_path_buf();
        let (done, answer) = smol::channel::bounded(1);
        std::thread::spawn(move || {
            let _ = done.try_send(crate::file_changes::recycle(&path, owner));
        });
        Box::pin(async move {
            let ended = |_| Err("the Recycle Bin did not answer".to_string());
            answer.recv().await.unwrap_or_else(ended)
        })
    }

    /// The system's message box with two buttons.
    fn move_file(&self, name: &str, folder: &str, window: &mut Window, cx: &mut App) -> YesOrNo {
        ask_yes(&format!("Move {name} into {folder}?"), "", "Move", window, cx)
    }

    /// The system's message box with three buttons. Esc and its close button leave the lines.
    fn change_lines(
        &self,
        name: &str,
        lines: &[String],
        window: &mut Window,
        cx: &mut App,
    ) -> Pin<Box<dyn Future<Output = LinesAnswer>>> {
        let question = format!("Change the lines that include {name}?");
        let mut detail = lines.iter().take(LISTED).cloned().collect::<Vec<_>>().join("\n");
        if lines.len() > LISTED {
            detail.push_str(&format!("\nand {} more", lines.len() - LISTED));
        }
        let change = match lines.len() {
            1 => "Change 1 Line".to_string(),
            n => format!("Change {n} Lines"),
        };
        let answers = [
            PromptButton::ok(change),
            PromptButton::cancel("Leave Them"),
            PromptButton::new("Always Change Them"),
        ];
        let answer = window.prompt(PromptLevel::Info, &question, Some(&detail), &answers, cx);
        Box::pin(async move {
            match answer.await {
                Ok(0) => LinesAnswer::Change,
                Ok(2) => LinesAnswer::Always,
                _ => LinesAnswer::Leave,
            }
        })
    }
}

/// The system's message box with the button `yes` and Cancel, which Esc and its close button are too.
fn ask_yes(question: &str, detail: &str, yes: &str, window: &mut Window, cx: &mut App) -> YesOrNo {
    let answers = [PromptButton::ok(yes.to_string()), PromptButton::cancel("Cancel")];
    let detail = Some(detail).filter(|detail| !detail.is_empty());
    let answer = window.prompt(PromptLevel::Warning, question, detail, &answers, cx);
    Box::pin(async move { answer.await == Ok(0) })
}

/// The system's dialog for one file or, with `folder`, for one folder.
fn ask_path(folder: bool, prompt: &'static str, cx: &mut App) -> PathAnswer {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: !folder,
        directories: folder,
        multiple: false,
        prompt: Some(prompt.into()),
    });
    Box::pin(async move {
        match chosen.await {
            Ok(Ok(paths)) => Ok(paths.and_then(|paths| paths.into_iter().next())),
            Ok(Err(error)) => Err(error.to_string()),
            Err(canceled) => Err(canceled.to_string()),
        }
    })
}

/// What the window starts from.
#[derive(Clone)]
pub struct Setup {
    /// The `qb64rust` that checks and builds programs. With none, no server is started and Run is disabled.
    pub compiler: Option<PathBuf>,
    /// The C++ toolchain the compiler is given, from the IDE's own folder. With none, the compiler finds its own.
    pub toolchain: Option<PathBuf>,
    /// The folder of the reference's pages.
    pub reference: Option<PathBuf>,
    /// The folder where a program lives until it is saved.
    pub untitled_folder: PathBuf,
    /// The folder a first save offers.
    pub documents: PathBuf,
    /// The folder of the IDE's own data: the session, unsaved text, the history and the settings.
    pub data: PathBuf,
    /// The files named on the command line, opened beside the session's.
    pub files: Vec<PathBuf>,
    /// The files that other IDEs hand to this one, a list for each request.
    pub requests: Option<Receiver<Vec<PathBuf>>>,
    /// The Git that is asked which files differ from the last commit.
    pub git: PathBuf,
    /// How to ask the user.
    pub dialogs: Rc<dyn Dialogs>,
    /// How the programs of the installation are asked, for its check and for About.
    pub probes: Arc<dyn Probes>,
    /// How the latest release is asked for.
    pub latest: AskLatest,
    /// What answers in place of a language server in a test.
    #[cfg(test)]
    pub server: Option<std::sync::Arc<crate::lsp_client::LspClient>>,
    /// What gives a debugger in place of the real one in a test, for each start of a program.
    #[cfg(test)]
    pub debugger: Option<Rc<dyn Fn() -> Arc<crate::dap_client::DapClient>>>,
}

impl Setup {
    /// The real compiler, reference, folders and dialogs.
    pub fn from_system() -> Self {
        let untitled_folder = std::env::temp_dir()
            .join("qb64rust-ide")
            .join(format!("untitled-{}", std::process::id()));
        let compiler = compiler::find_compiler();
        Self {
            toolchain: compiler::find_toolchain(compiler.as_deref()),
            compiler,
            reference: compiler::find_reference(),
            untitled_folder,
            documents: documents_folder(),
            data: data_folder(),
            files: Vec::new(),
            requests: None,
            git: "git".into(),
            dialogs: Rc::new(SystemDialogs),
            probes: Arc::new(SystemProbes),
            latest: Arc::new(crate::new_version::ask_github),
            #[cfg(test)]
            server: None,
            #[cfg(test)]
            debugger: None,
        }
    }

    /// The file of the scratch program.
    pub fn scratch_path(&self) -> PathBuf {
        self.data.join("scratch").join("scratch.bas")
    }

    /// A file of its own in the untitled folder, for a program not saved yet.
    pub fn untitled_path(&self) -> PathBuf {
        let _ = std::fs::create_dir_all(&self.untitled_folder);
        let mut n = 1;
        loop {
            let path = self.untitled_folder.join(format!("untitled{n}.bas"));
            if !path.exists() {
                return path;
            }
            n += 1;
        }
    }
}

/// The variable that names another folder for the IDE's own data, for a trial that must not touch the user's.
pub const DATA_VARIABLE: &str = "QB64RUST_IDE_DATA";

/// The folder of the IDE's own data: the one `QB64RUST_IDE_DATA` names, else `qb64rust-ide` in the user's local
/// application data, on Windows `%LOCALAPPDATA%`. It is not in the IDE's own folder, so an uninstall leaves it.
fn data_folder() -> PathBuf {
    std::env::var_os(DATA_VARIABLE)
        .filter(|folder| !folder.is_empty())
        .map(PathBuf::from)
        .or_else(|| dirs::data_local_dir().map(|folder| folder.join("qb64rust-ide")))
        .unwrap_or_else(|| std::env::temp_dir().join("qb64rust-ide-data"))
}

/// Where a first save is offered: the user's Documents folder, else the home folder, else the current one. The
/// system is asked where Documents is (on Windows its known folder), because it may be moved, as OneDrive does.
fn documents_folder() -> PathBuf {
    dirs::document_dir()
        .filter(|folder| folder.is_dir())
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}
