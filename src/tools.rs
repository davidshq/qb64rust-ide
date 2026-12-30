//! The tools that rest on the language server: the SUBs list, rename, all uses of a name, format, quick fixes and the
//! parameter hint (OpenSpec change `code-tools`). The server works everything out; this file asks, shows the answer, and
//! puts the server's edits into the open files.

use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::input::{CodeActionProvider, EditorState, InputEvent, InputState};
use gpui_kit::*;
use lsp_types::{CodeAction, Location, ParameterLabel, SignatureHelp, SymbolInformation, SymbolKind, TextEdit};
use serde_json::{Value, json};

use super::find_files::{Results, Row};
use super::tabs::read_as;
use super::{Ide, LeftTab, Panel, Status, no_compiler};
use crate::edits::{self, Applied};
use crate::files::{Declared, OnDisk, Unopened, assumed, choose_encoding, decode, name_of, read_to_open, same_path};
use crate::lsp_client::path_of;
use crate::menus::{CloseRename, FindUses, FormatFile, ParameterHint, Rename, ShowSubs};
use crate::providers::{Document, answer};

/// How long after a file's diagnostics the SUBs are asked for: a parse sends them for each file of the program.
const PARSE_PAUSE: Duration = Duration::from_millis(100);

/// A SUB or FUNCTION of the list.
pub struct Sub {
    /// `SUB` or `FUNCTION`, and its name.
    pub label: String,
    /// Its name in lower case, which the box finds it by.
    name: String,
    /// Its file.
    pub path: PathBuf,
    /// The line of its name, from 0.
    pub line: u32,
    /// The column of its name, from 0.
    pub column: u32,
}

/// A row of the SUBs list.
pub enum SubRow {
    /// The name of the file that the rows after it are in.
    File(String),
    /// A SUB or FUNCTION.
    Sub(Rc<Sub>),
}

/// A file that is not open, read to be opened.
pub struct ClosedFile {
    /// The file.
    pub path: PathBuf,
    /// What it held when it was read.
    pub file: OnDisk,
    /// How its encoding is declared.
    pub declared: Option<Declared>,
}

impl ClosedFile {
    /// The text it opens with.
    pub fn text(&self) -> String {
        read_as(&self.path, &self.file, self.declared).1
    }

    /// The text it would open with if nothing declared its encoding.
    pub fn undeclared_text(&self) -> String {
        read_as(&self.path, &self.file, None).1
    }
}

/// The question for a new name, above the code.
pub struct RenameQuestion {
    /// The box the name is typed in.
    pub input: Entity<InputState>,
    /// The name it has now.
    pub old: String,
    /// Why the last name was refused.
    pub refused: Option<String>,
    /// The tab, its text when the question was asked, and the byte of the name in it.
    at: (u64, SharedString, usize),
    /// The rename under way.
    working: Option<Task<()>>,
    _enter: Subscription,
}

/// One form of a call.
pub struct Form {
    /// The whole form, such as `SUB greet (who$, times)`.
    pub label: String,
    /// The bytes of the argument that is being typed.
    pub argument: Option<Range<usize>>,
}

/// The parameter hint: the forms of the call the cursor is in.
pub struct Hint {
    /// The forms, one per line.
    pub forms: Vec<Form>,
    /// The cursor it is for.
    at: usize,
}

impl Hint {
    /// Reads the server's answer; `None` when it knows no form.
    fn read(help: &SignatureHelp, at: usize) -> Option<Self> {
        let active = help.active_signature.unwrap_or(0) as usize;
        let form = |(ix, signature): (usize, &lsp_types::SignatureInformation)| {
            let argument = signature.active_parameter.or(help.active_parameter).unwrap_or(0) as usize;
            let parameter = signature.parameters.as_ref().and_then(|all| all.get(argument));
            let argument = parameter
                .filter(|_| ix == active)
                .and_then(|p| argument_in(&signature.label, &p.label));
            Form {
                label: signature.label.clone(),
                argument,
            }
        };
        let forms: Vec<Form> = help.signatures.iter().enumerate().map(form).collect();
        (!forms.is_empty()).then_some(Self { forms, at })
    }

    /// What a screen reader says: the forms, and the argument being typed.
    pub fn says(&self) -> String {
        let forms: Vec<&str> = self.forms.iter().map(|form| form.label.as_str()).collect();
        let argument = self
            .forms
            .iter()
            .find_map(|form| Some(&form.label[form.argument.clone()?]));
        match argument {
            Some(argument) => format!("{}; now {argument}", forms.join(" or ")),
            None => forms.join(" or "),
        }
    }
}

