//! What the window is given from outside: where the compiler and the reference are, where an untitled program
//! lives, and how to ask the user for a file. The real ones come from the system; a test gives its own, so that it
//! can drive the window with no `qb64rust` and no file dialog.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;

use gpui_kit::{App, PathPromptOptions};

use crate::compiler;

/// The answer of a file dialog: the path chosen, `None` when the user cancelled, or the dialog's error.
pub type PathAnswer = Pin<Box<dyn Future<Output = Result<Option<PathBuf>, String>>>>;

/// How the window asks the user for a file.
pub trait Dialogs {
    /// Asks where to save a program, starting in `folder` with `name` offered.
    fn save_path(&self, folder: &Path, name: &str, cx: &mut App) -> PathAnswer;
    /// Asks which program to open.
    fn open_path(&self, cx: &mut App) -> PathAnswer;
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
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open a program".into()),
        });
        Box::pin(async move {
            match chosen.await {
                Ok(Ok(paths)) => Ok(paths.and_then(|paths| paths.into_iter().next())),
                Ok(Err(error)) => Err(error.to_string()),
                Err(canceled) => Err(canceled.to_string()),
            }
        })
    }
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
    /// How to ask for a file.
    pub dialogs: Rc<dyn Dialogs>,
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
            dialogs: Rc::new(SystemDialogs),
        }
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

/// Where a first save is offered: the user's Documents folder, else the home folder, else the current one. The
/// system is asked where Documents is (on Windows its known folder), because it may be moved, as OneDrive does.
fn documents_folder() -> PathBuf {
    dirs::document_dir()
        .filter(|folder| folder.is_dir())
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}
