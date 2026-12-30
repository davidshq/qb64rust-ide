//! Changing files in the tree of the Files view: the box for a name, cut, copy and paste, dragging, deleting, what belongs
//! to a file that gets another path, and the lines that include it (design D14 to D18 and D23 to D25 of the OpenSpec
//! change `window-and-files`). The changes on disk are in `file_changes.rs`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::component::ActiveTheme;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::*;
use serde_json::{Value, json};

use super::super::tabs::{Jump, read_as};
use super::super::tools::{Changes, ClosedFile, Texts, changes_of, count};
use super::super::{Ide, Status};
use crate::edits::{self, Applied};
use crate::file_changes::{copy_into, make, place_for, place_in, rename, with_ending};
use crate::files::{
    Encoding, Stamp, Unfit, assumed, encode, encode_lines, is_basic, moved, name_of, path_key, same_path,
};
use crate::folder::{Entry, contains, read_level};
use crate::history;
use crate::lsp_client::file_uri;
use crate::menus::{CloseNameBox, CopyFile, CutFile, DeleteFile, PasteFile, Rename};
use crate::settings::Settings;
use crate::setup::LinesAnswer;

/// The id of the row for a new file or folder. No path has a `?`.
pub(super) const NEW_ROW: &str = "?new";

/// How long the server is waited for when it is asked for the lines that include a file, before the file moves without
/// them.
const LINES_WAIT: Duration = Duration::from_secs(5);

/// What gets the name that is typed.
#[derive(Clone)]
pub(super) enum Naming {
    /// A new file, or a new folder with `true`, in this folder.
    New(PathBuf, bool),
    /// This file or folder.
    Old(Entry),
}

/// The box for a name in the tree.
pub(super) struct NameBox {
    /// Its number, which the next one does not have.
    number: u64,
    what: Naming,
    /// The box itself.
    pub(super) input: Entity<InputState>,
    /// Why what was typed cannot be the name.
    pub(super) refused: Option<String>,
    /// Whether the file is being renamed.
    working: bool,
    _typed: Subscription,
}

impl NameBox {
    /// The id of the row that it is in.
    pub(super) fn row(&self) -> SharedString {
        match &self.what {
            Naming::New(..) => NEW_ROW.into(),
            Naming::Old(entry) => path_key(&entry.path).into(),
        }
    }

    /// Whether it has a row of its own in `folder`.
    pub(super) fn is_new_in(&self, folder: &Path) -> bool {
        matches!(&self.what, Naming::New(parent, _) if same_path(parent, folder))
    }

    /// What the row is for.
    pub(super) fn says(&self) -> SharedString {
        match &self.what {
            Naming::New(_, false) => "Name of the new file".into(),
            Naming::New(_, true) => "Name of the new folder".into(),
            Naming::Old(entry) => format!("New name of {}", name_of(&entry.path)).into(),
        }
    }
}

/// A file or a folder that was cut or copied in the tree.
#[derive(Clone)]
pub(super) struct Clip {
    /// Where it is.
    pub(super) path: PathBuf,
    /// Whether it was cut.
    pub(super) cut: bool,
}

/// A row that is dragged, and what follows the mouse.
#[derive(Clone)]
pub(super) struct Dragged(pub(super) PathBuf);

impl Render for Dragged {
    /// The name of what is dragged.
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_0p5()
            .rounded(cx.theme().radius)
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().border)
            .child(Label::new(name_of(&self.0)).text_sm())
    }
}

/// What the server found before a file moved.
enum Found {
    /// It was not asked, or did not answer, and why.
    Nothing(String),
    /// The changes of the lines, under the old names, and the text of each open file they are for.
    Lines(Changes, Texts),
}

/// A closed file whose lines change: what it holds, and what it is to hold.
struct Rewritten {
    path: PathBuf,
    old: Vec<u8>,
    new: Vec<u8>,
    encoding: Encoding,
}

/// What a command of a row's menu does with the row.
type RowCommand = fn(&mut Ide, Entry, &mut Window, &mut Context<Ide>);

impl Ide {
    // The box for a name.

