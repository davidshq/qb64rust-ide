//! Tests of the whole window, headless, on gpui-kit's test support. The window is the real one; only `qb64rust`
//! and the file dialogs are left out (`Setup`), so no compiler, no server and no dialog is needed.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{App, AppContext, Entity, TestAppContext, VisualTestContext, WindowHandle, px, size};

use smol::channel::Receiver;

use crate::app::Ide;
use crate::compiler::{Built, Message, Severity};
use crate::dap_client::DapClient;
use crate::health::Probes;
use crate::lsp_client::LspClient;
use crate::menus::MenuState;
use crate::new_version::AskLatest;
use crate::session::Session;
use crate::setup::{CloseAnswer, CloseQuestion, Dialogs, LinesAnswer, PathAnswer, Setup, YesOrNo};

/// The key that saves: Cmd on macOS, Ctrl elsewhere.
pub const SAVE: &str = if cfg!(target_os = "macos") { "cmd-s" } else { "ctrl-s" };

/// File dialogs that answer at once with the paths a test queued, and count how often they were asked.
#[derive(Default)]
pub struct QueuedDialogs {
    answers: RefCell<VecDeque<PathBuf>>,
    asked: Cell<usize>,
    save_folders: RefCell<Vec<PathBuf>>,
    close_answers: RefCell<VecDeque<CloseAnswer>>,
    closed_names: RefCell<Vec<String>>,
    explored: RefCell<Vec<PathBuf>>,
    yes: RefCell<VecDeque<bool>>,
    questions: RefCell<Vec<String>>,
    recycling: RefCell<Option<Result<bool, String>>>,
    recycled: RefCell<Vec<PathBuf>>,
    lines_answers: RefCell<VecDeque<LinesAnswer>>,
    lines_asked: RefCell<Vec<Vec<String>>>,
}

impl QueuedDialogs {
    /// Queues the path the next dialog answers.
    pub fn answer(&self, path: PathBuf) {
        self.answers.borrow_mut().push_back(path);
    }

    /// Queues what the next question about unsaved changes answers.
    pub fn answer_close(&self, answer: CloseAnswer) {
        self.close_answers.borrow_mut().push_back(answer);
    }

    /// Queues what the next question about a deletion or a move answers.
    pub fn answer_yes(&self, yes: bool) {
        self.yes.borrow_mut().push_back(yes);
    }

    /// The questions about deletions, moves and lines, in order.
    pub fn questions(&self) -> Vec<String> {
        self.questions.borrow().clone()
    }

    /// What the Recycle Bin does from now on, in place of taking a file.
    pub fn recycle_with(&self, does: Result<bool, String>) {
        *self.recycling.borrow_mut() = Some(does);
    }

    /// What went to the Recycle Bin, in order.
    pub fn recycled(&self) -> Vec<PathBuf> {
        self.recycled.borrow().clone()
    }

    /// Queues what the next question about lines answers.
    pub fn answer_lines(&self, answer: LinesAnswer) {
        self.lines_answers.borrow_mut().push_back(answer);
    }

    /// The lines that each question about them listed.
    pub fn lines_asked(&self) -> Vec<Vec<String>> {
        self.lines_asked.borrow().clone()
    }

    /// The next queued yes, or no when none is queued.
    fn next_yes(&self, question: String) -> YesOrNo {
        self.questions.borrow_mut().push(question);
        let answer = self.yes.borrow_mut().pop_front();
        Box::pin(async move { answer.unwrap_or(false) })
    }

    /// The files the user was asked about when their tabs closed, in order.
    pub fn closed_names(&self) -> Vec<String> {
        self.closed_names.borrow().clone()
    }

    /// The folders the save dialogs started in, in order.
    pub fn save_folders(&self) -> Vec<PathBuf> {
        self.save_folders.borrow().clone()
    }

    /// What was to be shown in the Explorer, in order.
    pub fn explored(&self) -> Vec<PathBuf> {
        self.explored.borrow().clone()
    }

    /// How many dialogs were opened.
    pub fn asked(&self) -> usize {
        self.asked.get()
    }

    /// The next queued answer, or a cancel when none is queued.
    fn next(&self) -> PathAnswer {
        self.asked.set(self.asked.get() + 1);
        let answer = self.answers.borrow_mut().pop_front();
        Box::pin(async move { Ok(answer) })
    }
}

impl Dialogs for QueuedDialogs {
    /// Answers the next queued path.
    fn save_path(&self, folder: &Path, _name: &str, _cx: &mut App) -> PathAnswer {
        self.save_folders.borrow_mut().push(folder.to_path_buf());
        self.next()
    }

    /// Answers the next queued path.
    fn open_path(&self, _cx: &mut App) -> PathAnswer {
        self.next()
    }

    /// Answers the next queued path.
    fn open_folder(&self, _cx: &mut App) -> PathAnswer {
        self.next()
    }

    /// Notes the path.
    fn show_in_explorer(&self, path: &Path, _cx: &mut App) {
        self.explored.borrow_mut().push(path.to_path_buf());
    }

    /// Answers the next queued answer, or Cancel when none is queued.
    fn close_tab(&self, name: &str, _window: &mut gpui_kit::Window, _cx: &mut App) -> CloseQuestion {
        self.closed_names.borrow_mut().push(name.to_string());
        let answer = self.close_answers.borrow_mut().pop_front();
        Box::pin(async move { answer.unwrap_or(CloseAnswer::Cancel) })
    }