/// The bytes of a parameter in its form. The server counts them in UTF-16 units.
fn argument_in(form: &str, label: &ParameterLabel) -> Option<Range<usize>> {
    match label {
        ParameterLabel::Simple(name) => form.find(name).map(|start| start..start + name.len()),
        ParameterLabel::LabelOffsets([start, end]) => {
            let byte = |units: u32| edits::offset_of(form, lsp_types::Position::new(0, units));
            Some(byte(*start)..byte(*end)).filter(|range| range.start < range.end)
        }
    }
}

/// The files that an edit of the server changes.
pub type Changes = Vec<(PathBuf, Vec<TextEdit>)>;

/// The text of each open file when the server was asked.
pub type Texts = Vec<(u64, SharedString)>;

/// Reads a `WorkspaceEdit`, whose files the server gives in no order.
pub fn changes_of(edit: &Value) -> Result<Changes, String> {
    let files = edit.get("changes").and_then(Value::as_object);
    let mut changes = Vec::new();
    for (uri, edits) in files.into_iter().flatten() {
        let path = path_of(uri).ok_or_else(|| format!("{uri} is not a file"))?;
        let edits = serde_json::from_value(edits.clone()).map_err(|e| e.to_string())?;
        changes.push((path, edits));
    }
    changes.sort_by(|(a, _), (b, _)| a.cmp(b));
    Ok(changes)
}

/// `1 place`, `2 places`.
pub fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

impl Ide {
    /// Whether the file in front is BASIC. For plain text the status line says that it is not.
    pub(super) fn basic_in_front(&mut self, cx: &mut Context<Self>) -> bool {
        let basic = self.tab().is_basic();
        if !basic {
            let says = format!("{} is not BASIC", self.tab().name());
            self.say(Status::Note(says), cx);
        }
        basic
    }

    /// The server's document of the file in front. For plain text, and without a server, the status line says why there
    /// is none.
    pub(super) fn asked_document(&mut self, cx: &mut Context<Self>) -> Option<Rc<Document>> {
        if !self.basic_in_front(cx) {
            return None;
        }
        let document = self.tab().document.clone();
        if document.is_none() {
            let why = if self.setup.compiler.is_none() {
                no_compiler()
            } else {
                Status::Problem("This needs QB64Rust's language server, which is not running".into())
            };
            self.say(why, cx);
        }
        document
    }