    /// The folder that a row stands for: its own, or that of its file. The top one with no row.
    fn folder_of_row(&self, entry: Option<&Entry>) -> Option<PathBuf> {
        match entry {
            Some(entry) if entry.folder => Some(entry.path.clone()),
            Some(entry) => entry.path.parent().map(Path::to_path_buf),
            None => self.files.root.clone(),
        }
    }

    /// The row that is chosen in the tree.
    fn chosen_entry(&self, cx: &App) -> Option<Entry> {
        let chosen = self.files.tree.read(cx).selected_item()?.id.clone();
        self.files.entries.get(&chosen).cloned()
    }

    /// New File and New Folder beside the folder's name: in the chosen folder, or in that of the chosen file.
    pub(super) fn ask_new_at_chosen(&mut self, folder: bool, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = self.chosen_entry(cx);
        if let Some(parent) = self.folder_of_row(chosen.as_ref()) {
            self.ask_file_name(Naming::New(parent, folder), window, cx);
        }
    }

    /// Opens the box for a name in the tree, with the keys in it.
    fn ask_file_name(&mut self, what: Naming, window: &mut Window, cx: &mut Context<Self>) {
        let (name, selected) = match &what {
            Naming::New(..) => (String::new(), 0),
            Naming::Old(entry) => {
                let name = name_of(&entry.path);
                // Of a file only the part before the extension is likely to change.
                let end = name.rfind('.').filter(|dot| *dot > 0 && !entry.folder);
                let end = end.unwrap_or(name.len());
                (name, end)
            }
        };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name));
        input.update(cx, |state, cx| state.set_selected_range(0..selected, cx));
        let typed = cx.subscribe_in(
            &input,
            window,
            |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => this.name_typed(window, cx),
                InputEvent::Change => {
                    if let Some(naming) = &mut this.files.naming {
                        naming.refused = None;
                        cx.notify();
                    }
                }
                // Something else in the window got the keys. Another program that gets them does not close the box.
                InputEvent::Blur => {
                    let away = window.is_window_active() && !input.focus_handle(cx).is_focused(window);
                    if away && this.files.naming.as_ref().is_some_and(|naming| !naming.working) {
                        this.end_name_box(cx);
                    }
                }
                InputEvent::Focus => {}
            },
        );
        if let Naming::New(folder, _) = &what {
            self.open_to_name(&folder.clone());
        }
        self.files.names += 1;
        let naming = NameBox {
            number: self.files.names,
            what,
            input: input.clone(),
            refused: None,
            working: false,
            _typed: typed,
        };
        let row = naming.row();
        self.files.naming = Some(naming);
        self.build_tree(cx);
        self.files.tree.update(cx, |tree, _| {
            if let Some(ix) = tree.index_of(&row) {
                tree.scroll_to_item(ix, ScrollStrategy::Nearest);
            }
        });
        self.give_keys(input.focus_handle(cx), window, cx);
    }

    /// Opens a folder of the tree at once, because the tree is not read while a name is typed.
    fn open_to_name(&mut self, folder: &Path) {
        let key = path_key(folder);
        if self.files.root.as_deref().is_some_and(|root| contains(root, folder)) {
            self.files.open.insert(key.clone());
        }
        self.files.reading += 1;
        self.files.levels.insert(key, (self.files.reading, read_level(folder)));
    }

    /// Takes the box away. The tree is read again, which waited for it.
    fn end_name_box(&mut self, cx: &mut Context<Self>) {
        self.files.naming = None;
        self.build_tree(cx);
        self.files_may_have_changed(cx);
    }

    /// Gives the keys to the tree.
    fn keys_to_tree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.give_keys(self.files.tree.focus_handle(cx), window, cx);
    }

    /// Esc in the box for a name: nothing is made or renamed.
    pub(super) fn close_name_box(&mut self, _: &CloseNameBox, window: &mut Window, cx: &mut Context<Self>) {
        self.end_name_box(cx);
        self.keys_to_tree(window, cx);
    }

    /// Says at the box why the name cannot be, and leaves it open.
    fn refuse_name(&mut self, why: String, cx: &mut Context<Self>) {
        if let Some(naming) = &mut self.files.naming {
            naming.working = false;
            naming.refused = Some(why);
        }
        cx.notify();
    }

    /// Enter in the box for a name: makes the file or the folder, or renames it.
    fn name_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = self.files.naming.as_mut().filter(|naming| !naming.working) else {
            return;
        };
        let typed = naming.input.read(cx).value().to_string();
        if typed.trim().is_empty() {
            self.close_name_box(&CloseNameBox, window, cx);
            return;
        }
        match naming.what.clone() {
            Naming::New(parent, folder) => {
                let name = if folder { typed } else { with_ending(&typed) };
                let made = place_for(&parent, &name, None).and_then(|path| make(&path, folder).map(|()| path));
                match made {
                    Ok(path) => self.made(path, folder, window, cx),
                    Err(why) => self.refuse_name(why, cx),
                }
            }
            Naming::Old(entry) => {
                let Some(parent) = entry.path.parent() else { return };
                match place_for(parent, &typed, Some(&entry.path)) {
                    Ok(new) if name_of(&new) == name_of(&entry.path) => self.close_name_box(&CloseNameBox, window, cx),
                    Ok(new) => {
                        naming.working = true;
                        let number = naming.number;
                        self.change_place(entry.path, new, Some(number), window, cx);
                    }
                    Err(why) => self.refuse_name(why, cx),
                }
            }
        }
    }

    /// A file or a folder was made: the file opens with the keys in it, and the folder is chosen.
    fn made(&mut self, path: PathBuf, folder: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.end_name_box(cx);
        if folder {
            self.files.wanted = Some(path);
            self.keys_to_tree(window, cx);
            return;
        }
        let jump = Jump {
            made: true,
            ..Jump::leaving(self.here(cx))
        };
        self.open_file(path, jump, window, cx);
    }

    // Another place for a file.

    /// Asks the server for the lines that include `old` before that becomes `new`.
    fn ask_lines(&mut self, old: &Path, new: &Path, window: &mut Window, cx: &mut Context<Self>) -> Task<Found> {
        self.server_said = None;
        let before = self.texts(window, cx);
        let Some(client) = self.client.clone() else {
            return Task::ready(Found::Nothing("the language server is not running".into()));
        };
        if client.capabilities["workspace"]["fileOperations"]["willRename"].is_null() {
            return Task::ready(Found::Nothing("this QB64Rust is too old for it".into()));
        }
        let mut asked = json!({ "files": [{ "oldUri": file_uri(old), "newUri": file_uri(new) }] });
        if let Some(folder) = self.files.folder.shown() {
            asked["searchIn"] = json!(file_uri(folder));
        }
        let answer = client.request("workspace/willRenameFiles", asked);
        let wait = cx.background_executor().timer(LINES_WAIT);
        let answered = async move {
            match answer.recv().await {
                Ok(Ok(edit)) => Self::found_lines(&edit, before),
                Ok(Err(error)) => Found::Nothing(error),
                Err(_) => Found::Nothing("the language server ended".into()),
            }
        };
        let late = async move {
            wait.await;
            Found::Nothing("the language server did not answer".into())
        };
        cx.background_spawn(smol::future::or(answered, late))
    }

    /// Reads the server's answer.
    fn found_lines(edit: &Value, before: Texts) -> Found {
        match changes_of(edit) {
            Ok(changes) => Found::Lines(changes, before),
            Err(error) => Found::Nothing(error),
        }
    }

    /// Gives the file or the folder `old` the place `new`, with all that belongs to it, and then offers to change the
    /// lines that include it. `naming` is the number of the box that the name was typed in.
    fn change_place(
        &mut self,
        old: PathBuf,
        new: PathBuf,
        naming: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let found = self.ask_lines(&old, &new, window, cx);
        cx.spawn_in(window, async move |this, cx| {
            let found = found.await;
            let placed = this.update_in(cx, |this, window, cx| this.placed(&old, &new, naming, window, cx));
            let Ok(Some(done)) = placed else { return };
            let (changes, before) = match found {
                Found::Lines(changes, before) => (changes, before),
                Found::Nothing(why) => {
                    let done = format!("{done}. Lines that include it were not looked for: {why}");
                    let _ = this.update(cx, |this, cx| this.say_done(done, cx));
                    return;
                }
            };
            // The server names the files as they were called when it was asked.
            let here = |(path, edits): (PathBuf, _)| (moved(&path, &old, &new).unwrap_or(path), edits);
            let changes: Changes = changes.into_iter().map(here).collect();
            let said = match Self::offer_lines(&this, &old, changes, before, cx).await {
                Ok(None) => Ok(done),
                Ok(Some(changed)) => Ok(format!("{done}: {changed}")),
                Err(why) => Err(format!("{done}, but no line was changed: {why}")),
            };
            let _ = this.update(cx, |this, cx| match said {
                Ok(done) => this.say_done(done, cx),
                Err(why) => this.say(Status::Problem(why), cx),
            });
        })
        .detach();
    }

    /// Renames `old` to `new` on disk and moves what belongs to it. Gives what the status line says then, or `None` when
    /// it was not renamed.
    fn placed(
        &mut self,
        old: &Path,
        new: &Path,
        naming: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        if naming.is_some() && self.files.naming.as_ref().map(|naming| naming.number) != naming {
            // Esc while the server was asked.
            return None;
        }
        let name = name_of(old);
        // A tab stays when its file is deleted while it has unsaved changes. Two with one path would save over each other.
        let taken = self.tabs.iter().find(|tab| {
            let goes_along = moved(&tab.path, old, new).is_some();
            !goes_along && moved(&tab.path, new, new).is_some()
        });
        let renamed = match taken {
            Some(tab) => Err(format!("{} is open in another tab; close it first", name_of(&tab.path))),
            None => rename(old, new),
        };
        if let Err(why) = renamed {
            if naming.is_some() {
                self.refuse_name(why, cx);
            } else {
                self.say(Status::Problem(format!("{name} was not moved: {why}")), cx);
            }
            return None;
        }
        if naming.is_some() {
            self.end_name_box(cx);
        }
        let trouble = self.path_changed(old, new, window, cx);
        self.files.wanted = Some(new.to_path_buf());
        self.keys_to_tree(window, cx);
        let done = match new.parent().filter(|_| naming.is_none()) {
            Some(folder) => format!("{name} is in {} now", name_of(folder)),
            None => format!("{name} is now {}", name_of(new)),
        };
        Some(trouble.map_or(done.clone(), |trouble| format!("{done}. {trouble}")))
    }

    /// The file or the folder `old` is now `new` on disk: the tabs, the breakpoints, the history and all else that is kept
    /// by path goes along. Gives what did not.
    fn path_changed(&mut self, old: &Path, new: &Path, window: &mut Window, cx: &mut Context<Self>) -> Option<String> {
        let to = |path: &mut PathBuf| {
            if let Some(there) = moved(path, old, new) {
                *path = there;
            }
        };
        let marked = self.breakpoints.renamed(old, new);
        for ix in 0..self.tabs.len() {
            self.tabs[ix].program.as_mut().map(to);
            if self.tabs[ix].named
                && let Some(path) = moved(&self.tabs[ix].path, old, new)
            {
                self.tab_renamed(ix, path, window, cx);
            }
        }
        for (from, to) in marked {
            self.breakpoints_changed(&from, window, cx);
            self.breakpoints_changed(&to, window, cx);
        }
        self.places.renamed(old, new);
        self.closed.iter_mut().for_each(|closed| to(&mut closed.path));
        self.built_texts.iter_mut().for_each(|(path, _)| to(path));
        self.built.as_mut().map(to);
        self.files.clip.iter_mut().for_each(|clip| to(&mut clip.path));
        self.recent.renamed(old, new);
        self.recent_files = self.recent.list();
        self.problems.gone(old);
        self.closed_texts.clear();
        let (from, there) = (path_key(old), path_key(new));
        let open = std::mem::take(&mut self.files.open).into_iter().map(|key| {
            let rest = key
                .strip_prefix(&from)
                .filter(|rest| rest.is_empty() || rest.starts_with('/'));
            rest.map(|rest| format!("{there}{rest}")).unwrap_or(key)
        });
        self.files.open = open.collect();

        let options = self.run_options.renamed(old, new);
        let versions = self.history.renamed(old, new);
        self.show_versions(cx);
        self.subs_may_have_changed(cx);
        self.files_may_have_changed(cx);
        self.keep_soon(cx);
        let versions = versions
            .err()
            .map(|error| format!("Its versions stayed under the old name: {error}"));
        let options = options
            .err()
            .map(|error| format!("How it is run stayed under the old name: {error}"));
        versions.or(options)
    }

    /// The file of a tab has another path now. Its text, its cursor and its unsaved changes stay.
    fn tab_renamed(&mut self, ix: usize, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let tab = &mut self.tabs[ix];
        let new_kind = tab.is_basic() != is_basic(&path);
        tab.path.clone_from(&path);
        if !new_kind {
            if let Some(document) = &tab.document {
                document.open(file_uri(&path), tab.format.encoding, &tab.seen);
            }
            return;
        }
        let saved = (tab.saved.clone(), tab.saved_unknown, tab.fresh);
        let disk = (
            std::mem::take(&mut tab.disk),
            tab.stamp.take(),
            tab.missing,
            tab.conflict.take(),
        );
        self.change_kind(ix, window, cx);
        let tab = &mut self.tabs[ix];
        (tab.saved, tab.saved_unknown, tab.fresh) = saved;
        (tab.disk, tab.stamp, tab.missing, tab.conflict) = disk;
        tab.declared = assumed(&path);
    }

    // The lines that include it.

    /// A file's path in the folder shown, for a message.
    fn path_shown(&self, path: &Path) -> String {
        let inside = self
            .files
            .folder
            .shown()
            .and_then(|folder| path.strip_prefix(folder).ok());
        inside.unwrap_or(path).display().to_string()
    }

    /// Asks the user whether to change the lines, unless the answer is known, and changes them. `old` is the place
    /// that they name. Gives what was changed; `None` when no line was to be. The error is why none was changed.
    async fn offer_lines(
        this: &WeakEntity<Self>,
        old: &Path,
        changes: Changes,
        before: Texts,
        cx: &mut AsyncWindowContext,
    ) -> Result<Option<String>, String> {
        let gone = |_| "the window closed".to_string();
        if changes.iter().all(|(_, edits)| edits.is_empty()) {
            return Ok(None);
        }
        let paths = changes.iter().map(|(path, _)| path);
        let closed = this.update(cx, |this, _| {
            let closed = paths.filter(|path| this.tab_of(path).is_none());
            closed.cloned().collect::<Vec<_>>()
        });
        // They are read before the question, and must be the same after it: the server's places are about these.
        let closed = Self::read_closed(this, closed.map_err(gone)?, cx).await?;
        let lines = this.update(cx, |this, _| {
            let mut lines = Vec::new();
            for (path, edits) in &changes {
                let mut of_file: Vec<u32> = edits.iter().map(|edit| edit.range.start.line + 1).collect();
                of_file.sort_unstable();
                of_file.dedup();
                let file = this.path_shown(path);
                lines.extend(of_file.into_iter().map(|line| format!("{file}, line {line}")));
            }
            lines
        });
        let lines = lines.map_err(gone)?;
        let asked = this.update_in(cx, |this, window, cx| {
            let dialogs = this.setup.dialogs.clone();
            (!this.settings.include_lines).then(|| dialogs.change_lines(&name_of(old), &lines, window, cx))
        });
        let answer = match asked.map_err(gone)? {
            Some(asked) => asked.await,
            None => LinesAnswer::Change,
        };
        if answer == LinesAnswer::Leave {
            return Ok(None);
        }
        let changed = this.update_in(cx, |this, window, cx| {
            if answer == LinesAnswer::Always {
                let new = Settings {
                    include_lines: true,
                    ..this.settings
                };
                this.change_settings(new, cx);
            }
            this.change_lines(&changes, &before, &closed, window, cx)
        });
        let unsaved = changed.map_err(gone)??;
        let (lines, files) = (count(lines.len(), "line"), count(changes.len(), "file"));
        let unsaved = unsaved.map(|name| format!(", but {name} could not be saved"));
        Ok(Some(format!(
            "{lines} in {files} changed{}",
            unsaved.unwrap_or_default()
        )))
    }

    /// Makes the server's changes in open and closed files, and saves them, or changes no file. An open file that has
    /// other unsaved changes is not saved (design D24). Gives the name of one that should have been and could not.
    fn change_lines(
        &mut self,
        changes: &Changes,
        before: &Texts,
        closed: &[ClosedFile],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Option<String>, String> {
        self.texts(window, cx);
        self.unseen_by_server(changes)?;
        let mut open: Vec<(u64, Applied, bool)> = Vec::new();
        let mut rewritten = Vec::new();
        for (path, edits) in changes {
            let name = self.path_shown(path);
            let changed = || format!("{name} was changed meanwhile");
            let overlap = || format!("the language server's changes in {name} overlap");
            let unfit = |unfit: Unfit| format!("{name} cannot hold `{}` in its encoding", unfit.character);
            let writable = || {
                let file = std::fs::File::options().write(true).open(path);
                file.map(|_| ())
                    .map_err(|error| format!("{name} cannot be written: {error}"))
            };
            if let Some(ix) = self.tab_of(path) {
                let tab = &self.tabs[ix];
                if !before.iter().any(|(id, text)| *id == tab.id && *text == tab.seen) {
                    return Err(changed());
                }
                let cursor = tab.editor.read(cx).cursor();
                let applied = edits::apply(&tab.seen, edits, cursor).ok_or_else(overlap)?;
                let save = !tab.changed();
                if save {
                    if Stamp::of(path) != tab.stamp {
                        return Err(changed());
                    }
                    encode(&applied.text, tab.format).map_err(unfit)?;
                    writable()?;
                }
                open.push((tab.id, applied, save));
                continue;
            }
            let file = closed.iter().find(|file| same_path(&file.path, path));
            let file = file
                .filter(|file| Stamp::of(path) == file.file.stamp)
                .ok_or_else(changed)?;
            let (_, text, format) = read_as(path, &file.file, file.declared);
            let applied = edits::apply(&text, edits, 0).ok_or_else(overlap)?;
            let new = encode_lines(&file.file.bytes, format, &text, &applied.text).map_err(unfit)?;
            writable()?;
            rewritten.push(Rewritten {
                path: path.clone(),
                old: file.file.bytes.clone(),
                new,
                encoding: format.encoding,
            });
        }
        self.write_closed(&rewritten)?;
        let mut unsaved = None;
        for (id, applied, save) in open {
            self.put_text(id, &applied, window, cx);
            if save && !self.write(id, window, cx) {
                unsaved = self.index_of(id).map(|ix| self.tabs[ix].name());
            }
        }
        self.files_may_have_changed(cx);
        Ok(unsaved)
    }

    /// Writes files that are not open, each with a version of before in its history. When one cannot be written, those
    /// before it get back what they held.
    fn write_closed(&self, files: &[Rewritten]) -> Result<(), String> {
        for (ix, file) in files.iter().enumerate() {
            let time = Stamp::of(&file.path).map_or_else(history::now, |stamp| stamp.milliseconds());
            // A version that cannot be kept does not hold up the change, which a rename back takes away again.
            let _ = self.add_version(&file.path, &file.old, file.encoding, time);
            if let Err(error) = std::fs::write(&file.path, &file.new) {
                for written in &files[..=ix] {
                    let _ = std::fs::write(&written.path, &written.old);
                }
                return Err(format!("{} cannot be written: {error}", self.path_shown(&file.path)));
            }
            let _ = self.add_version(&file.path, &file.new, file.encoding, history::now());
        }
        Ok(())
    }

    // Cut, copy, paste and drag.

    /// Notes a file or a folder for Paste.
    fn clip(&mut self, path: PathBuf, cut: bool, cx: &mut Context<Self>) {
        self.files.clip = Some(Clip { path, cut });
        cx.notify();
    }

    /// Moves or copies what was cut or copied into `folder`.
    fn paste_into(&mut self, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Clip { path, cut }) = self.files.clip.clone() else {
            return;
        };
        let name = name_of(&path);
        if cut {
            match place_in(&path, &folder) {
                Ok(Some(new)) => {
                    self.files.clip = None;
                    self.change_place(path, new, None, window, cx);
                }
                Ok(None) => self.say(Status::Note(format!("{name} is in that folder already")), cx),
                Err(why) => self.say(Status::Problem(format!("{name} was not moved: {why}")), cx),
            }
            return;
        }
        // A folder that is copied is still the chosen one: its copy goes beside it.
        let folder = match path.parent() {
            Some(parent) if same_path(&path, &folder) => parent.to_path_buf(),
            _ => folder,
        };
        let copied = cx.background_spawn(async move { copy_into(&path, &folder) });
        cx.spawn(async move |this, cx| {
            let copied = copied.await;
            let _ = this.update(cx, |this, cx| {
                match copied {
                    Ok(new) => this.files.wanted = Some(new),
                    Err(why) => this.say(Status::Problem(format!("{name} was not copied: {why}")), cx),
                }
                this.files_may_have_changed(cx);
            });
        })
        .detach();
    }

    /// A row was dropped on `folder`: asks whether to move it there.
    pub(super) fn dropped(&mut self, path: PathBuf, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let name = name_of(&path);
        if same_path(&path, &folder) {
            // The mouse only slipped.
            return;
        }
        match place_in(&path, &folder) {
            Ok(Some(new)) => {
                let answer = self
                    .setup
                    .dialogs
                    .clone()
                    .move_file(&name, &name_of(&folder), window, cx);
                cx.spawn_in(window, async move |this, cx| {
                    if answer.await {
                        let _ = this.update_in(cx, |this, window, cx| this.change_place(path, new, None, window, cx));
                    }
                })
                .detach();
            }
            Ok(None) => {}
            Err(why) => self.say(Status::Problem(format!("{name} was not moved: {why}")), cx),
        }
    }

    // Delete.

    /// Asks whether to delete a file or a folder, and moves it to the Recycle Bin.
    fn ask_delete(&mut self, entry: Entry, window: &mut Window, cx: &mut Context<Self>) {
        let dialogs = self.setup.dialogs.clone();
        let answer = dialogs.delete(&name_of(&entry.path), entry.folder, window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if !answer.await {
                return;
            }
            let path = entry.path;
            let Ok(recycled) = this.update(cx, |_, cx| dialogs.recycle(&path, cx)) else {
                return;
            };
            let recycled = recycled.await;
            let _ = this.update_in(cx, |this, window, cx| {
                match recycled {
                    Ok(true) => this.path_deleted(&path, window, cx),
                    Ok(false) => {}
                    Err(why) => {
                        let why = format!("{} was not deleted: {why}", name_of(&path));
                        this.say(Status::Problem(why), cx);
                    }
                }
                this.files_may_have_changed(cx);
                this.keys_to_tree(window, cx);
            });
        })
        .detach();
    }

    /// The file or the folder `path` was deleted in the tree. Its tabs close, but for those with unsaved changes.
    fn path_deleted(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let is_in = |other: &Path| moved(other, path, path).is_some();
        let gone = self
            .tabs
            .iter()
            .filter(|tab| tab.named && !tab.edited() && is_in(&tab.path));
        let gone: Vec<u64> = gone.map(|tab| tab.id).collect();
        for id in gone {
            self.remove_tab(id, window, cx);
        }
        self.closed.retain(|closed| !is_in(&closed.path));
        self.problems.gone(path);
        self.forget(path);
        self.files.clip.take_if(|clip| is_in(&clip.path));
        // The others are marked as no longer on disk.
        self.look_at_disks(window, cx);
    }

    // The commands of a row.

    /// F2 with the keys in the tree, where it is the file that gets another name.
    pub(super) fn rename_chosen(&mut self, _: &Rename, window: &mut Window, cx: &mut Context<Self>) {
        self.with_chosen(
            |this, entry, window, cx| this.ask_file_name(Naming::Old(entry), window, cx),
            window,
            cx,
        );
    }

    /// The key Delete in the tree.
    pub(super) fn delete_chosen(&mut self, _: &DeleteFile, window: &mut Window, cx: &mut Context<Self>) {
        self.with_chosen(Self::ask_delete, window, cx);
    }

    /// Ctrl+X in the tree.
    pub(super) fn cut_chosen(&mut self, _: &CutFile, window: &mut Window, cx: &mut Context<Self>) {
        self.with_chosen(|this, entry, _, cx| this.clip(entry.path, true, cx), window, cx);
    }

    /// Ctrl+C in the tree.
    pub(super) fn copy_chosen(&mut self, _: &CopyFile, window: &mut Window, cx: &mut Context<Self>) {
        self.with_chosen(|this, entry, _, cx| this.clip(entry.path, false, cx), window, cx);
    }

    /// Ctrl+V in the tree.
    pub(super) fn paste_at_chosen(&mut self, _: &PasteFile, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = self.chosen_entry(cx);
        let folder = self.folder_of_row(chosen.as_ref());
        if let Some(folder) = folder.filter(|_| self.files.naming.is_none()) {
            self.paste_into(folder, window, cx);
        }
    }

    /// Does something with the chosen row. The keys in the box for a name are the box's.
    fn with_chosen(&mut self, command: RowCommand, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(entry) = self.chosen_entry(cx).filter(|_| self.files.naming.is_none()) {
            command(self, entry, window, cx);
        }
    }

    /// The menu of a row; of the folder at the top without one, which cannot be renamed or deleted from inside itself.
    pub(super) fn row_menu(&self, row: Option<Entry>, menu: PopupMenu, ide: &WeakEntity<Self>) -> PopupMenu {
        let top = row.is_none();
        let root = self.files.root.clone().map(|path| Entry { path, folder: true });
        let Some(entry) = row.or(root) else { return menu };
        let command = |says: &'static str, action: Option<Box<dyn Action>>, command: RowCommand| {
            let (ide, entry) = (ide.clone(), entry.clone());
            let item = PopupMenuItem::new(says).on_click(move |_, window, cx| {
                let entry = entry.clone();
                let _ = ide.update(cx, |ide, cx| command(ide, entry, window, cx));
            });
            match action {
                Some(action) => item.action(action),
                None => item,
            }
        };
        let mut menu = menu
            .item(command("New File", None, |this, entry, window, cx| {
                this.ask_new_in(&entry, false, window, cx);
            }))
            .item(command("New Folder", None, |this, entry, window, cx| {
                this.ask_new_in(&entry, true, window, cx);
            }))
            .item(command("Reveal in File Explorer", None, |this, entry, _, cx| {
                this.setup.dialogs.clone().show_in_explorer(&entry.path, cx);
            }));
        if entry.folder {
            menu = menu.item(command("Find in This Folder", None, |this, entry, window, cx| {
                this.find_in_folder(entry.path, window, cx);
            }));
        }
        menu = menu.separator();
        if !top {
            menu = menu
                .item(command("Cut", Some(Box::new(CutFile)), |this, entry, _, cx| {
                    this.clip(entry.path, true, cx);
                }))
                .item(command("Copy", Some(Box::new(CopyFile)), |this, entry, _, cx| {
                    this.clip(entry.path, false, cx);
                }));
        }
        let paste = command("Paste", Some(Box::new(PasteFile)), |this, entry, window, cx| {
            if let Some(folder) = this.folder_of_row(Some(&entry)) {
                this.paste_into(folder, window, cx);
            }
        });
        menu = menu
            .item(paste.disabled(self.files.clip.is_none()))
            .separator()
            .item(command("Copy Path", None, |_, entry, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(entry.path.display().to_string()));
            }));
        if top {
            return menu;
        }
        menu.separator()
            .item(command("Rename", Some(Box::new(Rename)), |this, entry, window, cx| {
                this.ask_file_name(Naming::Old(entry), window, cx);
            }))
            .item(command("Delete", Some(Box::new(DeleteFile)), Self::ask_delete))
    }

    /// New File and New Folder in the menu of a row.
    fn ask_new_in(&mut self, entry: &Entry, folder: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(parent) = self.folder_of_row(Some(entry)) {
            self.ask_file_name(Naming::New(parent, folder), window, cx);
        }
    }
}