    /// Answers the next queued yes.
    fn delete(&self, name: &str, folder: bool, _window: &mut gpui_kit::Window, _cx: &mut App) -> YesOrNo {
        let kind = if folder { "folder" } else { "file" };
        self.next_yes(format!("delete the {kind} {name}"))
    }

    /// Deletes it for good in the test's own folder, and notes the path.
    fn recycle(&self, path: &Path, _cx: &mut App) -> Pin<Box<dyn Future<Output = Result<bool, String>>>> {
        let does = self.recycling.borrow().clone();
        let does = does.unwrap_or_else(|| {
            assert!(path.starts_with(std::env::temp_dir()), "{path:?} is not a test's");
            let gone = if path.is_dir() {
                std::fs::remove_dir_all(path)
            } else {
                std::fs::remove_file(path)
            };
            gone.map(|()| true).map_err(|error| error.to_string())
        });
        if does == Ok(true) {
            self.recycled.borrow_mut().push(path.to_path_buf());
        }
        Box::pin(async move { does })
    }

    /// Answers the next queued yes.
    fn move_file(&self, name: &str, folder: &str, _window: &mut gpui_kit::Window, _cx: &mut App) -> YesOrNo {
        self.next_yes(format!("move {name} into {folder}"))
    }

    /// Notes the lines, and answers the next queued answer, or Leave when none is queued.
    fn change_lines(
        &self,
        name: &str,
        lines: &[String],
        _window: &mut gpui_kit::Window,
        _cx: &mut App,
    ) -> Pin<Box<dyn Future<Output = LinesAnswer>>> {
        self.questions.borrow_mut().push(format!("change the lines of {name}"));
        self.lines_asked.borrow_mut().push(lines.to_vec());
        let answer = self.lines_answers.borrow_mut().pop_front();
        Box::pin(async move { answer.unwrap_or(LinesAnswer::Leave) })
    }
}

/// A folder of its own under the temporary folder, removed when the test ends.
pub struct Scratch(pub PathBuf);

impl Scratch {
    /// A new, empty folder.
    pub fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("qb64rust-ide-window-test-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    /// Removes the folder.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A window under test, with what the test needs to drive it.
pub struct Fixture {
    pub window: WindowHandle<Root>,
    pub ide: Entity<Ide>,
    pub dialogs: Rc<QueuedDialogs>,
    pub scratch: Scratch,
}

impl Fixture {
    /// Opens the window with no compiler, a scratch folder and queued dialogs.
    pub fn open(cx: &mut TestAppContext) -> Self {
        Self::open_with(cx, None)
    }

    /// Opens it with this server, if any.
    pub fn open_with(cx: &mut TestAppContext, server: Option<Arc<LspClient>>) -> Self {
        Self::open_in(cx, Scratch::new(), server)
    }

    /// Opens it in a scratch folder that a test has filled.
    pub fn open_in(cx: &mut TestAppContext, scratch: Scratch, server: Option<Arc<LspClient>>) -> Self {
        Self::init(cx);
        Self::start(cx, scratch, server)
    }

    /// Opens it with these files named on the command line and these requests of other IDEs.
    pub fn open_named(
        cx: &mut TestAppContext,
        scratch: Scratch,
        server: Option<Arc<LspClient>>,
        files: Vec<PathBuf>,
        requests: Option<Receiver<Vec<PathBuf>>>,
    ) -> Self {
        Self::init(cx);
        Self::start_with(cx, scratch, |setup| {
            setup.server = server;
            setup.files = files;
            setup.requests = requests;
        })
    }

    /// Opens it with these stand-ins for the programs of the installation.
    pub fn open_probed(cx: &mut TestAppContext, scratch: Scratch, probes: Arc<dyn Probes>) -> Self {
        Self::init(cx);
        Self::start_with(cx, scratch, |setup| setup.probes = probes)
    }

    /// Opens it with this debugger, for each program that is started with one.
    pub fn open_debugging(cx: &mut TestAppContext, debugger: Rc<dyn Fn() -> Arc<DapClient>>) -> Self {
        Self::init(cx);
        Self::start_with(cx, Scratch::new(), |setup| setup.debugger = Some(debugger))
    }

    /// Opens it with another program in Git's place.
    pub fn open_with_git(cx: &mut TestAppContext, scratch: Scratch, git: &str) -> Self {
        Self::init(cx);
        Self::start_with(cx, scratch, |setup| setup.git = git.into())
    }

    /// Opens it with this answer to which release is the latest.
    pub fn open_asking(cx: &mut TestAppContext, scratch: Scratch, latest: AskLatest) -> Self {
        Self::init(cx);
        Self::start_with(cx, scratch, |setup| setup.latest = latest)
    }

    /// Prepares the library, as `main` does before it opens the window.
    fn init(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::highlight::register(cx);
            crate::menus::init(cx);
        });
    }

    /// Starts the IDE as `main` does.
    fn start(cx: &mut TestAppContext, scratch: Scratch, server: Option<Arc<LspClient>>) -> Self {
        Self::start_with(cx, scratch, |setup| setup.server = server)
    }