    /// Takes in what was typed in every open file, and gives the texts.
    pub(super) fn texts(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Texts {
        let ids: Vec<u64> = self.tabs.iter().map(|tab| tab.id).collect();
        for id in ids {
            self.text_changed(id, window, cx);
        }
        self.tabs.iter().map(|tab| (tab.id, tab.seen.clone())).collect()
    }

    /// Whether a file that is still open has another text than in `before`.
    fn changed_since(&mut self, before: &Texts, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let now = self.texts(window, cx);
        let changed = |(id, text): &(u64, SharedString)| now.iter().any(|(tab, new)| tab == id && new != text);
        before.iter().any(changed)
    }

    /// `window/showMessage`: what the server has to say beside its answers, such as why a program was not formatted.
    pub(super) fn server_says(&mut self, params: &Value, cx: &mut Context<Self>) {
        let Some(message) = params.get("message").and_then(Value::as_str) else {
            return;
        };
        // Tidying was not asked for by a command, so why it was refused is not said.
        if self.tidying.is_some() {
            self.tidy_refused = true;
            return;
        }
        self.server_said = Some(message.to_string());
        let error = params.get("type").and_then(Value::as_i64) == Some(1);
        let status = if error { Status::Problem } else { Status::Note };
        self.say(status(message.to_string()), cx);
    }

    /// Says what a command did, with what the server said about it.
    pub(super) fn say_done(&mut self, done: String, cx: &mut Context<Self>) {
        let line = match self.server_said.take() {
            Some(more) => format!("{done}. {more}"),
            None => done,
        };
        self.say(Status::Note(line), cx);
    }

    // The SUBs list.

    /// Ctrl+Shift+O: opens the Outline below the tree, which is the SUBs list, with the keys in its box.
    pub(super) fn show_subs(&mut self, _: &ShowSubs, window: &mut Window, cx: &mut Context<Self>) {
        self.outline_open = true;
        if !self.is_open(Panel::Left) || self.left_tab != LeftTab::Files {
            self.open_left(LeftTab::Files, cx);
        } else {
            self.ask_subs_now(cx);
        }
        self.keep_soon(cx);
        self.sub_filter.update(cx, |state, cx| state.set_value("", window, cx));
        self.give_keys(self.sub_filter.focus_handle(cx), window, cx);
        cx.notify();
    }

    /// Asks for the SUBs, which the list shows when they come.
    pub(super) fn ask_subs_now(&mut self, cx: &mut Context<Self>) {
        self.ask_subs(Duration::ZERO, cx);
    }

    /// Asks for the SUBs again, soon, while their list is shown.
    pub(super) fn subs_may_have_changed(&mut self, cx: &mut Context<Self>) {
        self.ask_subs(PARSE_PAUSE, cx);
    }

    /// Asks the server for the SUBs after a pause, in place of a question that waits. A failed answer leaves the list.
    fn ask_subs(&mut self, pause: Duration, cx: &mut Context<Self>) {
        let shown = self.left_open && self.left_tab == LeftTab::Files && self.outline_open;
        let Some(client) = self.client.clone().filter(|_| shown) else {
            return;
        };
        let timer = cx.background_executor().timer(pause);
        self.asking_subs = Some(cx.spawn(async move |this, cx| {
            if !pause.is_zero() {
                timer.await;
            }
            let asked = client.request("workspace/symbol", json!({ "query": "" }));
            let Ok(found) = answer::<Option<Vec<SymbolInformation>>>(asked).await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.subs = found.unwrap_or_default().iter().filter_map(sub_of).collect();
                this.order_subs();
                cx.notify();
            });
        }));
    }

    /// Puts the SUBs in the order of the list: the program in front first, its main file before its others.
    pub(super) fn order_subs(&mut self) {
        let program_of = |ix: usize| self.tabs[ix].program.as_deref().unwrap_or(&self.tabs[ix].path);
        let Some(main) = (self.front < self.tabs.len()).then(|| program_of(self.front).to_path_buf()) else {
            return;
        };
        let mut ranks: HashMap<PathBuf, u8> = HashMap::new();
        for sub in &self.subs {
            if !ranks.contains_key(&sub.path) {
                let mine = |ix: usize| same_path(program_of(ix), &main);
                let rank = if same_path(&sub.path, &main) {
                    0
                } else if self.tab_of(&sub.path).is_some_and(mine) {
                    1
                } else {
                    2
                };
                ranks.insert(sub.path.clone(), rank);
            }
        }
        self.subs.sort_by_cached_key(|sub| {
            let name = name_of(&sub.path).to_lowercase();
            (ranks[&sub.path], name, sub.path.clone(), sub.line, sub.column)
        });
    }

    /// The rows of the SUBs list: those whose name contains what is typed in its box, each file's under its name.
    pub(super) fn sub_rows(&self, cx: &App) -> Rc<Vec<SubRow>> {
        let typed = self.sub_filter.read(cx).value().trim().to_lowercase();
        let mut rows = Vec::new();
        let mut file: Option<&Path> = None;
        for sub in self.subs.iter().filter(|sub| sub.name.contains(&typed)) {
            if file != Some(&sub.path) {
                file = Some(&sub.path);
                let name = self.tab_of(&sub.path).map(|ix| self.tabs[ix].name());
                rows.push(SubRow::File(name.unwrap_or_else(|| name_of(&sub.path))));
            }
            rows.push(SubRow::Sub(sub.clone()));
        }
        Rc::new(rows)
    }

    /// Enter in the box of the SUBs list: goes to the first one shown.
    pub(super) fn go_to_first_sub(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.sub_rows(cx);
        let first = rows.iter().find_map(|row| match row {
            SubRow::Sub(sub) => Some(sub.clone()),
            SubRow::File(_) => None,
        });
        if let Some(sub) = first {
            self.go_to_found(sub.path.clone(), (sub.line, sub.column), window, cx);
        }
    }

    // All uses.

    /// Shift+F12: lists every use of the name under the cursor in the Search view.
    pub(super) fn find_uses(&mut self, _: &FindUses, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document) = self.asked_document(cx) else {
            return;
        };
        let before = self.texts(window, cx);
        let lists = self.find.asked;
        let (text, offset) = self.cursor_text(cx);
        let word = word_at(&text, offset);
        let more = json!({ "context": { "includeDeclaration": true } });
        let asked = document.ask_at("textDocument/references", &text, offset, more);
        cx.spawn_in(window, async move |this, cx| {
            let found = answer::<Option<Vec<Location>>>(asked).await;
            let _ = this.update_in(cx, |this, window, cx| match found {
                Err(error) => this.say(Status::Problem(format!("The uses were not found: {error}")), cx),
                Ok(found) => match found.filter(|found| !found.is_empty()) {
                    Some(_) if this.changed_since(&before, window, cx) => {
                        let why = "The uses were not listed: the code was changed meanwhile; try again";
                        this.say(Status::Problem(why.into()), cx);
                    }
                    // A list that was asked for later is not replaced by this one.
                    Some(_) if this.find.asked != lists => {}
                    Some(found) => this.show_uses(&word, &found, cx),
                    None if word.is_empty() => this.say(Status::Note("There is no name at the cursor".into()), cx),
                    None => this.say(Status::Note(format!("No uses of {word} were found")), cx),
                },
            });
        })
        .detach();
    }

    /// Shows the uses of `word`, each with the text of its line.
    fn show_uses(&mut self, word: &str, found: &[Location], cx: &mut Context<Self>) {
        let mut texts: HashMap<PathBuf, String> = HashMap::new();
        let mut rows = Vec::new();
        for location in found {
            let Some(path) = path_of(location.uri.as_str()) else {
                continue;
            };
            let text = texts.entry(path.clone()).or_insert_with(|| self.text_of(&path));
            let start = location.range.start;
            let line = text.lines().nth(start.line as usize).unwrap_or("").trim();
            let name = self
                .tab_of(&path)
                .map_or_else(|| name_of(&path), |ix| self.tabs[ix].name());
            rows.push(Row {
                name,
                marks: Vec::new(),
                text: line.to_string(),
                path,
                line: start.line,
                column: start.character,
            });
        }
        self.find.ask();
        self.find.results = Some(Results {
            title: format!("{word}: {} in {}", count(rows.len(), "use"), count(texts.len(), "file")),
            rows: Rc::new(rows),
            searched: None,
        });
        self.open_left(LeftTab::Search, cx);
    }

    /// The text of a file, open or not; empty when it cannot be read.
    pub(super) fn text_of(&self, path: &Path) -> String {
        if let Some(ix) = self.tab_of(path) {
            return self.tabs[ix].seen.to_string();
        }
        OnDisk::read(path).map_or_else(
            |_| String::new(),
            |file| decode(&file.bytes, choose_encoding(&file.bytes, assumed(path))).0,
        )
    }

    /// The text of the file in front, and the cursor in it.
    pub(super) fn cursor_text(&self, cx: &App) -> (String, usize) {
        let state = self.tab().editor.read(cx);
        (state.text().to_string(), state.cursor())
    }

    // The server's edits.

    /// Why the server's `changes` cannot be made, if so. It reads plain text from the disk, so its places in such a file
    /// with unsaved changes would be wrong.
    pub(super) fn unseen_by_server(&self, changes: &Changes) -> Result<(), String> {
        let mut tabs = changes
            .iter()
            .filter_map(|(path, _)| Some(&self.tabs[self.tab_of(path)?]));
        match tabs.find(|tab| !tab.is_basic() && tab.changed()) {
            Some(tab) => Err(format!("{} has unsaved changes; save it first", tab.name())),
            None => Ok(()),
        }
    }

    /// Makes the changes of the server in the open files, each file as one step of Undo, or none of them. `before` is
    /// the text each file had when the server was asked. Gives the number of files changed.
    pub(super) fn make_changes(
        &mut self,
        changes: &Changes,
        before: &Texts,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<usize, String> {
        self.texts(window, cx);
        let mut made: Vec<(u64, Applied)> = Vec::new();
        for (path, edits) in changes {
            let name = name_of(path);
            let ix = self.tab_of(path).ok_or_else(|| format!("{name} is not open"))?;
            let tab = &self.tabs[ix];
            if !before.iter().any(|(id, text)| *id == tab.id && *text == tab.seen) {
                return Err(format!("{name} was changed meanwhile; try again"));
            }
            let cursor = tab.editor.read(cx).cursor();
            let applied = edits::apply(&tab.seen, edits, cursor);
            made.push((
                tab.id,
                applied.ok_or("the language server's changes overlap".to_string())?,
            ));
        }
        let files = made.len();
        for (id, new) in made {
            self.put_text(id, &new, window, cx);
        }
        self.close_hint(cx);
        Ok(files)
    }

    /// Puts a new text into a tab as one step of Undo, with the cursor at its place and the scroll position kept.
    pub(super) fn put_text(&mut self, id: u64, new: &Applied, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.index_of(id) else { return };
        let old = self.tabs[ix].seen.clone();
        let Some((mut range, inserted)) = edits::difference(&old, &new.text) else {
            return;
        };
        let mut inserted = inserted.to_string();
        // A span with nothing in it could not be told from a cursor after an Undo, so it takes the character after it.
        if range.is_empty()
            && let Some(next) = old[range.end..].chars().next()
        {
            inserted.push(next);
            range.end += next.len_utf8();
        }
        let tab = &mut self.tabs[ix];
        let cursor = tab.editor.read(cx).cursor();
        // At the end of the file there is no such character. That span is not kept: an Undo leaves the cursor there.
        if !range.is_empty() {
            tab.replaced.push((range.clone(), cursor));
        }
        tab.editor.clone().update(cx, |state, cx| {
            let scroll = state.scroll_y_f64();
            state.set_selected_range(range, cx);
            state.replace(inserted, window, cx);
            state.set_selected_range(new.cursor..new.cursor, cx);
            // One that was never drawn has no scroll position, and one that is set counts more than a later jump.
            if state.text_bounds().is_some() {
                state.set_scroll_y_f64(scroll, cx);
            }
        });
        self.text_changed(id, window, cx);
    }

    /// After an Undo of [`Ide::put_text`]: puts the cursor where it was, in place of the selected span.
    pub(super) fn cursor_after_undo(&mut self, ix: usize, cx: &mut Context<Self>) {
        let tab = &self.tabs[ix];
        let selected = tab.editor.read(cx).selected_range();
        let undone = tab.replaced.iter().rev().find(|(range, _)| *range == selected);
        if let Some(cursor) = undone.map(|(_, cursor)| *cursor) {
            tab.editor
                .clone()
                .update(cx, |state, cx| state.set_selected_range(cursor..cursor, cx));
        }
    }

    // Rename.

    /// F2: asks the server whether the name under the cursor can be renamed, then the user for the new one.
    pub(super) fn start_rename(&mut self, _: &Rename, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document) = self.asked_document(cx) else {
            return;
        };
        self.texts(window, cx);
        let (text, offset) = self.cursor_text(cx);
        let id = self.tab().id;
        let asked = document.ask_at("textDocument/prepareRename", &text, offset, json!({}));
        cx.spawn_in(window, async move |this, cx| {
            let found = answer::<Option<lsp_types::Range>>(asked).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.tab().id != id || this.tab().seen != text {
                    return;
                }
                match found {
                    Ok(Some(range)) => {
                        let start = edits::offset_of(&text, range.start);
                        let old = text[start..edits::offset_of(&text, range.end)].to_string();
                        this.ask_name(old, start, window, cx);
                    }
                    Ok(None) => this.say(Status::Problem("There is no name to rename here".into()), cx),
                    Err(error) => this.say(Status::Problem(format!("Not renamed: {error}")), cx),
                }
            });
        })
        .detach();
    }

    /// Asks for the new name of `old`, which is at the byte `offset` of the file in front.
    fn ask_name(&mut self, old: String, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(old.clone()));
        input.update(cx, |state, cx| state.select_all(window, cx));
        self.give_keys(input.focus_handle(cx), window, cx);
        let enter = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => this.rename_to_typed(window, cx),
            InputEvent::Change => {
                if let Some(question) = &mut this.rename {
                    question.refused = None;
                    cx.notify();
                }
            }
            _ => {}
        });
        self.go_to_line = None;
        self.arguments = None;
        self.close_hint(cx);
        self.rename = Some(RenameQuestion {
            input,
            old,
            refused: None,
            at: (self.tab().id, self.tab().seen.clone(), offset),
            working: None,
            _enter: enter,
        });
        cx.notify();
    }

    /// Esc in the question for a name: closes it; the cursor is where it was.
    pub(super) fn close_rename(&mut self, _: &CloseRename, window: &mut Window, cx: &mut Context<Self>) {
        self.rename = None;
        self.give_keys(self.tab().editor.focus_handle(cx), window, cx);
        cx.notify();
    }

    /// Enter in the question for a name: renames, and closes the question when that is done. A refusal leaves it open.
    fn rename_to_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(question) = self.rename.as_ref().filter(|q| q.working.is_none()) else {
            return;
        };
        let name = question.input.read(cx).value().trim().to_string();
        if name.is_empty() || name == question.old {
            self.close_rename(&CloseRename, window, cx);
            return;
        }
        self.server_said = None;
        let new = name.clone();
        let working = cx.spawn_in(window, async move |this, cx| {
            let renamed = Self::rename(&this, new, cx).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(question) = &mut this.rename else { return };
                match renamed {
                    Ok((places, files)) => {
                        let old = question.old.clone();
                        this.close_rename(&CloseRename, window, cx);
                        let (places, files) = (count(places, "place"), count(files, "file"));
                        this.say_done(format!("{old} is now {name}: {places} in {files}, not saved yet"), cx);
                    }
                    Err(why) => {
                        question.working = None;
                        question.refused = Some(why);
                        cx.notify();
                    }
                }
            });
        });
        if let Some(question) = &mut self.rename {
            question.working = Some(working);
        }
    }

    /// Renames the name of the question to `name`. When files that are not open change too, they are opened first and
    /// the server is asked again, so that its answer is about texts the IDE holds (design D3). Gives the number of
    /// places and of files.
    async fn rename(
        this: &WeakEntity<Self>,
        name: String,
        cx: &mut AsyncWindowContext,
    ) -> Result<(usize, usize), String> {
        let gone = |_| "the window closed".to_string();
        let mut opened = false;
        loop {
            let asked = this.update_in(cx, |this, window, cx| {
                let before = this.texts(window, cx);
                let (id, text, offset) = &this.rename.as_ref().ok_or("cancelled")?.at;
                let tab = this
                    .tabs
                    .iter()
                    .find(|tab| tab.id == *id)
                    .ok_or("its file was closed")?;
                if tab.seen != *text {
                    return Err("The code was changed meanwhile; press Esc and F2 again".to_string());
                }
                let document = tab.document.as_ref().ok_or("the language server is not running")?;
                let more = json!({ "newName": name });
                Ok((document.ask_at("textDocument/rename", text, *offset, more), before))
            });
            let (asked, before) = asked.map_err(gone)??;
            let edit: Value = answer(asked).await.map_err(|e| e.to_string())?;
            let changes = changes_of(&edit)?;
            if changes.is_empty() {
                return Err("There is no name to rename here".into());
            }
            let is_closed = |this: &Self, path: &PathBuf| this.tab_of(path).is_none();
            let closed: Vec<PathBuf> = this
                .update(cx, |this, _| {
                    let paths = changes.iter().map(|(path, _)| path);
                    paths.filter(|path| is_closed(this, path)).cloned().collect()
                })
                .map_err(gone)?;
            if closed.is_empty() || opened {
                let places = changes.iter().map(|(_, edits)| edits.len()).sum();
                let files = this
                    .update_in(cx, |this, window, cx| {
                        this.unseen_by_server(&changes)?;
                        this.make_changes(&changes, &before, window, cx)
                    })
                    .map_err(gone)??;
                return Ok((places, files));
            }
            // All are read before one is opened: a file that cannot be read stops the rename.
            let closed = Self::read_closed(this, closed, cx).await?;
            this.update_in(cx, |this, window, cx| {
                for file in closed {
                    this.open_closed(file, window, cx);
                }
            })
            .map_err(gone)?;
            opened = true;
        }
    }

    /// Reads files that are not open, to be opened with [`Ide::open_closed`]. One that would not open is an error.
    pub(super) async fn read_closed(
        this: &WeakEntity<Self>,
        paths: Vec<PathBuf>,
        cx: &mut AsyncWindowContext,
    ) -> Result<Vec<ClosedFile>, String> {
        let gone = |_| "the window closed".to_string();
        let read = cx.background_executor().spawn(async move {
            let read = |path: PathBuf| match read_to_open(&path) {
                Ok(file) => Ok((path, file)),
                Err(Unopened::Missing) => Err(format!("{} could not be read: it was not found", path.display())),
                Err(why) => Err(why.says(&path)),
            };
            paths.into_iter().map(read).collect::<Result<Vec<_>, _>>()
        });
        let read = read.await?;
        // All are asked about at once: a server that does not answer is waited for only once.
        let asked = this.update(cx, |this, cx| {
            let ask = |(path, file): (PathBuf, OnDisk)| (this.ask_declared(&path, cx), path, file);
            read.into_iter().map(ask).collect::<Vec<_>>()
        });
        let mut files = Vec::new();
        for (declared, path, file) in asked.map_err(gone)? {
            let declared = match declared {
                Some(declared) => declared.await,
                None => None,
            };
            files.push(ClosedFile { path, file, declared });
        }
        Ok(files)
    }

    /// Opens a file that was read, behind the one in front, unless it was opened meanwhile.
    pub(super) fn open_closed(&mut self, closed: ClosedFile, window: &mut Window, cx: &mut Context<Self>) {
        if self.tab_of(&closed.path).is_none() {
            let tab = self.file_tab(closed.path, &closed.file, closed.declared, window, cx);
            self.tabs.push(tab);
            self.keep_soon(cx);
        }
    }

    // Format.

    /// Shift+Alt+F: lays out the file in front as the program's settings say.
    pub(super) fn format_file(&mut self, _: &FormatFile, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document) = self.asked_document(cx) else {
            return;
        };
        let before = self.texts(window, cx);
        self.server_said = None;
        let tab = self.tab();
        let (path, name) = (tab.path.clone(), tab.name());
        // The server's own settings decide; the protocol wants these two all the same.
        let more = json!({ "options": { "tabSize": 4, "insertSpaces": true } });
        let asked = document.ask_about("textDocument/formatting", &tab.seen, more);
        cx.spawn_in(window, async move |this, cx| {
            let edits = answer::<Option<Vec<TextEdit>>>(asked).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let edits = match edits {
                    Ok(edits) => edits.unwrap_or_default(),
                    Err(error) => {
                        this.say(Status::Problem(format!("{name} was not formatted: {error}")), cx);
                        return;
                    }
                };
                if edits.is_empty() {
                    // The server has said why, or there is nothing to do.
                    if this.server_said.is_none() {
                        this.say(Status::Note(format!("{name} is formatted already")), cx);
                    }
                    return;
                }
                match this.make_changes(&vec![(path, edits)], &before, window, cx) {
                    Ok(_) => this.say_done(format!("{name} was formatted"), cx),
                    Err(why) => this.say(Status::Problem(format!("{name} was not formatted: {why}")), cx),
                }
            });
        })
        .detach();
    }

    // The parameter hint.

    /// Ctrl+Shift+Space: shows the form of the call the cursor is in.
    pub(super) fn parameter_hint(&mut self, _: &ParameterHint, _window: &mut Window, cx: &mut Context<Self>) {
        if self.asked_document(cx).is_some() {
            self.ask_hint(cx);
        }
    }

    /// Asks for the hint after a key that starts a call or its next argument, and after every key while it is shown.
    /// `before` is the text before the key: one that only takes text away, such as Backspace, starts nothing.
    pub(super) fn hint_after_typing(&mut self, id: u64, before: &str, cx: &mut Context<Self>) {
        if self.tab().id != id {
            return;
        }
        let state = self.tab().editor.read(cx);
        let typed = state.text().chars_at(state.cursor()).reversed().next();
        let added = || edits::difference(before, &self.tab().seen).is_some_and(|(_, new)| !new.is_empty());
        if self.hint.is_some() || matches!(typed, Some('(' | ',' | ' ')) && added() {
            self.ask_hint(cx);
        }
    }

    /// Asks again when the cursor has left the place the hint is for.
    pub(super) fn hint_follows(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(hint) = &self.hint else { return };
        if self.tab().id == id && self.tab().editor.read(cx).cursor() != hint.at {
            self.ask_hint(cx);
        }
    }

    /// Asks the server for the form of the call at the cursor, and shows it; with none, the hint closes.
    fn ask_hint(&mut self, cx: &mut Context<Self>) {
        let (text, at) = self.cursor_text(cx);
        let Some(document) = &self.tab().document else { return };
        let asked = document.ask_at("textDocument/signatureHelp", &text, at, json!({}));
        if let Some(hint) = &mut self.hint {
            hint.at = at;
        }
        self.asking_hint = Some(cx.spawn(async move |this, cx| {
            let help = answer::<Option<SignatureHelp>>(asked).await.ok().flatten();
            let _ = this.update(cx, |this, cx| {
                if this.tab().editor.read(cx).cursor() != at {
                    // The answer is for a place the cursor has left.
                    this.ask_hint(cx);
                    return;
                }
                this.hint = help.and_then(|help| Hint::read(&help, at));
                cx.notify();
            });
        }));
    }

    /// Closes the hint, and drops an answer that is on its way.
    pub(super) fn close_hint(&mut self, cx: &mut Context<Self>) {
        self.asking_hint = None;
        if self.hint.take().is_some() {
            cx.notify();
        }
    }

    // Quick fixes.

    /// Asks for the quick fixes of the bytes `range` of a tab, with the errors on its lines.
    fn ask_fixes(&mut self, id: u64, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) -> Fixes {
        self.texts(window, cx);
        let tab = &self.tabs[self.index_of(id)?];
        let document = tab.document.as_ref()?;
        let (start, end) = (
            edits::position_of(&tab.seen, range.start),
            edits::position_of(&tab.seen, range.end),
        );
        let on_lines = |d: &&lsp_types::Diagnostic| d.range.start.line <= end.line && d.range.end.line >= start.line;
        let diagnostics: Vec<_> = tab.diagnostics.iter().filter(on_lines).collect();
        let more = json!({
            "range": { "start": start, "end": end },
            "context": { "diagnostics": diagnostics },
        });
        Some(document.ask_about("textDocument/codeAction", &tab.seen, more))
    }
}

