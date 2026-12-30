//! The open files: a tab for each, with its own text, cursor and undo, and how they are opened, brought to the front
//! and closed (design D1 of `files-and-session`). Reading and writing them is in `saving.rs`.

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::input::{EditorState, InputEditsEvent, InputEvent, Position, RopeExt, TabSize};
use gpui_kit::*;

use super::debug_panels::Margin;
use super::path_line::Section;
use super::tools::QuickFixes;
use super::{FIRST_PROGRAM, Ide, Status};
use crate::files::{
    Declared, Encoding, Format, OnDisk, Stamp, Unopened, assumed, choose_encoding, decode, hash, is_basic, moved,
    name_of, read_to_open, same_path,
};
use crate::lsp_client::{file_uri, path_of};
use crate::menus::{CloseTab, NewProgram, NextTab, OpenProgram, OpenRecent, PreviousTab, ReopenTab, ScratchProgram};
use crate::places::Place;
use crate::providers::{CodeHover, Document, ServerColors, ServerProviders};
use crate::session::{CLOSED, Closed};
use crate::setup::CloseAnswer;

/// A change of the text that changed the file's format too, so that Undo and Redo change both together.
pub struct FormatStep {
    /// The text and the format before it.
    pub before: (SharedString, Format),
    /// The text and the format after it.
    pub after: (SharedString, Format),
}

/// Where a jump goes in its file, and the place it left, which Go Back returns to.
#[derive(Default)]
pub struct Jump {
    /// The line and the column, from 0; `None` leaves the cursor where it is.
    pub at: Option<(u32, u32)>,
    /// Whether the column is the server's, which counts UTF-16 units and not characters.
    pub utf_16: bool,
    /// The place left; `None` for a move that Go Back does not know, such as its own.
    pub from: Option<Place>,
    /// Whether the file is only looked at, with a click in the tree. The keys then stay there, and a file with no tab
    /// takes the reused one.
    pub look: bool,
    /// Whether the file was just made in the tree. It is new, as a program is that File, New made, and so UTF-8.
    pub made: bool,
}

impl Jump {
    /// A move to another tab, whose cursor stays, from the place `from`.
    pub(super) fn leaving(from: Place) -> Self {
        Self {
            from: Some(from),
            ..Self::default()
        }
    }
}