    /// Starts the IDE with a setup that `change` has changed.
    fn start_with(cx: &mut TestAppContext, scratch: Scratch, change: impl FnOnce(&mut Setup)) -> Self {
        let dialogs = Rc::new(QueuedDialogs::default());
        let mut setup = Setup {
            compiler: None,
            toolchain: None,
            reference: None,
            untitled_folder: scratch.0.join("untitled"),
            documents: scratch.0.clone(),
            data: scratch.0.join("data"),
            files: Vec::new(),
            requests: None,
            git: "git".into(),
            dialogs: dialogs.clone(),
            probes: crate::health::tests::no_probes(),
            latest: Arc::new(|| Ok(None)),
            server: None,
            debugger: None,
        };
        change(&mut setup);
        let (session, restored) = Session::open(&setup.data);
        let mut ide = None;
        let window = cx.open_window(size(px(1100.), px(720.)), |window, cx| {
            let view = cx.new(|cx| Ide::new(setup, session, restored, window, cx));
            ide = Some(view.clone());
            Root::new(view, window, cx)
        });
        cx.run_until_parked();
        Self {
            window,
            ide: ide.expect("the window ran its builder"),
            dialogs,
            scratch,
        }
    }

    /// Clicks the window's close button; says whether the window may close.
    pub fn click_close(&self, cx: &mut TestAppContext) -> bool {
        VisualTestContext::from_window(self.window.into(), cx).simulate_close()
    }

    /// Ends the IDE with no chance to write anything, as from the Task Manager. Its folder stays.
    pub fn kill(self, cx: &mut TestAppContext) -> Scratch {
        let Self {
            window, ide, scratch, ..
        } = self;
        drop(ide);
        cx.update_window(window.into(), |_, window, _| window.remove_window())
            .unwrap();
        cx.run_until_parked();
        scratch
    }

    /// Closes the window as the user does and starts the IDE again on the same folders.
    pub fn restart(self, cx: &mut TestAppContext) -> Self {
        self.restart_after(cx, |_| {})
    }

    /// [`Fixture::restart`] with this server.
    pub fn restart_with(self, cx: &mut TestAppContext, server: Arc<LspClient>) -> Self {
        assert!(self.click_close(cx), "the window closes with no question");
        let scratch = self.kill(cx);
        Self::start(cx, scratch, Some(server))
    }

    /// [`Fixture::restart`] with this debugger.
    pub fn restart_debugging(self, cx: &mut TestAppContext, debugger: Rc<dyn Fn() -> Arc<DapClient>>) -> Self {
        assert!(self.click_close(cx), "the window closes with no question");
        let scratch = self.kill(cx);
        Self::start_with(cx, scratch, |setup| setup.debugger = Some(debugger))
    }

    /// [`Fixture::restart`] with these files named on the command line.
    pub fn restart_named(self, cx: &mut TestAppContext, files: Vec<PathBuf>) -> Self {
        assert!(self.click_close(cx), "the window closes with no question");
        let scratch = self.kill(cx);
        Self::start_with(cx, scratch, |setup| setup.files = files)
    }

    /// [`Fixture::restart`] with something done to the folder in between.
    pub fn restart_after(self, cx: &mut TestAppContext, between: impl FnOnce(&Path)) -> Self {
        assert!(self.click_close(cx), "the window closes with no question");
        let scratch = self.kill(cx);
        between(&scratch.0);
        Self::start(cx, scratch, None)
    }

    /// Writes a file in the scratch folder, making its folders, and returns its path.
    pub fn write(&self, name: &str, content: impl AsRef<[u8]>) -> PathBuf {
        let path = self.scratch.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
        path
    }

    /// Writes a file and opens it from the File menu.
    pub fn open_file(&self, cx: &mut TestAppContext, name: &str, content: impl AsRef<[u8]>) -> PathBuf {
        let path = self.write(name, content);
        self.dialogs.answer(path.clone());
        self.choose(cx, "File", "Open…");
        path
    }

    /// Presses a key in the code, and lets what it started finish. `ctrl-` is Cmd on macOS where the menus use it.
    pub fn press(&self, cx: &mut TestAppContext, key: &str) {
        self.with(cx, |window, cx| window.press(key, cx));
        cx.run_until_parked();
    }

    /// Types at the start of the code.
    pub fn type_first(&self, cx: &mut TestAppContext, text: &str) {
        self.click_code(cx);
        self.press(cx, "ctrl-home");
        self.with(cx, |window, cx| window.input(text, cx));
        cx.run_until_parked();
    }