/// The answer to come of a request for quick fixes; `None` without a server.
type Fixes = Option<smol::channel::Receiver<crate::lsp_client::Answer>>;

/// The quick fixes of a tab, which the editor lists in a menu of its own.
pub struct QuickFixes {
    /// The window.
    pub ide: WeakEntity<Ide>,
    /// The number of the tab.
    pub id: u64,
}

impl CodeActionProvider for QuickFixes {
    fn id(&self) -> SharedString {
        "qb64rust".into()
    }

    fn code_actions(
        &self,
        _state: Entity<EditorState>,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut App,
    ) -> Task<anyhow::Result<Vec<CodeAction>>> {
        let (ide, id) = (self.ide.clone(), self.id);
        let asked = ide.update(cx, |ide, cx| ide.ask_fixes(id, range, window, cx));
        cx.spawn(async move |cx| {
            let Some(asked) = asked? else { return Ok(vec![]) };
            let found = answer::<Option<Vec<CodeAction>>>(asked).await;
            let note = match &found {
                Ok(Some(found)) if !found.is_empty() => None,
                Ok(_) => Some(Status::Note("There is no quick fix here".into())),
                Err(error) => Some(Status::Problem(format!("No quick fixes: {error}"))),
            };
            if let Some(note) = note {
                ide.update(cx, |ide, cx| ide.say(note, cx))?;
            }
            Ok(found?.unwrap_or_default())
        })
    }