/// An open file.
pub struct Tab {
    /// Its number, which stays while tabs come and go.
    pub id: u64,
    /// Its text, cursor, scroll position and undo.
    pub editor: Entity<EditorState>,
    /// The file as the language server knows it. Plain text is not told to the server.
    pub document: Option<Rc<Document>>,
    /// The file. A program never saved lives in a file of its own in the temporary folder, so that the compiler and
    /// the server have a file to read.
    pub path: PathBuf,
    /// Whether `path` is a place the user chose.
    pub named: bool,
    /// How the text is written.
    pub format: Format,
    /// What QB64Rust says about the file's encoding, when it was asked. Plain text is taken for declared as UTF-8.
    pub declared: Option<Declared>,
    /// The text and the format of the file as last read or written.
    pub saved: (SharedString, Format),
    /// Whether the text is unsaved since the last session and `saved` is not what the file held, which could not be
    /// read at the start.
    pub saved_unknown: bool,
    /// The text as last seen, so that a change made by the IDE itself is not taken for the user's.
    pub seen: SharedString,
    /// The hash of the file's bytes as last read or written.
    pub disk: String,
    /// The file's stamp then.
    pub stamp: Option<Stamp>,
    /// Whether the file is no longer on disk.
    pub missing: bool,
    /// The bytes another program wrote while there are unsaved changes, until the user chooses.
    pub conflict: Option<Vec<u8>>,
    /// Whether it was made in the IDE and nothing chose its encoding yet, so it is UTF-8.
    pub fresh: bool,
    /// Whether the IDE made it by itself, at the start or when the last tab closed. An unchanged one gives way to the
    /// first file opened.
    pub started: bool,
    /// Whether it is the scratch program, which the IDE saves by itself.
    pub scratch: bool,
    /// Whether it is the tab that the next click in the tree reuses. It stays once the file is changed, saved or opened.
    pub looked: bool,
    /// Whether the line that declares UTF-8 was added. It is added once.
    pub declared_line: bool,
    /// The spans the IDE replaced with the server's edits, each with the cursor before: an Undo gives them back
    /// selected, and the next key would then replace them.
    pub replaced: Vec<(Range<usize>, usize)>,
    /// The line the user typed in last, from 0, while the cursor is in it. Kept only when lines are tidied.
    pub typed_line: Option<u32>,
    /// The lines typed in and left that are still to be tidied.
    pub untidy: Vec<u32>,
    /// How Expand Selection grew the selection: what it was and what it became, the last growth at the end.
    pub grown: Vec<(std::ops::Range<usize>, std::ops::Range<usize>)>,
    /// What the server last said about the file, which a quick fix is asked for with.
    pub diagnostics: Vec<lsp_types::Diagnostic>,
    /// The server's errors as you type, as lines for the status line; `None` before its first answer.
    pub errors: Option<Vec<String>>,
    /// Where its SUBs and FUNCTIONs are, as the server last said.
    pub sections: Vec<Section>,
    /// Whether the server has parsed it since it was asked for them.
    pub sections_stale: bool,
    /// The program that includes the file, as the server found it.
    pub program: Option<PathBuf>,
    /// The changes of the format that Undo can meet.
    pub steps: Vec<FormatStep>,
    /// The name of its unsaved text in the session.
    pub unsaved: Option<String>,
    /// Where it was scrolled to when the session was kept, until it is shown.
    pub scroll: Option<f64>,
    /// What is drawn beside its lines.
    pub margin: Rc<Margin>,
    _changes: [Subscription; 3],
}

impl Tab {
    /// Whether it holds what no file holds. A program never saved does unless it is empty or as the IDE started it.
    pub fn changed(&self) -> bool {
        if self.named {
            self.missing || self.edited()
        } else {
            !self.seen.is_empty() && !(self.started && self.seen == FIRST_PROGRAM)
        }
    }

    /// Whether the user changed the text or the format of a named file since it was read or written.
    pub fn edited(&self) -> bool {
        self.saved_unknown || self.seen != self.saved.0 || self.format != self.saved.1
    }

    /// Whether it is BASIC, and not plain text.
    pub fn is_basic(&self) -> bool {
        is_basic(&self.path)
    }

    /// Its name for the title, the toolbar and messages.
    pub fn name(&self) -> String {
        if self.scratch {
            "Scratch".into()
        } else if self.named {
            name_of(&self.path)
        } else {
            "Untitled".into()
        }
    }
}

/// The text and the format that a file opens with, and how its encoding is declared.
pub fn read_as(path: &Path, file: &OnDisk, declared: Option<Declared>) -> (Option<Declared>, String, Format) {
    let declared = declared.filter(|d| d.declared).or(assumed(path)).or(declared);
    let (text, format) = decode(&file.bytes, choose_encoding(&file.bytes, declared));
    (declared, text, format)
}

impl Ide {
    /// The tab in front.
    pub(super) fn tab(&self) -> &Tab {
        &self.tabs[self.front]
    }