    /// The names of the open files, a changed one with a `*`, the one in front in brackets.
    pub fn files(&self, cx: &mut TestAppContext) -> String {
        cx.update(|cx| {
            let ide = self.ide.read(cx);
            ide.open_files()
                .into_iter()
                .enumerate()
                .map(|(ix, (name, _, changed))| {
                    let name = format!("{name}{}", if changed { "*" } else { "" });
                    if ix == ide.front_index() {
                        format!("[{name}]")
                    } else {
                        name
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
    }

    /// The cursor's line and column, both from 1.
    pub fn cursor(&self, cx: &mut TestAppContext) -> (u32, u32) {
        cx.update(|cx| {
            let position = self.ide.read(cx).editor().read(cx).cursor_position();
            (position.line + 1, position.character + 1)
        })
    }

    /// Runs `f` on the window, after drawing a frame.
    pub fn with<R>(&self, cx: &mut TestAppContext, f: impl FnOnce(&mut gpui_kit::Window, &mut App) -> R) -> R {
        cx.update_window(self.window.into(), |_, window, cx| {
            window.render_frame(cx);
            f(window, cx)
        })
        .unwrap()
    }

    /// The label of the element with this id.
    pub fn label(&self, cx: &mut TestAppContext, id: &'static str) -> String {
        self.with(cx, |window, _| window.find(id).label().unwrap_or_default().to_string())
    }

    /// The editor's text.
    pub fn code(&self, cx: &mut TestAppContext) -> String {
        cx.update(|cx| self.ide.read(cx).editor().read(cx).value().to_string())
    }

    /// Opens the menu named `menu` in the menu bar and leaves it open.
    pub fn open_menu(&self, cx: &mut TestAppContext, menu: &str) {
        let ix = crate::menus::app_menus(&MenuState::default())
            .iter()
            .position(|m| m.name.as_ref() == menu)
            .unwrap_or_else(|| panic!("no menu {menu}"));
        self.with(cx, |window, cx| {
            window.within("app-menu-bar").within(ix).click("menu", cx)
        });
    }

    /// The labels of the items of the open menu, in order.
    pub fn menu_items(&self, cx: &mut TestAppContext) -> Vec<String> {
        self.with(cx, |window, _| {
            let menu = window.within("popup-menu");
            (0usize..)
                .map_while(|ix| menu.try_find(ix))
                .filter_map(|item| item.label().map(str::to_string))
                .collect()
        })
    }

    /// Chooses the item labelled `item` in the menu named `menu`, and lets what it started finish.
    pub fn choose(&self, cx: &mut TestAppContext, menu: &str, item: &str) {
        self.open_menu(cx, menu);
        let ix = self
            .with(cx, |window, _| {
                let menu = window.within("popup-menu");
                (0usize..)
                    .map_while(|ix| menu.try_find(ix).map(|found| (ix, found)))
                    .find(|(_, found)| found.label() == Some(item))
                    .map(|(ix, _)| ix)
            })
            .unwrap_or_else(|| panic!("no item {item} in {menu}"));
        self.with(cx, |window, cx| window.within("popup-menu").click(ix, cx));
        cx.run_until_parked();
    }

    /// The text painted in the window's last frame.
    pub fn painted(&self, cx: &mut TestAppContext) -> Vec<String> {
        self.with(cx, |window, _| {
            gpui_kit::base::test_support::texts(window)
                .iter()
                .map(|text| text.text().to_string())
                .collect()
        })
    }

    /// The text painted inside the element with this id in the last frame, one painted piece per line.
    pub fn text_in(&self, cx: &mut TestAppContext, id: &'static str) -> String {
        let id = gpui_kit::ElementId::from(id);
        self.with(cx, |window, _| {
            gpui_kit::base::test_support::texts(window)
                .iter()
                .filter(|text| text.path().contains(&id))
                .map(|text| text.text().to_string())
                .collect::<Vec<_>>()
                .join("\n")
        })
    }

    /// Clicks into the code, so that keys go to the editor.
    pub fn click_code(&self, cx: &mut TestAppContext) {
        let id = cx.update(|cx| self.ide.read(cx).editor().entity_id());
        self.with(cx, |window, cx| window.click(("input", id), cx));
    }
}

#[gpui_kit::test]
fn the_first_start_shows_the_toolbar_and_untitled(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.with(cx, |window, _| {
        for id in ["run", "new", "open", "save", "help"] {
            assert!(window.find(id).visible(), "{id} is shown");
        }
        assert_eq!(window.find("run").disabled(), Some(true), "Run waits for a compiler");
    });
    assert_eq!(fixture.label(cx, "program-name"), "Untitled");
}

#[gpui_kit::test]
fn the_status_line_names_the_variable_when_no_compiler_is_found(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let status = fixture.label(cx, "status");
    assert!(status.contains("QB64RUST"), "status: {status}");
}

#[gpui_kit::test]
fn save_asks_the_first_time_and_then_writes_without_asking(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let hello = fixture.scratch.0.join("hello.bas");
    fixture.dialogs.answer(hello.clone());
    fixture.with(cx, |window, cx| window.click("save", cx));
    cx.run_until_parked();
    assert_eq!(fixture.dialogs.asked(), 1);
    let ending = if cfg!(windows) { "\r\n" } else { "\n" };
    let expected = fixture.code(cx).replace('\n', ending);
    assert_eq!(std::fs::read_to_string(&hello).unwrap(), expected);
    assert_eq!(fixture.label(cx, "program-name"), "hello.bas");

    fixture.click_code(cx);
    fixture.with(cx, |window, cx| {
        window.input("X", cx);
        window.press(SAVE, cx);
    });
    cx.run_until_parked();
    assert_eq!(fixture.dialogs.asked(), 1, "a later save does not ask");
    let written = std::fs::read_to_string(&hello).unwrap();
    assert!(written.contains('X'), "written: {written}");
}

#[gpui_kit::test]
fn a_cancelled_save_writes_nothing(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.with(cx, |window, cx| window.click("save", cx));
    cx.run_until_parked();
    assert_eq!(fixture.dialogs.asked(), 1);
    assert_eq!(fixture.label(cx, "program-name"), "Untitled");
}

#[gpui_kit::test]
fn open_shows_the_program_and_its_name(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let game = fixture.scratch.0.join("game.bas");
    std::fs::write(&game, "PRINT \"game\"\n").unwrap();
    fixture.dialogs.answer(game.clone());
    fixture.with(cx, |window, cx| window.click("open", cx));
    cx.run_until_parked();
    assert_eq!(fixture.code(cx), "PRINT \"game\"\n");
    assert_eq!(fixture.label(cx, "program-name"), "game.bas");
    assert_eq!(cx.update(|cx| fixture.ide.read(cx).path().to_path_buf()), game);
}

#[gpui_kit::test]
fn the_menu_bar_holds_file_run_and_help(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_menu(cx, "File");
    assert_eq!(
        fixture.menu_items(cx),
        [
            "New",
            "Scratch Program",
            "Open…",
            "Open Recent",
            "Open Folder…",
            "Close Folder",
            "Save",
            "Save As…",
            "Save All",
            "Close Tab",
            "Reopen Closed Tab",
            "History of This File",
            "Encoding",
            "Settings…",
            "Exit"
        ]
    );
}

#[gpui_kit::test]
fn the_file_menu_shows_the_keys(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_menu(cx, "File");
    let painted = fixture.painted(cx);
    let modifier = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl+" };
    for key in ["N", "O", "S", "W"] {
        let shown = format!("{modifier}{key}");
        assert!(painted.contains(&shown), "{shown} is not in {painted:?}");
    }
}

#[gpui_kit::test]
fn run_in_the_run_menu_waits_for_a_compiler_as_the_button_does(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_menu(cx, "Run");
    let disabled = fixture.with(cx, |window, _| window.within("popup-menu").find(0usize).disabled());
    assert_eq!(disabled, Some(true));
}

#[gpui_kit::test]
fn save_from_the_file_menu_asks_where(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let hello = fixture.scratch.0.join("hello.bas");
    fixture.dialogs.answer(hello.clone());
    fixture.choose(cx, "File", "Save");
    assert!(hello.exists());
    assert_eq!(fixture.label(cx, "program-name"), "hello.bas");
}

#[gpui_kit::test]
fn about_from_the_help_menu_shows_the_version(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.choose(cx, "Help", "About");
    let text = help_text(&fixture, cx);
    assert!(text.contains(env!("CARGO_PKG_VERSION")), "about: {text}");
    assert!(
        text.contains("QB64RUST"),
        "about names the variable when no compiler is found: {text}"
    );
}

#[gpui_kit::test]
fn ctrl_f5_saves_and_builds_as_f5_does(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.click_code(cx);
    let key = if cfg!(target_os = "macos") { "cmd-f5" } else { "ctrl-f5" };
    fixture.with(cx, |window, cx| {
        window.input("X", cx);
        window.press(key, cx);
    });
    cx.run_until_parked();
    let path = cx.update(|cx| fixture.ide.read(cx).path().to_path_buf());
    assert!(
        std::fs::read_to_string(path).unwrap().contains('X'),
        "the key saved the program before building it"
    );
    let status = fixture.label(cx, "status");
    assert!(
        status.contains("QB64RUST"),
        "with no compiler the key says why: {status}"
    );
}

#[gpui_kit::test]
fn undo_from_the_edit_menu_removes_what_was_typed(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let before = fixture.code(cx);
    fixture.click_code(cx);
    fixture.with(cx, |window, cx| window.input("X", cx));
    assert_ne!(fixture.code(cx), before);
    fixture.choose(cx, "Edit", "Undo");
    assert_eq!(fixture.code(cx), before);
}

#[gpui_kit::test]
fn find_from_the_search_menu_opens_the_find_bar(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.click_code(cx);
    fixture.choose(cx, "Search", "Find…");
    let open = cx.update(|cx| fixture.ide.read(cx).editor().read(cx).search_session().open);
    assert!(open, "the find bar is open");
}

#[gpui_kit::test]
fn the_edit_menu_shows_the_editor_keys(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.click_code(cx);
    fixture.open_menu(cx, "Edit");
    let painted = fixture.painted(cx);
    let undo = if cfg!(target_os = "macos") { "⌘Z" } else { "Ctrl+Z" };
    assert!(painted.iter().any(|text| text == undo), "{undo} is not in {painted:?}");
}

#[gpui_kit::test]
fn save_as_writes_a_new_file_and_leaves_the_old_one(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let folder = fixture.scratch.0.join("games");
    std::fs::create_dir_all(&folder).unwrap();
    let hello = folder.join("hello.bas");
    std::fs::write(&hello, "PRINT 1\n").unwrap();
    fixture.dialogs.answer(hello.clone());
    fixture.choose(cx, "File", "Open…");

    fixture.click_code(cx);
    fixture.with(cx, |window, cx| window.input("X", cx));
    let hello2 = folder.join("hello2.bas");
    fixture.dialogs.answer(hello2.clone());
    fixture.choose(cx, "File", "Save As…");

    assert_eq!(
        fixture.dialogs.save_folders(),
        [folder],
        "Save As starts in the program's folder"
    );
    assert_eq!(
        std::fs::read_to_string(&hello).unwrap(),
        "PRINT 1\n",
        "the old file is as it was"
    );
    assert!(std::fs::read_to_string(&hello2).unwrap().contains('X'));
    assert_eq!(fixture.label(cx, "program-name"), "hello2.bas");
    assert_eq!(cx.update(|cx| fixture.ide.read(cx).path().to_path_buf()), hello2);
}

/// A name typed without an extension gets the one of the file, `.bas` for a new program.
#[gpui_kit::test]
fn save_as_adds_the_extension(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let folder = fixture.scratch.0.clone();
    fixture.dialogs.answer(folder.join("plain"));
    fixture.choose(cx, "File", "Save As…");
    assert_eq!(fixture.label(cx, "program-name"), "plain.bas");
    assert!(folder.join("plain.bas").exists() && !folder.join("plain").exists());

    fixture.open_file(cx, "turn.bm", "SUB T\nEND SUB\n");
    fixture.dialogs.answer(folder.join("turn2"));
    fixture.choose(cx, "File", "Save As…");
    assert_eq!(fixture.label(cx, "program-name"), "turn2.bm");

    // A file with no extension that is there was chosen, and the dialog asked about it.
    std::fs::write(folder.join("notes"), "old").unwrap();
    fixture.dialogs.answer(folder.join("notes"));
    fixture.choose(cx, "File", "Save As…");
    assert_eq!(fixture.label(cx, "program-name"), "notes");
}

/// The dialog asked about `plain`, so `plain.bas` is not written over.
#[gpui_kit::test]
fn an_added_extension_replaces_no_file(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let taken = fixture.write("plain.bas", "PRINT 1\n");
    fixture.dialogs.answer(fixture.scratch.0.join("plain"));
    fixture.choose(cx, "File", "Save As…");
    assert_eq!(std::fs::read_to_string(&taken).unwrap(), "PRINT 1\n");
    let status = fixture.label(cx, "status");
    assert!(status.contains("plain.bas exists already"), "status: {status}");
    assert_eq!(fixture.label(cx, "program-name"), "Untitled");
}

#[gpui_kit::test]
fn a_save_as_that_cannot_write_leaves_the_program_where_it_was(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let hello = fixture.scratch.0.join("hello.bas");
    std::fs::write(&hello, "PRINT 1\n").unwrap();
    fixture.dialogs.answer(hello.clone());
    fixture.choose(cx, "File", "Open…");

    // A file in a folder that does not exist cannot be written.
    fixture
        .dialogs
        .answer(fixture.scratch.0.join("no-such-folder").join("hello2.bas"));
    fixture.choose(cx, "File", "Save As…");
    let status = fixture.label(cx, "status");
    assert!(status.contains("could not be saved"), "status: {status}");
    assert_eq!(fixture.label(cx, "program-name"), "hello.bas");

    fixture.click_code(cx);
    fixture.with(cx, |window, cx| {
        window.input("X", cx);
        window.press(SAVE, cx);
    });
    cx.run_until_parked();
    assert_eq!(fixture.dialogs.asked(), 2, "Save wrote hello.bas without asking");
    assert!(std::fs::read_to_string(&hello).unwrap().contains('X'));
}

#[gpui_kit::test]
fn save_as_of_a_new_program_starts_in_documents(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.choose(cx, "File", "Save As…");
    assert_eq!(fixture.dialogs.save_folders(), std::slice::from_ref(&fixture.scratch.0));
}

#[gpui_kit::test]
fn exit_from_the_file_menu_quits(cx: &mut TestAppContext) {
    // The test platform does nothing on quit, so the test sees the window close, which Exit does first.
    let fixture = Fixture::open(cx);
    fixture.choose(cx, "File", "Exit");
    assert!(cx.update(|cx| cx.windows().is_empty()), "the window is closed");
}

/// Whether the panel with this id is drawn.
fn shown(fixture: &Fixture, cx: &mut TestAppContext, id: &'static str) -> bool {
    fixture.with(cx, |window, _| window.try_find(id).is_some_and(|panel| panel.visible()))
}

#[gpui_kit::test]
fn the_first_start_shows_only_the_files(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    assert_eq!(fixture.label(cx, "left-panel"), "Files");
    for id in ["help-panel", "bottom-panel"] {
        assert!(!shown(&fixture, cx, id), "{id} is closed at the first start");
    }
}

#[gpui_kit::test]
fn output_from_the_view_menu_opens_the_bottom_panel_on_it(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.choose(cx, "View", "Output");
    assert!(shown(&fixture, cx, "bottom-panel"));
    assert_eq!(fixture.label(cx, "bottom-panel"), "Output");
    assert!(!shown(&fixture, cx, "help-panel"), "the right panel stays closed");
}

#[gpui_kit::test]
fn the_close_button_closes_a_panel(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.choose(cx, "View", "Problems");
    fixture.with(cx, |window, cx| window.click("close-bottom", cx));
    assert!(!shown(&fixture, cx, "bottom-panel"));
}

#[gpui_kit::test]
fn help_and_problems_open_together_around_the_code(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.choose(cx, "View", "Problems");
    fixture.choose(cx, "Help", "About");
    let id = cx.update(|cx| fixture.ide.read(cx).editor().entity_id());
    fixture.with(cx, |window, _| {
        let code = window.find(("input", id)).bounds();
        let help = window.find("help-panel").bounds();
        let bottom = window.find("bottom-panel").bounds();
        assert!(help.left() >= code.right(), "Help is right of the code");
        assert!(bottom.top() >= code.bottom(), "Problems is below the code");
        assert!(
            bottom.right() <= help.left(),
            "the bottom panel is under the code, not under Help"
        );
    });
}

#[gpui_kit::test]
fn a_panel_opens_again_at_the_size_it_was_given(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let (columns, rows) = cx.update(|cx| fixture.ide.read(cx).panel_groups());
    fixture.choose(cx, "Help", "About");
    fixture.choose(cx, "View", "Output");
    fixture.with(cx, |window, cx| {
        columns.update(cx, |state, cx| state.resize_panel(2, px(500.), window, cx));
        rows.update(cx, |state, cx| state.resize_panel(1, px(260.), window, cx));
    });
    fixture.with(cx, |window, cx| {
        window.click("close-help", cx);
        window.click("close-bottom", cx);
    });
    fixture.choose(cx, "Help", "About");
    fixture.choose(cx, "View", "Output");
    let width = fixture.with(cx, |window, _| window.find("help-panel").bounds().size.width);
    let height = fixture.with(cx, |window, _| window.find("bottom-panel").bounds().size.height);
    assert!((width - px(500.)).abs() <= px(1.), "Help reopened {width:?} wide");
    assert!(
        (height - px(260.)).abs() <= px(1.),
        "the bottom panel reopened {height:?} high"
    );
}

#[gpui_kit::test]
fn esc_closes_the_panel_with_the_keys_and_gives_them_back_to_the_code(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.click_code(cx);
    fixture.with(cx, |window, cx| window.press("end", cx));
    let cursor = cx.update(|cx| fixture.ide.read(cx).editor().read(cx).cursor());
    fixture.choose(cx, "View", "Output");
    fixture.choose(cx, "Help", "About");
    fixture.with(cx, |window, cx| {
        window.click("help-panel", cx);
        assert_eq!(
            window.find("help-panel").focused(),
            Some(true),
            "a click gives Help the keys"
        );
        window.press("escape", cx);
    });
    assert!(!shown(&fixture, cx, "help-panel"), "Esc closed Help");
    assert!(shown(&fixture, cx, "bottom-panel"), "the bottom panel is as it was");
    let id = cx.update(|cx| fixture.ide.read(cx).editor().entity_id());
    assert_eq!(
        fixture.with(cx, |window, _| window.find(("input", id)).focused()),
        Some(true)
    );
    assert_eq!(cx.update(|cx| fixture.ide.read(cx).editor().read(cx).cursor()), cursor);
}

#[gpui_kit::test]
fn esc_in_the_code_closes_no_panel(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.choose(cx, "View", "Output");
    fixture.choose(cx, "Help", "About");
    fixture.click_code(cx);
    fixture.with(cx, |window, cx| window.press("escape", cx));
    assert!(shown(&fixture, cx, "help-panel"));
    assert!(shown(&fixture, cx, "bottom-panel"));
}

/// The text of the Help panel's page, as painted.
fn help_text(fixture: &Fixture, cx: &mut TestAppContext) -> String {
    fixture.text_in(cx, "help-page")
}

#[gpui_kit::test]
fn f1_with_no_compiler_opens_help_and_says_what_is_missing(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.click_code(cx);
    fixture.with(cx, |window, cx| window.press("f1", cx));
    assert!(shown(&fixture, cx, "help-panel"));
    let text = help_text(&fixture, cx);
    assert!(text.contains("QB64RUST"), "help: {text}");
}

#[gpui_kit::test]
fn help_on_the_word_from_the_help_menu_opens_help(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.click_code(cx);
    fixture.choose(cx, "Help", "Help on the word");
    assert!(shown(&fixture, cx, "help-panel"));
    assert_eq!(fixture.label(cx, "help-panel"), "Help");
}

#[gpui_kit::test]
fn the_close_button_of_help_gives_its_width_to_the_code(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let id = cx.update(|cx| fixture.ide.read(cx).editor().entity_id());
    let alone = fixture.with(cx, |window, _| window.find(("input", id)).bounds().size.width);
    fixture.with(cx, |window, cx| window.press("f1", cx));
    let beside = fixture.with(cx, |window, _| window.find(("input", id)).bounds().size.width);
    assert!(beside < alone);
    fixture.with(cx, |window, cx| window.click("close-help", cx));
    assert!(!shown(&fixture, cx, "help-panel"));
    let after = fixture.with(cx, |window, _| window.find(("input", id)).bounds().size.width);
    assert!(
        (after - alone).abs() <= px(1.),
        "the code is {after:?} wide again, was {alone:?}"
    );
}

/// A message of the compiler.
fn message(file: &str, line: u32, severity: Severity, text: &str) -> Message {
    Message {
        file: file.into(),
        line,
        column: 1,
        severity,
        text: text.into(),
    }
}

/// Gives the window a build's result, as if the compiler had just ended.
fn finish(fixture: &Fixture, cx: &mut TestAppContext, messages: Vec<Message>, output: &str) {
    let built = Built {
        executable: None,
        messages,
        output: output.into(),
    };
    fixture.with(cx, |window, cx| {
        fixture.ide.update(cx, |ide, cx| ide.finish_build(built, window, cx));
    });
    cx.run_until_parked();
}

/// Opens a program of four lines, `program.bas`, and returns its path.
fn open_four_lines(fixture: &Fixture, cx: &mut TestAppContext) -> PathBuf {
    let path = fixture.scratch.0.join("program.bas");
    std::fs::write(&path, "PRINT 1\nPRINT 2\nPRINT (3\nPRINT 4\n").unwrap();
    fixture.dialogs.answer(path.clone());
    fixture.choose(cx, "File", "Open…");
    path
}

/// The line of the cursor, counted from 1.
fn cursor_line(fixture: &Fixture, cx: &mut TestAppContext) -> u32 {
    cx.update(|cx| fixture.ide.read(cx).editor().read(cx).cursor_position().line + 1)
}

#[gpui_kit::test]
fn a_failed_build_opens_problems_and_a_click_goes_to_the_line(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    open_four_lines(&fixture, cx);
    let output = "program.bas:3:7: error: expected `)`\n1 error\n";
    finish(
        &fixture,
        cx,
        vec![message("program.bas", 3, Severity::Error, "expected `)`")],
        output,
    );
    assert!(shown(&fixture, cx, "bottom-panel"));
    assert_eq!(fixture.label(cx, "bottom-panel"), "Problems");
    assert_eq!(fixture.label(cx, "status"), "Line 3: expected `)`");
    fixture.with(cx, |window, cx| window.click(("problem", 0usize), cx));
    assert_eq!(cursor_line(&fixture, cx), 3);
}

#[gpui_kit::test]
fn a_problem_in_a_header_that_is_gone_names_it_and_a_click_stays(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    open_four_lines(&fixture, cx);
    let before = cursor_line(&fixture, cx);
    let header = message("C:/libs/bad.h", 1, Severity::Error, "unknown type name");
    finish(
        &fixture,
        cx,
        vec![header],
        "C:/libs/bad.h:1:1: error: unknown type name\n",
    );
    assert_eq!(fixture.label(cx, "status"), "bad.h, line 1: unknown type name");
    fixture.with(cx, |window, cx| window.click(("problem", 0usize), cx));
    assert_eq!(
        cursor_line(&fixture, cx),
        before,
        "a line of a header is not a line of the program"
    );
    let status = fixture.label(cx, "status");
    assert!(status.contains("bad.h was not found"), "status: {status}");
}

#[gpui_kit::test]
fn a_clean_build_opens_no_panel(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    finish(&fixture, cx, Vec::new(), "");
    assert!(!shown(&fixture, cx, "bottom-panel"));
}

/// The text of the Output tab.
fn output_text(fixture: &Fixture, cx: &mut TestAppContext) -> String {
    cx.update(|cx| fixture.ide.read(cx).output_text(cx))
}

#[gpui_kit::test]
fn output_says_no_build_has_run_before_one(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.choose(cx, "View", "Output");
    fixture.with(cx, |window, _| assert!(window.find("output").visible()));
    let area = cx.update(|cx| fixture.ide.read(cx).output_area());
    let says = cx.update(|cx| area.read(cx).presentation().placeholder().to_string());
    assert_eq!(
        (output_text(&fixture, cx).as_str(), says.as_str()),
        ("", "No build has run yet.")
    );
}

#[gpui_kit::test]
fn output_holds_the_whole_build_and_does_not_open_by_itself(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let output = "program.bas:3:7: error: expected `)`\nclang: something else\n1 error\n";
    finish(
        &fixture,
        cx,
        vec![message("program.bas", 3, Severity::Error, "expected `)`")],
        output,
    );
    assert_eq!(
        fixture.label(cx, "bottom-panel"),
        "Problems",
        "Problems, not Output, opens"
    );
    fixture.with(cx, |window, cx| {
        window.within("bottom-tabs").within("tabs-inner").click(1usize, cx)
    });
    assert_eq!(fixture.label(cx, "bottom-panel"), "Output");
    let chosen = fixture.with(cx, |window, _| {
        let mut bar = window.within("bottom-tabs");
        let tabs = bar.within("tabs-inner");
        (tabs.find(0usize).selected(), tabs.find(1usize).selected())
    });
    assert_eq!(
        chosen,
        (Some(false), Some(true)),
        "the bar shows Output as the chosen tab"
    );
    assert_eq!(output_text(&fixture, cx), output);

    finish(&fixture, cx, Vec::new(), "built\n");
    assert_eq!(output_text(&fixture, cx), "built\n", "a new build replaces the text");
}

#[gpui_kit::test]
fn a_panel_opens_the_first_time_at_its_own_size(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.choose(cx, "View", "Output");
    fixture.choose(cx, "Help", "About");
    let height = fixture.with(cx, |window, _| window.find("bottom-panel").bounds().size.height);
    let width = fixture.with(cx, |window, _| window.find("help-panel").bounds().size.width);
    assert!((width - px(420.)).abs() <= px(1.), "Help opened {width:?} wide");
    assert!(
        (height - px(200.)).abs() <= px(1.),
        "the bottom panel opened {height:?} high"
    );
}