    /// Makes the chosen one. One without its edit is given to the server first, which works the edit out.
    fn perform_code_action(
        &self,
        _state: Entity<EditorState>,
        action: CodeAction,
        _push_to_history: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Task<anyhow::Result<()>> {
        let ide = self.ide.clone();
        // The editor is being updated here, and making the change updates it again: all of it waits for the task.
        window.spawn(cx, async move |cx| {
            let title = action.title.clone();
            let mut action = serde_json::to_value(action)?;
            let (client, before) = ide.update_in(cx, |ide, window, cx| {
                ide.server_said = None;
                (ide.client.clone(), ide.texts(window, cx))
            })?;
            if action.get("edit").is_none_or(Value::is_null)
                && let Some(client) = client
            {
                match answer(client.request("codeAction/resolve", action)).await {
                    Ok(resolved) => action = resolved,
                    Err(error) => {
                        let why = Status::Problem(format!("{title}: {error}"));
                        ide.update(cx, |ide, cx| ide.say(why, cx))?;
                        return Ok(());
                    }
                }
            }
            ide.update_in(cx, |ide, window, cx| {
                let changes = changes_of(&action["edit"]);
                let made = changes.and_then(|changes| {
                    ide.unseen_by_server(&changes)?;
                    ide.make_changes(&changes, &before, window, cx)
                });
                match made {
                    // The server has said why it made no edit.
                    Ok(0) if ide.server_said.is_some() => {}
                    Ok(0) => ide.say(Status::Note(format!("{title}: there was nothing to change")), cx),
                    Ok(_) => {}
                    Err(why) => ide.say(Status::Problem(format!("{title}: {why}")), cx),
                }
            })?;
            Ok(())
        })
    }
}

/// The SUB or FUNCTION that the server's symbol is; `None` for a type or an enum.
fn sub_of(symbol: &SymbolInformation) -> Option<Rc<Sub>> {
    let kind = match symbol.kind {
        SymbolKind::METHOD => "SUB",
        SymbolKind::FUNCTION => "FUNCTION",
        _ => return None,
    };
    let start = symbol.location.range.start;
    Some(Rc::new(Sub {
        label: format!("{kind} {}", symbol.name),
        name: symbol.name.to_lowercase(),
        path: path_of(symbol.location.uri.as_str())?,
        line: start.line,
        column: start.character,
    }))
}

/// The name around the byte `offset`, with its type suffix; empty when there is none.
fn word_at(text: &str, offset: usize) -> String {
    let part = |c: char| c.is_alphanumeric() || c == '_';
    let before = text[..offset].trim_end_matches(part).len();
    let after = &text[offset..];
    let end = offset + after.len() - after.trim_start_matches(part).len();
    let suffix = text[end..].len()
        - text[end..]
            .trim_start_matches(['$', '%', '&', '!', '#', '~', '`'])
            .len();
    if before == end {
        String::new()
    } else {
        text[before..end + suffix].to_string()
    }
}

#[cfg(test)]
mod tests {
    // Named, not `super::*`: that would bring in gpui's own `test` macro in place of Rust's.
    use super::{Hint, word_at};
    use serde_json::json;

    #[test]
    fn a_name_is_found_with_its_suffix() {
        let text = "x = who$ + 1";
        assert_eq!(word_at(text, 4), "who$");
        assert_eq!(word_at(text, 7), "who$");
        assert_eq!(word_at(text, 10), "");
    }

    /// The server's answer for `PRINT x`: two forms, of which the second is the one being typed.
    #[test]
    fn the_argument_is_marked_in_the_active_form() {
        let help = serde_json::from_value(json!({
            "activeParameter": 0,
            "activeSignature": 1,
            "signatures": [
                { "label": "Print", "parameters": [] },
                { "label": "Print STRING", "parameters": [{ "label": [6, 12] }] },
            ],
        }))
        .unwrap();
        let hint = Hint::read(&help, 0).unwrap();
        assert_eq!(hint.forms[0].argument, None);
        assert_eq!(hint.forms[1].argument, Some(6..12));
        assert_eq!(hint.says(), "Print or Print STRING; now STRING");
    }
}