    /// The index of the tab with this number, `None` when it was closed meanwhile.
    pub(super) fn index_of(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id == id)
    }

    /// The index of the tab that shows the file `path`.
    pub(super) fn tab_of(&self, path: &Path) -> Option<usize> {
        self.tabs.iter().position(|tab| same_path(&tab.path, path))
    }

    /// The titles of the tabs: each file's name, with its folder when two have one name.
    pub(super) fn tab_titles(&self) -> Vec<String> {
        let names: Vec<String> = self.tabs.iter().map(Tab::name).collect();
        let title = |(ix, name): (usize, &String)| {
            let twice = names.iter().filter(|other| other.eq_ignore_ascii_case(name)).count() > 1;
            match self.tabs[ix].path.parent().and_then(Path::file_name) {
                Some(folder) if twice && self.tabs[ix].named => format!("{name} ({})", folder.to_string_lossy()),
                _ => name.clone(),
            }
        };
        names.iter().enumerate().map(title).collect()
    }

    /// A tab that shows `text` as the file `path`, open on the server when it is BASIC. It counts as saved with that
    /// text.
    pub(super) fn make_tab(
        &mut self,
        path: PathBuf,
        named: bool,
        text: &str,
        format: Format,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Tab {
        let id = self.next_tab;
        self.next_tab += 1;
        self.numbered_tab(id, (path, named), text, format, window, cx)
    }

    /// [`Ide::make_tab`] with a number that is given.
    fn numbered_tab(
        &mut self,
        id: u64,
        (path, named): (PathBuf, bool),
        text: &str,
        format: Format,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Tab {
        let basic = is_basic(&path);
        if named {
            // Another program may have cut the file.
            self.breakpoints.clip(&path, text.split('\n').count());
        }
        let margin = Rc::new(Margin::default());
        let document = self.client.clone().filter(|_| basic).map(Document::new);
        let editor = cx.new(|cx| {
            let mut state = EditorState::new(window, cx)
                .language(if basic {
                    crate::highlight::LANGUAGE
                } else {
                    crate::highlight::PLAIN
                })
                .line_number(true)
                .folding(basic)
                .tab_size(TabSize {
                    tab_size: 4,
                    hard_tabs: false,
                })
                .soft_wrap(false)
                .default_value(text.to_string());
            if basic {
                state.set_highlighter_factory(crate::folding::highlighter(document.clone()), cx);
            }
            // It stays until the editor is dropped.
            state.create_line_decorations_collection(margin.clone(), cx);
            state
        });
        let changes = cx.subscribe_in(
            &editor,
            window,
            move |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let before = this
                        .index_of(id)
                        .map(|ix| this.tabs[ix].seen.clone())
                        .unwrap_or_default();
                    if this.text_changed(id, window, cx) {
                        this.typed(id, &before, cx);
                        this.hint_after_typing(id, &before, cx);
                    }
                }
                InputEvent::PressEnter { secondary: false, .. } => this.enter_pressed(id, window, cx),
                InputEvent::Blur => this.close_hint(cx),
                _ => {}
            },
        );
        // It comes before the event above, for one change.
        let edits = cx.subscribe(&editor, move |this, _, event: &InputEditsEvent, cx| {
            this.edits_made(id, event, cx)
        });
        let moves = cx.observe_in(&editor, window, move |this, _, window, cx| {
            this.hint_follows(id, cx);
            this.cursor_moved(id, window, cx);
            // The path above the code and the status line say where the cursor is.
            cx.notify();
        });
        if basic {
            // Also without a server, for the values of a stopped program.
            let hover = CodeHover {
                document: document.clone(),
                stopped: self.stopped.clone(),
            };
            editor.update(cx, |state, _| state.lsp_mut().hover_provider = Some(Rc::new(hover)));
        }
        if let Some(document) = &document {
            document.open(file_uri(&path), format.encoding, text);
            self.connect(id, &editor, document, cx);
        }
        let seen = editor.read(cx).value();
        let scratch = same_path(&path, &self.setup.scratch_path());
        Tab {
            id,
            editor,
            document,
            declared: assumed(&path),
            path,
            named,
            format,
            saved: (seen.clone(), format),
            saved_unknown: false,
            seen,
            disk: String::new(),
            stamp: None,
            missing: false,
            conflict: None,
            fresh: false,
            started: false,
            scratch,
            looked: false,
            declared_line: false,
            replaced: Vec::new(),
            typed_line: None,
            untidy: Vec::new(),
            grown: Vec::new(),
            diagnostics: Vec::new(),
            errors: None,
            sections: Vec::new(),
            sections_stale: false,
            program: None,
            steps: Vec::new(),
            unsaved: None,
            scroll: None,
            margin,
            _changes: [changes, edits, moves],
        }
    }

    /// Gives a tab whose file has got another kind by Save As a new editor, with the same text, selection and scroll
    /// position. Its Undo starts anew.
    pub(super) fn change_kind(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let tab = &self.tabs[ix];
        let (id, path, text, format) = (tab.id, tab.path.clone(), tab.seen.clone(), tab.format);
        let (selected, scroll) = {
            let state = tab.editor.read(cx);
            (state.selected_range(), state.scroll_y_f64())
        };
        if !is_basic(&path) {
            self.breakpoints.clip(&path, 0);
            self.breakpoints_changed(&path, window, cx);
        }
        let new = self.numbered_tab(id, (path, true), &text, format, window, cx);
        new.editor
            .update(cx, |state, cx| state.set_selected_range(selected, cx));
        let new = Tab {
            looked: self.tabs[ix].looked,
            unsaved: self.tabs[ix].unsaved.take(),
            scroll: Some(scroll),
            ..new
        };
        let old = std::mem::replace(&mut self.tabs[ix], new);
        if let Some(document) = old.document {
            document.close();
        }
        if ix == self.front {
            self.bring_to_front(ix, window, cx);
        }
    }

    /// Gives the editor of the tab `id` its completion, definitions and quick fixes from the server. A definition is
    /// opened by the window, since it may be in another file.
    fn connect(&self, id: u64, editor: &Entity<EditorState>, document: &Rc<Document>, cx: &mut Context<Self>) {
        let ide = cx.weak_entity();
        let providers = Rc::new(ServerProviders {
            document: document.clone(),
            snippets: self.snippets.clone(),
        });
        editor.update(cx, |state, cx| {
            let lsp = state.lsp_mut();
            lsp.completion_provider = Some(providers.clone());

            lsp.definition_provider = Some(providers);
            // An older server gives no colors.
            if !document.client().token_types.is_empty() {
                let document = document.clone();
                lsp.semantic_tokens_provider = Some(Rc::new(ServerColors { document }));
            }
            lsp.code_action_providers = vec![Rc::new(QuickFixes { ide: ide.clone(), id })];
            lsp.show_document = Some(Rc::new(move |params, window, cx| {
                let Some(path) = path_of(params.uri.as_str()) else {
                    return false;
                };
                let at = params.selection.map_or((0, 0), |s| (s.start.line, s.start.character));
                let ide = ide.clone();
                // The editor is being updated here, and going to the place updates it again.
                window.defer(cx, move |window, cx| {
                    let _ = ide.update(cx, |ide, cx| ide.go_to_found(path, at, window, cx));
                });
                true
            }));
            cx.notify();
        });
    }

    /// A new program with `text`, in a file of its own in the temporary folder. It is UTF-8 (design D8a).
    pub(super) fn new_tab(&mut self, text: &str, started: bool, window: &mut Window, cx: &mut Context<Self>) -> Tab {
        let path = self.setup.untitled_path();
        // The file keeps the name for this program; Run writes the text to it.
        let _ = std::fs::write(&path, text);
        let format = Format {
            encoding: Encoding::Utf8,
            ..Format::default()
        };
        let tab = self.make_tab(path, false, text, format, window, cx);
        Tab {
            fresh: true,
            started,
            ..tab
        }
    }

    /// A tab that shows the file `path`, as it was read.
    pub(super) fn file_tab(
        &mut self,
        path: PathBuf,
        file: &OnDisk,
        declared: Option<Declared>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Tab {
        let (declared, text, format) = read_as(&path, file, declared);
        let tab = self.make_tab(path, true, &text, format, window, cx);
        Tab {
            declared,
            disk: hash(&file.bytes),
            stamp: file.stamp,
            ..tab
        }
    }

    /// Where the cursor is.
    pub(super) fn here(&self, cx: &App) -> Place {
        let tab = self.tab();
        let position = tab.editor.read(cx).cursor_position();
        Place {
            path: tab.path.clone(),
            line: position.line,
            column: position.character,
        }
    }

    /// Brings a tab to the front, gives it the keys, and makes the status line about it.
    pub(super) fn bring_to_front(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.put_in_front(ix, cx);
        self.give_keys(self.tab().editor.focus_handle(cx), window, cx);
    }

    /// Brings a tab to the front, and makes the status line about it. The keys stay where they are.
    fn put_in_front(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.front = ix;
        self.go_to_line = None;
        self.rename = None;
        self.arguments = None;
        self.close_hint(cx);
        self.stop_filling(cx);
        self.order_subs();
        self.tab_scroll.scroll_to_item(ix);
        if let Some(scroll) = self.tabs[ix].scroll.take() {
            let editor = self.tabs[ix].editor.clone();
            editor.update(cx, |state, cx| state.set_scroll_y_f64(scroll, cx));
        }
        if !matches!(
            self.status,
            Status::Building | Status::Running(_) | Status::Undebugged(..) | Status::Stopped(_)
        ) {
            self.status = self.live_status();
        }
        self.show_versions(cx);
        self.ask_sections(cx);
        self.keep_soon(cx);
        cx.notify();
    }

    /// Puts the cursor of the tab in front at a line and a column, both from 0.
    pub(super) fn put_cursor(&mut self, (line, column): (u32, u32), window: &mut Window, cx: &mut Context<Self>) {
        self.tab().editor.clone().update(cx, |state, cx| {
            let last = u32::try_from(state.text().lines_len().saturating_sub(1)).unwrap_or(u32::MAX);
            state.set_cursor_position(Position::new(line.min(last), column), window, cx);
        });
    }

    /// Goes to a file, at a line and a column when they are given, and remembers the place left for Go Back.
    pub(super) fn go_to_file(
        &mut self,
        path: PathBuf,
        at: Option<(u32, u32)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let jump = Jump {
            at,
            ..Jump::leaving(self.here(cx))
        };
        self.open_file(path, jump, window, cx);
    }

    /// Shows a file in the reused tab, unless it has one, and leaves the keys where they are: a click in the tree.
    pub(super) fn look_at_file(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let jump = Jump {
            look: true,
            ..Jump::leaving(self.here(cx))
        };
        self.open_file(path, jump, window, cx);
    }

    /// The tab `id` stays: the next click in the tree takes another one.
    pub(super) fn keep_tab(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(ix) = self.index_of(id).filter(|ix| self.tabs[*ix].looked) {
            self.tabs[ix].looked = false;
            self.keep_soon(cx);
            cx.notify();
        }
    }

    /// Goes to a place the language server gave, as [`Ide::go_to_file`] does.
    pub(super) fn go_to_found(&mut self, path: PathBuf, at: (u32, u32), window: &mut Window, cx: &mut Context<Self>) {
        let jump = Jump {
            at: Some(at),
            utf_16: true,
            ..Jump::leaving(self.here(cx))
        };
        self.open_file(path, jump, window, cx);
    }

    /// [`Ide::go_to_found`] for the window's tests.
    #[cfg(test)]
    pub(crate) fn go_to_definition_for_test(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_found(path, (0, 0), window, cx);
    }

    /// Shows the file `path`: its tab when it is open, else a new one. A file that cannot be read changes nothing but
    /// the status line.
    pub(super) fn open_file(&mut self, path: PathBuf, jump: Jump, window: &mut Window, cx: &mut Context<Self>) {
        self.opening_file(path, jump, window, cx).detach();
    }

    /// [`Ide::open_file`], as a task that ends when the file is shown.
    fn opening_file(&mut self, path: PathBuf, jump: Jump, window: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        if let Some(ix) = self.tab_of(&path) {
            // A file that is opened stays. Go Back and a move within the file in front open nothing.
            let moves = jump.from.is_none() || (ix == self.front && jump.at.is_some());
            if !jump.look && !moves {
                self.keep_tab(self.tabs[ix].id, cx);
            }
            self.arrive(ix, jump, window, cx);
            return Task::ready(());
        }
        let file = match read_to_open(&path) {
            Ok(file) => file,
            Err(why) => {
                if matches!(why, Unopened::Missing) {
                    self.forget(&path);
                }
                self.say(Status::Problem(why.says(&path)), cx);
                return Task::ready(());
            }
        };
        let Some(declared) = self.ask_declared(&path, cx) else {
            self.show_file(path, &file, None, jump, window, cx);
            return Task::ready(());
        };
        cx.spawn_in(window, async move |this, cx| {
            let declared = declared.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.show_file(path, &file, declared, jump, window, cx);
            });
        })
    }

    /// Opens the files the IDE was started with, then those that other IDEs hand to this one, as they come.
    pub(super) fn open_what_windows_hands_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let named = std::mem::take(&mut self.setup.files);
        let requests = self.setup.requests.take();
        self._tasks.push(cx.spawn_in(window, async move |this, cx| {
            // What the start has to say, such as a file of the session that is gone, is still said after it.
            let at_start = this.update(cx, |this, _| match &this.status {
                Status::Problem(problem) => vec![problem.clone()],
                _ => Vec::new(),
            });
            Self::open_each(&this, named, at_start.unwrap_or_default(), cx).await;
            let Some(requests) = requests else { return };
            while let Ok(files) = requests.recv().await {
                Self::open_each(&this, files, Vec::new(), cx).await;
                let shown = this.update_in(cx, |_, window, cx| {
                    cx.activate(true);
                    window.activate_window();
                });
                if shown.is_err() {
                    break;
                }
            }
        }));
    }

    /// Opens files one after the other, so that the last one is in front, and then says `problems` and those of the
    /// files.
    async fn open_each(
        this: &WeakEntity<Self>,
        files: Vec<PathBuf>,
        mut problems: Vec<String>,
        cx: &mut AsyncWindowContext,
    ) {
        if files.is_empty() {
            return;
        }
        for path in files {
            let opening = this.update_in(cx, |this, window, cx| {
                let jump = Jump::leaving(this.here(cx));
                this.opening_file(path.clone(), jump, window, cx)
            });
            let Ok(opening) = opening else { return };
            opening.await;
            let _ = this.update(cx, |this, _| match &this.status {
                Status::Problem(problem) if this.tab_of(&path).is_none() => problems.push(problem.clone()),
                _ => {}
            });
        }
        if !problems.is_empty() {
            let _ = this.update(cx, |this, cx| this.say(Status::Problem(problems.join(". ")), cx));
        }
    }

    /// Shows a file that was read, unless it was opened again while the server was asked.
    fn show_file(
        &mut self,
        path: PathBuf,
        file: &OnDisk,
        declared: Option<Declared>,
        jump: Jump,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.remember_recent(&path);
        let ix = match self.tab_of(&path) {
            Some(ix) => {
                // The first click of a double-click has shown it meanwhile.
                if !jump.look && jump.from.is_some() {
                    self.keep_tab(self.tabs[ix].id, cx);
                }
                ix
            }
            None => {
                let mut tab = self.file_tab(path, file, declared, window, cx);
                tab.looked = jump.look;
                if jump.made && !declared.is_some_and(|declared| declared.declared) {
                    tab.fresh = true;
                    tab.format.encoding = Encoding::Utf8;
                    tab.saved.1 = tab.format;
                    if let Some(document) = &tab.document {
                        document.set_encoding(Encoding::Utf8);
                    }
                }
                self.add_tab(tab)
            }
        };
        self.arrive(ix, jump, window, cx);
    }

    /// Adds a tab at the end, or in the place of the program the IDE started with when that was never changed. One for a
    /// file that is looked at takes the place of the one looked at before, which is not among the closed ones: Go Back
    /// returns to it. Gives the new tab's index.
    pub(super) fn add_tab(&mut self, tab: Tab) -> usize {
        let unused = |tab: &Tab| tab.started && !tab.named && !tab.changed();
        let reused = |old: &Tab| tab.looked && old.looked && !old.changed();
        let place = self.tabs.iter().position(reused);
        if tab.looked {
            // There is one at most.
            self.tabs.iter_mut().for_each(|tab| tab.looked = false);
        }
        match place.or_else(|| self.tabs.iter().position(unused)) {
            Some(ix) => {
                let old = std::mem::replace(&mut self.tabs[ix], tab);
                if !old.named {
                    self.places.gone(&old.path);
                    self.breakpoints.forget(&old.path);
                }
                if let Some(document) = old.document {
                    document.close();
                }
                ix
            }
            None => {
                self.tabs.push(tab);
                self.tabs.len() - 1
            }
        }
    }

    /// Ends a jump: the tab comes to the front, the cursor goes to its place, and both places are remembered.
    pub(super) fn arrive(&mut self, ix: usize, jump: Jump, window: &mut Window, cx: &mut Context<Self>) {
        if jump.at.is_some() {
            // The scroll position of the last session counts more than the place to go to.
            self.tabs[ix].scroll = None;
        }
        if jump.look {
            self.put_in_front(ix, cx);
        } else {
            self.bring_to_front(ix, window, cx);
        }
        if let Some((line, mut column)) = jump.at {
            if jump.utf_16 {
                let text = self.tab().editor.read(cx).value();
                column = crate::edits::character_column(&text, Position::new(line, column));
            }
            self.put_cursor((line, column), window, cx);
        }
        // The program jumped from may be the untouched first one, whose place this tab has taken. A file whose tab was
        // reused is opened again by Go Back.
        let there =
            |from: &Place| self.tab_of(&from.path).is_some() || !from.path.starts_with(&self.setup.untitled_folder);
        if let Some(from) = jump.from.filter(there) {
            let to = self.here(cx);
            self.places.jump(from, to);
        }
    }

    /// Goes to another tab, as a click on it does.
    pub(super) fn go_to_tab(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix == self.front {
            // The keys may be in the tree.
            self.give_keys(self.tab().editor.focus_handle(cx), window, cx);
        } else if ix < self.tabs.len() {
            let from = self.here(cx);
            self.arrive(ix, Jump::leaving(from), window, cx);
        }
    }

    /// Ctrl+Tab: the next tab, the first after the last.
    pub(super) fn next_tab(&mut self, _: &NextTab, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_tab((self.front + 1) % self.tabs.len(), window, cx);
    }

    /// Ctrl+Shift+Tab: the tab before, the last before the first.
    pub(super) fn previous_tab(&mut self, _: &PreviousTab, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_tab((self.front + self.tabs.len() - 1) % self.tabs.len(), window, cx);
    }

    /// Ctrl+N: a new, empty program in a tab of its own.
    pub(super) fn new_program(&mut self, _: &NewProgram, window: &mut Window, cx: &mut Context<Self>) {
        let from = self.here(cx);
        let tab = self.new_tab("", false, window, cx);
        let ix = self.add_tab(tab);
        self.arrive(ix, Jump::leaving(from), window, cx);
    }

    /// File, Scratch Program: shows the one program that is always there for trying things out. The IDE saves it by
    /// itself, so it never asks for a name.
    pub(super) fn scratch_program(&mut self, _: &ScratchProgram, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.setup.scratch_path();
        if !path.exists()
            && let Err(error) = crate::files::write_whole(&path, b"")
        {
            self.say(
                Status::Problem(format!("The scratch program could not be made: {error}")),
                cx,
            );
            return;
        }
        self.go_to_file(path.clone(), None, window, cx);
        // The IDE made it, so it is UTF-8 like every new program, until its text says otherwise.
        if let Some(tab) = self
            .tab_of(&path)
            .map(|ix| &mut self.tabs[ix])
            .filter(|tab| tab.seen.is_empty())
        {
            tab.fresh = true;
            tab.format.encoding = crate::files::Encoding::Utf8;
            tab.saved.1 = tab.format;
            if let Some(document) = &tab.document {
                document.set_encoding(tab.format.encoding);
            }
        }
    }

    /// Ctrl+O: asks for a file and shows it.
    pub(super) fn open_program(&mut self, _: &OpenProgram, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = self.setup.dialogs.open_path(cx);
        cx.spawn_in(window, async move |this, cx| {
            let path = match chosen.await {
                Ok(Some(path)) => path,
                Ok(None) => return,
                Err(error) => {
                    let _ = this.update(cx, |this, cx| this.dialog_failed(&error, cx));
                    return;
                }
            };
            let _ = this.update_in(cx, |this, window, cx| this.go_to_file(path, None, window, cx));
        })
        .detach();
    }

    /// File, Open Recent.
    pub(super) fn open_recent(&mut self, recent: &OpenRecent, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_file(recent.path.clone(), None, window, cx);
    }

    /// Puts a file first in the recent ones.
    pub(super) fn remember_recent(&mut self, path: &Path) {
        if same_path(path, &self.setup.scratch_path()) {
            return;
        }
        self.recent.add(path);
        self.recent_files = self.recent.list();
    }

    /// Takes a file that is gone off the recent ones, or the files of a folder.
    pub(super) fn forget(&mut self, path: &Path) {
        if self
            .recent_files
            .iter()
            .any(|recent| moved(recent, path, path).is_some())
        {
            self.recent.remove(path);
            self.recent_files = self.recent.list();
        }
    }

    /// Ctrl+W: closes the tab in front.
    pub(super) fn close_front(&mut self, _: &CloseTab, window: &mut Window, cx: &mut Context<Self>) {
        self.close_tab(self.tab().id, window, cx);
    }

    /// Closes a tab, and asks first what to do with its unsaved changes (design D14a).
    pub(super) fn close_tab(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.index_of(id) else { return };
        self.keep_scratch(ix, cx);
        if !self.tabs[ix].changed() {
            self.remove_tab(id, window, cx);
            return;
        }
        if ix != self.front {
            self.bring_to_front(ix, window, cx);
        }
        let dialogs = self.setup.dialogs.clone();
        let answer = dialogs.close_tab(&self.tabs[ix].name(), window, cx);
        cx.spawn_in(window, async move |this, cx| {
            let close = match answer.await {
                CloseAnswer::Save => match this.update_in(cx, |this, window, cx| this.save_tab(id, window, cx)) {
                    Ok(saved) => saved.await,
                    Err(_) => false,
                },
                CloseAnswer::DontSave => true,
                CloseAnswer::Cancel => false,
            };
            if close {
                let _ = this.update_in(cx, |this, window, cx| this.remove_tab(id, window, cx));
            }
        })
        .detach();
    }

    /// Removes a tab. The last one leaves a new, empty program.
    pub(super) fn remove_tab(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.index_of(id) else { return };
        if self.tabs.len() == 1 {
            let empty = self.new_tab("", true, window, cx);
            self.tabs.push(empty);
        }
        let tab = self.tabs.remove(ix);
        // The changes that were not saved are gone, and the breakpoints are on the lines of the file again.
        self.breakpoints.text_changed(&tab.path, &tab.seen, &tab.saved.0);
        self.closed_texts.clear();
        if tab.named {
            let position = tab.editor.read(cx).cursor_position();
            self.closed.retain(|closed| !same_path(&closed.path, &tab.path));
            self.closed.push(Closed {
                path: tab.path,
                line: position.line,
                column: position.character,
            });
            let over = self.closed.len().saturating_sub(CLOSED);
            self.closed.drain(..over);
        } else {
            self.places.gone(&tab.path);
            self.breakpoints.forget(&tab.path);
        }
        if let Some(document) = tab.document {
            document.close();
        }
        let front = if self.front > ix { self.front - 1 } else { self.front };
        self.bring_to_front(front.min(self.tabs.len() - 1), window, cx);
        self.subs_may_have_changed(cx);
    }

    /// Ctrl+Shift+T: opens the file of the last closed tab again, at its cursor.
    pub(super) fn reopen_tab(&mut self, _: &ReopenTab, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(closed) = self.closed.pop() {
            self.go_to_file(closed.path, Some((closed.line, closed.column)), window, cx);
        }
    }
}
