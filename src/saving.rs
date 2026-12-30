//! Reading and writing the open files: saving, changes of another program, encodings, the local history beside the
//! code, and the session that brings everything back (design D3 to D11 and D13 of `files-and-session`).

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::component::diff::{DiffFile, DiffState};
use gpui_kit::component::input::RopeExt;
use gpui_kit::*;
use serde_json::json;

use super::tabs::{FormatStep, Tab};
use super::{Ide, LeftTab, Panel, RightTab, Status};
use crate::files::{
    Declared, Encoding, Format, OnDisk, Stamp, Unfit, Unopened, assumed, choose_encoding, declare, decode, encode,
    hash, is_basic, is_include_file, name_of, read_to_open, same_path,
};
use crate::history::{self, Version};
use crate::lsp_client::file_uri;
use crate::menus::{
    ConvertToCp437, ConvertToUtf8, ReadAsCp437, ReadAsUtf8, SaveAll, SaveProgram, SaveProgramAs, ShowHistory,
};
use crate::session::{State, TabState, WindowPlace};

/// How long the server is waited for when it is asked for a file's encoding, before the file opens without it.
const DECLARED_WAIT: Duration = Duration::from_millis(500);

/// Unsaved text is written this long after the last change,
const PAUSE: Duration = Duration::from_secs(1);
/// and never later than this after the first.
const LONGEST: Duration = Duration::from_secs(5);

/// A row of the list of versions.
pub enum Row {
    /// The file as another program wrote it, while the user has not chosen.
    Disk(Vec<u8>),
    /// A version of the history.
    Version(Version),
}

/// The history of the file in front, in the right panel.
pub struct Versions {
    /// The number of the tab it is about.
    tab: u64,
    /// The versions, the newest first.
    pub rows: Vec<Row>,
    /// The index of the chosen one, and its text.
    pub chosen: Option<(usize, String)>,
    /// What differs between it and the editor's text; `None` when nothing does.
    pub difference: Option<Entity<DiffState>>,
}

/// Why the file of a tab may not be written.
enum Kept {
    /// It was changed here and by another program.
    Conflict,
    /// Another program changed it, and it would not open now.
    Unopened(Unopened),
}

impl Ide {
    /// Asks the server how the file `path` is declared; `None` when there is no server, and for plain text. The answer
    /// is `None` for a server that does not know the request or does not answer in time.
    pub(super) fn ask_declared(&self, path: &Path, cx: &App) -> Option<Task<Option<Declared>>> {
        let client = self.client.as_ref().filter(|_| is_basic(path))?;
        let answer = client.request("qb64rust/declaredEncoding", json!({ "uri": file_uri(path) }));
        let wait = cx.background_executor().timer(DECLARED_WAIT);
        let answered = async move { Declared::from_answer(&answer.recv().await.ok()?.ok()?) };
        let late = async move {
            wait.await;
            None
        };
        Some(cx.background_spawn(smol::future::or(answered, late)))
    }

    /// The text of a tab changed. What the IDE changed itself is dealt with where it did so. The answer is whether
    /// there was a change not seen yet.
    pub(super) fn text_changed(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(ix) = self.index_of(id) else { return false };
        let tab = &mut self.tabs[ix];
        let text = tab.editor.read(cx).value();
        if text == tab.seen {
            return false;
        }
        self.cursor_after_undo(ix, cx);
        let before = self.take_text(ix, window, cx);
        let tab = &mut self.tabs[ix];
        // Undo and Redo over a change of the format change the format too.
        let format = tab.steps.iter().rev().find_map(|step| {
            let undone = step.after.0 == before && step.before.0 == text && step.after.1 == tab.format;
            let redone = step.before.0 == before && step.after.0 == text && step.before.1 == tab.format;
            if undone {
                Some(step.before.1)
            } else {
                redone.then_some(step.after.1)
            }
        });
        if let Some(format) = format {
            tab.format = format;
            if let Some(document) = &tab.document {
                document.set_encoding(format.encoding);
            }
        }
        if let Some(document) = &tab.document {
            document.sync(&text);
        }
        if ix == self.front && matches!(self.status, Status::Note(_) | Status::Problem(_)) {
            self.status = self.live_status();
        }
        self.close_anyway = false;
        if self.tabs[ix].edited() {
            self.keep_tab(id, cx);
        }
        self.declare_new(id, window, cx);
        self.keep_soon(cx);
        cx.notify();
        true
    }

    /// Takes the text of a tab's editor as the one last seen, and moves the breakpoints with their lines. Gives the text
    /// before it.
    fn take_text(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> SharedString {
        let tab = &mut self.tabs[ix];
        let text = tab.editor.read(cx).value();
        let before = std::mem::replace(&mut tab.seen, text);
        let marks = self.breakpoints.of(&tab.path).len();
        self.breakpoints.text_changed(&tab.path, &before, &tab.seen);
        if self.breakpoints.of(&tab.path).len() != marks {
            let path = tab.path.clone();
            self.breakpoints_changed(&path, window, cx);
        }
        before
    }

    /// Puts the line that declares UTF-8 first in a new program that has just got a character above 127, when nothing
    /// declares its encoding (design D8a).
    fn declare_new(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = |tab: &Tab| tab.fresh && !tab.declared_line && !tab.seen.is_ascii();
        let Some(tab) = self.index_of(id).map(|ix| &self.tabs[ix]).filter(|tab| wanted(tab)) else {
            return;
        };
        let Some(answer) = self.ask_declared(&tab.path, cx) else {
            self.add_declaration(id, window, cx);
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            let declared = answer.await.is_some_and(|d| d.declared);
            let _ = this.update_in(cx, |this, window, cx| {
                let still = this.index_of(id).is_some_and(|ix| wanted(&this.tabs[ix]));
                if still && !declared {
                    this.add_declaration(id, window, cx);
                }
            });
        })
        .detach();
    }

    /// Adds the line, as one step of Undo, with the cursor staying at its character.
    fn add_declaration(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.index_of(id) else { return };
        let tab = &mut self.tabs[ix];
        tab.declared_line = true;
        let line = if is_include_file(&tab.path) {
            "'$ENCODING:UTF8"
        } else {
            "$STRINGS:UTF8"
        };
        let first = tab.seen.chars().find(|c| !c.is_ascii()).unwrap_or(' ');
        tab.editor.update(cx, |state, cx| {
            let cursor = state.cursor();
            state.set_selected_range(0..0, cx);
            state.insert(format!("{line}\n"), window, cx);
            let cursor = cursor + line.len() + 1;
            state.set_selected_range(cursor..cursor, cx);
        });
        self.take_text(ix, window, cx);
        let tab = &self.tabs[ix];
        if let Some(document) = &tab.document {
            document.sync(&tab.seen);
        }
        let name = tab.name();
        self.say(
            Status::Note(format!(
                "{line} was added as the first line of {name}, because it holds `{first}`"
            )),
            cx,
        );
    }

    /// Ctrl+S: saves the file in front, asking for a place the first time.
    pub(super) fn save_program(&mut self, _: &SaveProgram, window: &mut Window, cx: &mut Context<Self>) {
        self.save_tab(self.tab().id, window, cx).detach();
    }

    /// File, Save As: asks where, always, starting in the program's folder or, for a program never saved, in
    /// Documents. The old file is left as it was.
    pub(super) fn save_program_as(&mut self, _: &SaveProgramAs, window: &mut Window, cx: &mut Context<Self>) {
        self.save_tab_as(self.tab().id, window, cx).detach();
    }

    /// File, Save All: saves each named file with unsaved changes. It asks nothing.
    pub(super) fn save_all(&mut self, _: &SaveAll, window: &mut Window, cx: &mut Context<Self>) {
        let changed: Vec<u64> = self
            .tabs
            .iter()
            .filter(|tab| tab.named && tab.changed())
            .map(|tab| tab.id)
            .collect();
        let mut failed = None;
        for id in changed {
            if !self.write(id, window, cx) {
                failed.get_or_insert((id, self.status.clone()));
            }
        }
        // The next file's save must not hide that one was not saved.
        if let Some((id, failed)) = failed {
            if let Some(ix) = self.index_of(id).filter(|ix| *ix != self.front) {
                self.bring_to_front(ix, window, cx);
            }
            self.say(failed, cx);
        }
    }

    /// Saves a tab, asking for a place when it has none. The answer is whether it was written.
    pub(super) fn save_tab(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) -> Task<bool> {
        match self.index_of(id) {
            Some(ix) if self.tabs[ix].named => Task::ready(self.write(id, window, cx)),
            Some(_) => self.save_tab_as(id, window, cx),
            None => Task::ready(false),
        }
    }

    /// Asks where to save a tab, then writes it there and makes that file the tab's. The answer is whether it was
    /// written.
    fn save_tab_as(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) -> Task<bool> {
        let Some(ix) = self.index_of(id) else {
            return Task::ready(false);
        };
        let tab = &self.tabs[ix];
        let (folder, name) = match (tab.named, tab.path.parent()) {
            (true, Some(folder)) => (folder.to_path_buf(), name_of(&tab.path)),
            _ => (self.setup.documents.clone(), "program.bas".to_string()),
        };
        let chosen = self.setup.dialogs.save_path(&folder, &name, cx);
        cx.spawn_in(window, async move |this, cx| {
            let mut path = match chosen.await {
                Ok(Some(path)) => path,
                Ok(None) => return false,
                Err(error) => {
                    let _ = this.update(cx, |this, cx| this.dialog_failed(&error, cx));
                    return false;
                }
            };
            // Windows hides extensions, so a name is easily typed without one. A file already there was chosen as it is.
            if let Some(extension) = Path::new(&name).extension()
                && path.extension().is_none()
                && !path.exists()
            {
                path.set_extension(extension);
                // The dialog asked about the name as typed, not about this one.
                if path.exists() {
                    let taken = name_of(&path);
                    let why =
                        format!("Nothing was saved: {taken} exists already. To replace it, choose {taken} itself");
                    let _ = this.update(cx, |this, cx| this.say(Status::Problem(why), cx));
                    return false;
                }
            }
            // The folder may be a project that chose an encoding, which a new program takes.
            let Ok(declared) = this.update(cx, |this, cx| this.ask_declared(&path, cx)) else {
                return false;
            };
            let declared = match declared {
                Some(answer) => answer.await,
                None => None,
            };
            this.update_in(cx, |this, window, cx| this.write_as(id, path, declared, window, cx))
                .unwrap_or(false)
        })
    }

    /// Writes a tab to the new file `path`, which becomes the tab's only once it is written; a failed write leaves
    /// the tab where it was.
    fn write_as(
        &mut self,
        id: u64,
        path: PathBuf,
        declared: Option<Declared>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(ix) = self.index_of(id) else { return false };
        if self.tab_of(&path).is_some_and(|other| other != ix) {
            let name = name_of(&path);
            self.say(
                Status::Problem(format!("{name} is open in another tab; close it before saving over it")),
                cx,
            );
            return false;
        }
        let tab = &self.tabs[ix];
        let declared = declared.or(assumed(&path));
        let chosen = declared.filter(|d| d.declared && tab.fresh);
        let new_kind = tab.is_basic() != is_basic(&path);
        let text = tab.seen.clone();
        let encoding = match chosen {
            Some(declared) => declared.encoding,
            // Text whose bytes do not show its encoding takes the one it would open in.
            None if new_kind && !tab.fresh && !tab.format.mark && text.is_ascii() => {
                choose_encoding(text.as_bytes(), declared)
            }
            None => tab.format.encoding,
        };
        let format = Format { encoding, ..tab.format };
        let Some(bytes) = self.encoded(&path, &text, format, cx) else {
            return false;
        };
        let mut unkept = None;
        if let (Ok(old), Some(stamp)) = (std::fs::read(&path), Stamp::of(&path)) {
            let encoding = choose_encoding(&old, declared);
            unkept = self.add_version(&path, &old, encoding, stamp.milliseconds());
        }
        if let Err(error) = std::fs::write(&path, &bytes) {
            self.say(
                Status::Problem(format!("{} could not be saved: {error}", path.display())),
                cx,
            );
            return false;
        }
        unkept = self
            .add_version(&path, &bytes, format.encoding, history::now())
            .or(unkept);
        self.places.renamed(&self.tabs[ix].path, &path);
        self.move_run_options(ix, &path, cx);
        let tab = &mut self.tabs[ix];
        let old = tab.path.clone();
        if !same_path(&tab.path, &path) {
            self.breakpoints.saved_as(&tab.path, &path, tab.named);
            // The old file is as it was last saved.
            self.breakpoints.text_changed(&tab.path, &tab.seen, &tab.saved.0);
        }
        tab.path.clone_from(&path);
        tab.named = true;
        tab.scratch = false;
        tab.declared = declared;
        tab.fresh &= chosen.is_none();
        tab.format = format;
        tab.program = None;
        if new_kind {
            self.change_kind(ix, window, cx);
            self.tabs[ix].declared = declared;
        } else if let Some(document) = &tab.document {
            document.open(file_uri(&path), format.encoding, &text);
        }
        if !same_path(&old, &path) {
            self.breakpoints_changed(&old, window, cx);
            self.breakpoints_changed(&path, window, cx);
        }
        self.remember_recent(&path);
        self.written(ix, &bytes, unkept, cx);
        true
    }

    /// The bytes of a text for the file `path`, or `None` when its encoding does not hold a character of it. The
    /// status line then names the character.
    fn encoded(&mut self, path: &Path, text: &str, format: Format, cx: &mut Context<Self>) -> Option<Vec<u8>> {
        match encode(text, format) {
            Ok(bytes) => Some(bytes),
            Err(Unfit { character, line }) => {
                let (name, encoding) = (name_of(path), format.encoding.name());
                self.say(
                    Status::Problem(format!(
                        "{name} was not saved: `{character}` on line {line} is not in {encoding}. File, Encoding, \
                         Convert to UTF-8 allows it"
                    )),
                    cx,
                );
                None
            }
        }
    }

    /// Writes a tab's text to its file, and says in the status line why when it could not. A program never saved goes
    /// to its file in the temporary folder. Nothing is written over another program's change.
    pub(super) fn write(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // The editor tells of a change a moment later; a key pressed right after it must not save the text before it.
        self.text_changed(id, window, cx);
        let Some(ix) = self.index_of(id) else { return false };
        if !self.tabs[ix].named {
            return self.write_unnamed(ix, cx);
        }
        match self.look_at_disk(ix, window, cx) {
            Ok(()) => {}
            Err(Kept::Conflict) => {
                // The choices are shown above the code of the tab in front.
                if ix != self.front {
                    self.bring_to_front(ix, window, cx);
                }
                self.say_conflict(ix, cx);
                return false;
            }
            Err(Kept::Unopened(why)) => {
                let (name, why) = (self.tabs[ix].name(), why.says(&self.tabs[ix].path));
                self.say(
                    Status::Problem(format!(
                        "{name} was not saved: another program changed it, and now {why}"
                    )),
                    cx,
                );
                return false;
            }
        }
        let tab = &self.tabs[ix];
        let (path, text, format, before) = (tab.path.clone(), tab.seen.clone(), tab.format, tab.saved.1);
        let Some(bytes) = self.encoded(&path, &text, format, cx) else {
            return false;
        };
        let mut unkept = None;
        if self.tabs[ix].missing || hash(&bytes) != self.tabs[ix].disk {
            if let (Ok(old), Some(stamp)) = (std::fs::read(&path), Stamp::of(&path)) {
                unkept = self.add_version(&path, &old, before.encoding, stamp.milliseconds());
            }
            if let Err(error) = std::fs::write(&path, &bytes) {
                self.say(
                    Status::Problem(format!("{} could not be saved: {error}", path.display())),
                    cx,
                );
                return false;
            }
            unkept = self
                .add_version(&path, &bytes, format.encoding, history::now())
                .or(unkept);
        }
        self.written(ix, &bytes, unkept, cx);
        true
    }

    /// Writes a program never saved to its file in the temporary folder, where it is built.
    fn write_unnamed(&mut self, ix: usize, cx: &mut Context<Self>) -> bool {
        let tab = &self.tabs[ix];
        let path = tab.path.clone();
        let Some(bytes) = self.encoded(&path, &tab.seen.clone(), tab.format, cx) else {
            return false;
        };
        let folder = path.parent().map_or(Ok(()), std::fs::create_dir_all);
        if let Err(error) = folder.and_then(|()| std::fs::write(&path, &bytes)) {
            self.say(
                Status::Problem(format!("{} could not be saved: {error}", path.display())),
                cx,
            );
            return false;
        }
        if let Some(document) = &self.tabs[ix].document {
            document.sync(&self.tabs[ix].seen);
            document.saved();
        }
        true
    }

    /// Notes that a tab's file holds `bytes`, its text. `unkept` is why the history has no version of it.
    fn written(&mut self, ix: usize, bytes: &[u8], unkept: Option<String>, cx: &mut Context<Self>) {
        let tab = &mut self.tabs[ix];
        tab.saved = (tab.seen.clone(), tab.format);
        tab.saved_unknown = false;
        tab.disk = hash(bytes);
        tab.stamp = Stamp::of(&tab.path);
        tab.missing = false;
        tab.looked = false;
        // Save As leaves the file that another program changed, and the question about it.
        tab.conflict = None;
        // After a conversion the declaration of before would misread the file when it is loaded again.
        if let Some(declared) = tab.declared.as_mut().filter(|d| d.declared) {
            declared.encoding = tab.format.encoding;
        }
        if let Some(document) = &tab.document {
            document.sync(&tab.seen);
            document.saved();
        }
        let name = tab.name();
        if matches!(self.status, Status::Note(_) | Status::Problem(_)) {
            self.status = self.live_status();
        }
        if let Some(why) = unkept {
            self.status = Status::Problem(format!("{name} was saved, but no version of it was kept: {why}"));
        }
        self.show_versions(cx);
        self.files_may_have_changed(cx);
        self.keep_soon(cx);
        cx.notify();
    }

    /// Adds a version to a file's history; gives why when it could not be kept.
    pub(super) fn add_version(&self, path: &Path, bytes: &[u8], encoding: Encoding, time: i64) -> Option<String> {
        self.history
            .add(path, bytes, encoding, time)
            .err()
            .map(|error| error.to_string())
    }

    /// Looks whether another program changed the file of a tab. The error is why the file may not be written: one
    /// changed on both sides may not until the user has chosen (design D6).
    fn look_at_disk(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> Result<(), Kept> {
        let tab = &mut self.tabs[ix];
        if !tab.named {
            return Ok(());
        }
        let stamp = Stamp::of(&tab.path);
        if tab.conflict.is_some() {
            return Err(Kept::Conflict);
        }
        if stamp == tab.stamp {
            return Ok(());
        }
        if stamp.is_none() {
            tab.stamp = None;
            if !std::mem::replace(&mut tab.missing, true) {
                let note = format!("{} is no longer on disk; Save writes it again", tab.name());
                self.say(Status::Note(note), cx);
            }
            return Ok(());
        }
        // A file that would not open now is looked at again next time, and not written over until then.
        let bytes = match read_to_open(&tab.path) {
            Ok(file) => file.bytes,
            Err(why) => {
                // What is there now is not this text, so only the tab holds it.
                tab.missing |= matches!(why, Unopened::NotText | Unopened::TooLarge(_));
                return Err(Kept::Unopened(why));
            }
        };
        tab.stamp = stamp;
        tab.missing = false;
        if hash(&bytes) == tab.disk {
            if std::mem::take(&mut tab.saved_unknown) {
                let (saved, format) = decode(&bytes, tab.saved.1.encoding);
                tab.saved = (saved.into(), format);
            }
            cx.notify();
            return Ok(());
        }
        if encode(&tab.seen, tab.format).as_ref() == Ok(&bytes) {
            tab.saved = (tab.seen.clone(), tab.format);
            tab.saved_unknown = false;
            tab.disk = hash(&bytes);
            cx.notify();
            return Ok(());
        }
        if tab.changed() {
            tab.conflict = Some(bytes);
            self.say_conflict(ix, cx);
            return Err(Kept::Conflict);
        }
        let name = tab.name();
        self.reload(ix, &bytes, window, cx);
        self.say(
            Status::Note(format!("{name} was changed by another program and is loaded again")),
            cx,
        );
        Ok(())
    }

    /// Says that a file was changed on both sides.
    fn say_conflict(&mut self, ix: usize, cx: &mut Context<Self>) {
        let name = self.tabs[ix].name();
        self.say(
            Status::Problem(format!(
                "{name} was changed here and by another program; choose above the code which to keep"
            )),
            cx,
        );
    }

    /// The window became active: looks at every open file, since another program may have written them.
    pub(crate) fn look_at_disks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for ix in 0..self.tabs.len() {
            if self.tabs[ix].conflict.is_some() {
                continue;
            }
            // One that cannot be read may be so for a moment only, while the other program writes it.
            if let Err(Kept::Unopened(why @ (Unopened::NotText | Unopened::TooLarge(_)))) =
                self.look_at_disk(ix, window, cx)
            {
                let (name, why) = (self.tabs[ix].name(), why.says(&self.tabs[ix].path));
                self.say(
                    Status::Problem(format!(
                        "Another program changed {name}, which keeps its text here: {why}"
                    )),
                    cx,
                );
            }
        }
        self.recent_files = self.recent.list();
        self.closed_texts.clear();
        self.files_may_have_changed(cx);
        self.show_versions(cx);
    }

    /// Shows `bytes`, the file of a tab as it is on disk now, in the place of the text. Undo brings the text back.
    fn reload(&mut self, ix: usize, bytes: &[u8], window: &mut Window, cx: &mut Context<Self>) {
        let (text, format) = decode(bytes, choose_encoding(bytes, self.tabs[ix].declared));
        self.change(ix, &text, format, 0, window, cx);
        let tab = &mut self.tabs[ix];
        tab.saved = (tab.seen.clone(), format);
        tab.saved_unknown = false;
        tab.disk = hash(bytes);
        self.keep_soon(cx);
    }

    /// Gives a tab another text and format as one step of Undo. The cursor stays on its line, `down` lines further.
    fn change(
        &mut self,
        ix: usize,
        text: &str,
        format: Format,
        down: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        /// The most steps remembered; Undo further back leaves the format as it is.
        const STEPS: usize = 8;
        let tab = &mut self.tabs[ix];
        let before = (tab.seen.clone(), tab.format);
        tab.format = format;
        if tab.seen != text {
            tab.editor.update(cx, |state, cx| {
                let mut position = state.cursor_position();
                position.line += down;
                let scroll = state.scroll_y_f64();
                state.replace_all(text.to_string(), window, cx);
                let last = u32::try_from(state.text().lines_len().saturating_sub(1)).unwrap_or(u32::MAX);
                position.line = position.line.min(last);
                let offset = state.text().position_to_offset(&position);
                state.set_selected_range(offset..offset, cx);
                state.set_scroll_y_f64(scroll, cx);
            });
            self.take_text(ix, window, cx);
            let tab = &mut self.tabs[ix];
            tab.steps.push(FormatStep {
                before,
                after: (tab.seen.clone(), format),
            });
            let over = tab.steps.len().saturating_sub(STEPS);
            tab.steps.drain(..over);
        }
        let tab = &self.tabs[ix];
        if let Some(document) = &tab.document {
            document.set_encoding(format.encoding);
            document.sync(&tab.seen);
        }
        self.show_difference(cx);
    }

    /// Above the code, "Keep mine": the editor's text stays, the other program's goes to the history, and the next
    /// save writes over it.
    pub(super) fn keep_mine(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ix = self.front;
        let Some(bytes) = self.tabs[ix].conflict.take() else {
            return;
        };
        let encoding = choose_encoding(&bytes, self.tabs[ix].declared);
        let time = Stamp::of(&self.tabs[ix].path).map_or_else(history::now, |stamp| stamp.milliseconds());
        let path = self.tabs[ix].path.clone();
        let unkept = self.add_version(&path, &bytes, encoding, time);
        let (text, format) = decode(&bytes, encoding);
        let tab = &mut self.tabs[ix];
        tab.saved = (text.into(), format);
        tab.saved_unknown = false;
        tab.disk = hash(&bytes);
        self.chosen(unkept, window, cx);
    }

    /// Above the code, "Load the file": the file on disk is shown, and the editor's text goes to the history.
    pub(super) fn load_from_disk(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ix = self.front;
        let Some(bytes) = self.tabs[ix].conflict.take() else {
            return;
        };
        let tab = &self.tabs[ix];
        let (path, text, format) = (tab.path.clone(), tab.seen.clone(), tab.format);
        let unkept = match encode(&text, format) {
            Ok(mine) => self.add_version(&path, &mine, format.encoding, history::now()),
            // A character the file could not hold is kept all the same.
            Err(_) => self.add_version(&path, text.as_bytes(), Encoding::Utf8, history::now()),
        };
        self.reload(ix, &bytes, window, cx);
        self.chosen(unkept, window, cx);
    }

    /// Ends the question above the code. `unkept` is why the text not chosen is not in the history.
    fn chosen(&mut self, unkept: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.status = match unkept {
            Some(why) => Status::Problem(format!("The other text is not in the history: {why}")),
            None => self.live_status(),
        };
        self.show_versions(cx);
        self.keep_soon(cx);
        self.tab().editor.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// Above the code, "Compare": the file on disk beside the editor's text, in the History tab.
    pub(super) fn compare_with_disk(&mut self, cx: &mut Context<Self>) {
        self.open_right(RightTab::History, cx);
        if matches!(self.versions.as_ref().and_then(|v| v.rows.first()), Some(Row::Disk(_))) {
            self.choose_version(0, cx);
        }
    }

    /// File, Encoding, Read Again as Code Page 437.
    pub(super) fn read_as_cp437(&mut self, _: &ReadAsCp437, window: &mut Window, cx: &mut Context<Self>) {
        self.read_again(Encoding::Cp437, window, cx);
    }

    /// File, Encoding, Read Again as UTF-8.
    pub(super) fn read_as_utf8(&mut self, _: &ReadAsUtf8, window: &mut Window, cx: &mut Context<Self>) {
        self.read_again(Encoding::Utf8, window, cx);
    }

    /// Whether the file in front can be read again: it has a file and no unsaved changes.
    pub(super) fn can_read_again(&self) -> bool {
        self.tab().named && !self.tab().changed()
    }

    /// Reads the file in front again in `encoding`. It is opening the file anew, so Undo starts anew too.
    fn read_again(&mut self, encoding: Encoding, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_read_again() {
            return;
        }
        let ix = self.front;
        let (path, name) = (self.tabs[ix].path.clone(), self.tabs[ix].name());
        let OnDisk { bytes, stamp } = match OnDisk::read(&path) {
            Ok(file) => file,
            Err(error) => {
                self.say(Status::Problem(format!("{name} could not be read: {error}")), cx);
                return;
            }
        };
        let (text, format) = decode(&bytes, encoding);
        if format.encoding != encoding {
            self.say(Status::Problem(format!("{name} is not valid {}", encoding.name())), cx);
            return;
        }
        let line = self.here(cx).line;
        let tab = &mut self.tabs[ix];
        tab.editor.update(cx, |state, cx| state.set_value(text, window, cx));
        self.take_text(ix, window, cx);
        let tab = &mut self.tabs[ix];
        tab.format = format;
        tab.saved = (tab.seen.clone(), format);
        tab.disk = hash(&bytes);
        tab.stamp = stamp;
        tab.steps.clear();
        if let Some(document) = &tab.document {
            document.set_encoding(encoding);
            document.sync(&tab.seen);
        }
        self.put_cursor((line, 0), window, cx);
        self.status = self.live_status();
        self.show_difference(cx);
        self.keep_soon(cx);
        cx.notify();
    }

    /// File, Encoding, Convert to UTF-8.
    pub(super) fn convert_to_utf8(&mut self, _: &ConvertToUtf8, window: &mut Window, cx: &mut Context<Self>) {
        self.convert(Encoding::Utf8, window, cx);
    }

    /// File, Encoding, Convert to Code Page 437.
    pub(super) fn convert_to_cp437(&mut self, _: &ConvertToCp437, window: &mut Window, cx: &mut Context<Self>) {
        self.convert(Encoding::Cp437, window, cx);
    }

    /// Makes the next save write the file in front in `encoding`, after asking the server whether that is declared.
    fn convert(&mut self, encoding: Encoding, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.tab();
        if tab.format.encoding == encoding {
            return;
        }
        let id = tab.id;
        let Some(answer) = self.ask_declared(&tab.path, cx) else {
            self.convert_tab(id, encoding, None, window, cx);
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            let declared = answer.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.convert_tab(id, encoding, declared, window, cx);
            });
        })
        .detach();
    }

    /// Converts a tab to `encoding`. A BASIC file says so in its first line unless `declared` already does. A character
    /// that would be lost changes nothing.
    fn convert_tab(
        &mut self,
        id: u64,
        encoding: Encoding,
        declared: Option<Declared>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.index_of(id) else { return };
        let tab = &self.tabs[ix];
        let (name, text) = (tab.name(), tab.seen.clone());
        let format = Format {
            encoding,
            ending: tab.format.ending,
            mark: false,
        };
        if let Err(Unfit { character, line }) = encode(&text, format) {
            self.say(
                Status::Problem(format!(
                    "{name} was not converted: `{character}` on line {line} is not in {}",
                    encoding.name()
                )),
                cx,
            );
            return;
        }
        let is_declared = declared.is_some_and(|d| d.declared && d.encoding == encoding);
        let new = if is_declared || !tab.is_basic() {
            text.to_string()
        } else {
            declare(&text, encoding)
        };
        let down = u32::from(new.lines().count() > text.lines().count());
        self.change(ix, &new, format, down, window, cx);
        self.tabs[ix].fresh = false;
        self.say(
            Status::Note(format!("{name} is {} now; Save writes it so", encoding.name())),
            cx,
        );
        self.keep_soon(cx);
    }

    /// The server found the program of a file. The program's strings may decide the file's encoding, so a file with
    /// ASCII only, whose bytes do not show it, asks again.
    pub(super) fn encoding_may_have_changed(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(tab) = self.index_of(id).map(|ix| &self.tabs[ix]) else {
            return;
        };
        if !tab.named || tab.fresh || !tab.seen.is_ascii() {
            return;
        }
        let Some(answer) = self.ask_declared(&tab.path, cx) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let Some(declared) = answer.await else { return };
            let _ = this.update(cx, |this, cx| {
                let Some(ix) = this.index_of(id) else { return };
                let tab = &mut this.tabs[ix];
                tab.declared = Some(declared);
                if declared.declared && tab.seen.is_ascii() && tab.format == tab.saved.1 {
                    tab.format.encoding = declared.encoding;
                    tab.saved.1.encoding = declared.encoding;
                    if let Some(document) = &tab.document {
                        document.set_encoding(declared.encoding);
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// File, History of This File.
    pub(super) fn show_history(&mut self, _: &ShowHistory, _window: &mut Window, cx: &mut Context<Self>) {
        self.open_right(RightTab::History, cx);
    }

    /// Lists the versions of the file in front, when the History tab is shown. The chosen one stays chosen.
    pub(super) fn show_versions(&mut self, cx: &mut Context<Self>) {
        if !self.is_open(Panel::Right) || self.right_tab != RightTab::History {
            return;
        }
        let tab = self.tab();
        let mut rows: Vec<Row> = tab.conflict.iter().cloned().map(Row::Disk).collect();
        if tab.named {
            rows.extend(self.history.versions(&tab.path).into_iter().map(Row::Version));
        }
        let same = |a: &Row, b: &Row| match (a, b) {
            (Row::Disk(_), Row::Disk(_)) => true,
            (Row::Version(a), Row::Version(b)) => a.time == b.time,
            _ => false,
        };
        let id = tab.id;
        let old = self.versions.take().filter(|old| old.tab == id);
        let chosen = old.and_then(|old| {
            let (ix, text) = old.chosen?;
            let now = rows.iter().position(|row| same(row, &old.rows[ix]))?;
            Some((now, text))
        });
        self.versions = Some(Versions {
            tab: id,
            rows,
            chosen,
            difference: None,
        });
        self.show_difference(cx);
        cx.notify();
    }

    /// Chooses a version in the list, and shows what differs between it and the editor's text.
    pub(super) fn choose_version(&mut self, ix: usize, cx: &mut Context<Self>) {
        let declared = self.tab().declared;
        let Some(versions) = &mut self.versions else { return };
        let text = match versions.rows.get(ix) {
            Some(Row::Disk(bytes)) => Ok(decode(bytes, choose_encoding(bytes, declared)).0),
            Some(Row::Version(version)) => version.read().map(|bytes| decode(&bytes, version.encoding).0),
            None => return,
        };
        match text {
            Ok(text) => versions.chosen = Some((ix, text)),
            Err(error) => {
                versions.chosen = None;
                self.say(Status::Problem(format!("This version could not be read: {error}")), cx);
            }
        }
        self.show_difference(cx);
        cx.notify();
    }

    /// Makes the difference between the chosen version and the editor's text anew.
    pub(super) fn show_difference(&mut self, cx: &mut Context<Self>) {
        if !self.is_open(Panel::Right) || self.right_tab != RightTab::History {
            return;
        }
        let new = self.tab().seen.clone();
        let Some(versions) = &mut self.versions else { return };
        let patch = versions.chosen.as_ref().map(|(_, old)| history::patch(old, &new));
        let files = patch.and_then(|patch| DiffFile::parse(&patch).ok()).unwrap_or_default();
        versions.difference = match (files.is_empty(), &versions.difference) {
            (true, _) => None,
            (false, Some(shown)) => {
                shown.update(cx, |state, cx| state.set_files(files, cx));
                Some(shown.clone())
            }
            (false, None) => Some(cx.new(|cx| DiffState::new(files, cx))),
        };
    }

    /// Restore: puts the chosen version in the editor as one change that Undo takes back. The file is not written.
    pub(super) fn restore_version(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, text)) = self.versions.as_ref().and_then(|v| v.chosen.clone()) else {
            return;
        };
        let format = self.tab().format;
        self.change(self.front, &text, format, 0, window, cx);
        self.tab().editor.focus_handle(cx).focus(window, cx);
        self.keep_soon(cx);
        cx.notify();
    }

    /// Keeps the session soon: a second after the last change, and five seconds after the first at the latest.
    pub(super) fn keep_soon(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let first = *self.first_change.get_or_insert(now);
        let wait = PAUSE.min((first + LONGEST).saturating_duration_since(now));
        let timer = cx.background_executor().timer(wait);
        self.keeping = Some(cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |this, cx| {
                this.keep(cx);
                this.show_difference(cx);
                cx.notify();
            });
        }));
    }

    /// Writes the scratch program, if the tab is that and has changed. A file that another program changed meanwhile
    /// is not written over: the text is then unsaved, as in any file, until the user has chosen.
    pub(super) fn keep_scratch(&mut self, ix: usize, cx: &mut Context<Self>) {
        let tab = &mut self.tabs[ix];
        let unchanged = tab.seen == tab.saved.0 && tab.format == tab.saved.1;
        if !tab.scratch || unchanged || tab.conflict.is_some() || Stamp::of(&tab.path) != tab.stamp {
            return;
        }
        let Ok(bytes) = encode(&tab.seen, tab.format) else {
            return;
        };
        // The session keeps no copy of it, so a crash must not leave half of it.
        match crate::files::write_whole(&tab.path, &bytes) {
            Ok(()) => {
                tab.saved = (tab.seen.clone(), tab.format);
                tab.disk = hash(&bytes);
                tab.stamp = Stamp::of(&tab.path);
            }
            Err(error) => self.say(
                Status::Problem(format!("The scratch program could not be saved: {error}")),
                cx,
            ),
        }
    }

    /// Writes the session and the unsaved texts now. `false` when there is unsaved text that could not be kept.
    pub(super) fn keep(&mut self, cx: &mut Context<Self>) -> bool {
        self.first_change = None;
        self.note_panel_sizes(cx);
        for ix in 0..self.tabs.len() {
            self.keep_scratch(ix, cx);
        }
        if let Err(error) = self.breakpoints.keep() {
            let why = format!("The breakpoints could not be kept for the next start: {error}");
            self.say(Status::Problem(why), cx);
        }
        // With Run and Debug in front the debugger has opened the panel, so what was there before the stop counts.
        let left_open = match self.before_stop {
            Some(((before, _), _)) if self.left_tab == LeftTab::Debug => self.left_open && before,
            _ => self.left_open,
        };
        let mut state = State {
            front: self.front,
            closed: self.closed.clone(),
            window: self.window_place,
            panels: self.panel_sizes,
            left_closed: !left_open,
            outline_open: self.outline_open,
            folder: self.files.folder.opened().map(Path::to_path_buf),
            ..State::default()
        };
        let mut texts = Vec::new();
        for tab in &self.tabs {
            let editor = tab.editor.read(cx);
            let position = editor.cursor_position();
            state.tabs.push(TabState {
                path: tab.path.clone(),
                named: tab.named,
                fresh: tab.fresh,
                started: tab.started,
                declared: tab.declared_line,
                looked: tab.looked,
                format: tab.format,
                saved_format: tab.saved.1,
                disk: tab.disk.clone(),
                line: position.line,
                column: position.character,
                scroll: tab.scroll.unwrap_or_else(|| editor.scroll_y_f64()),
                unsaved: tab.unsaved.clone(),
            });
            texts.push((tab.changed() || !tab.named).then(|| tab.seen.to_string()));
        }
        match self.session.keep(state, texts) {
            Ok(names) => {
                for (tab, name) in self.tabs.iter_mut().zip(names) {
                    tab.unsaved = name;
                }
                true
            }
            Err(error) => {
                let changed: Vec<String> = self.tabs.iter().filter(|t| t.changed()).map(Tab::name).collect();
                if changed.is_empty() {
                    return true;
                }
                let names = changed.join(", ");
                self.say(
                    Status::Problem(format!("The changes to {names} could not be kept: {error}")),
                    cx,
                );
                false
            }
        }
    }

    /// Whether the window may close now. It never asks; it stops once when unsaved text could not be kept.
    pub(super) fn may_close(&mut self, cx: &mut Context<Self>) -> bool {
        let may = self.keep(cx) || std::mem::replace(&mut self.close_anyway, true);
        if may {
            self.stop_consoles();
        }
        may
    }

    /// Notes where the window is, for the next start.
    pub(super) fn note_window(&mut self, window: &Window) {
        let (bounds, maximized) = match window.window_bounds() {
            WindowBounds::Windowed(bounds) => (bounds, false),
            WindowBounds::Maximized(bounds) | WindowBounds::Fullscreen(bounds) => (bounds, true),
        };
        self.window_place = Some(WindowPlace {
            x: bounds.origin.x.into(),
            y: bounds.origin.y.into(),
            width: bounds.size.width.into(),
            height: bounds.size.height.into(),
            maximized,
        });
    }

    /// Opens a file of the last session, with its unsaved text when it has one. The error is why it does not open, which
    /// can only be when nothing of it was unsaved.
    pub(super) fn restore_tab(
        &mut self,
        state: TabState,
        text: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Tab, String> {
        let mut tab = if state.named {
            self.restore_file(&state, text, window, cx)?
        } else {
            let text = text.ok_or_else(|| format!("{} was not found", state.path.display()))?;
            let mut tab = self.new_tab(&text, state.started, window, cx);
            tab.format = state.format;
            if let Some(document) = &tab.document {
                document.set_encoding(state.format.encoding);
            }
            tab
        };
        tab.fresh = state.fresh;
        tab.declared_line = state.declared;
        tab.looked = state.looked;
        tab.scroll = Some(state.scroll);
        tab.unsaved = state.unsaved;
        tab.editor.update(cx, |editor, cx| {
            let last = u32::try_from(editor.text().lines_len().saturating_sub(1)).unwrap_or(u32::MAX);
            let position = lsp_types::Position::new(state.line.min(last), state.column);
            let offset = editor.text().position_to_offset(&position);
            editor.set_selected_range(offset..offset, cx);
        });
        Ok(tab)
    }

    /// Opens a named file of the last session in the encoding it had. Its unsaved text is shown over the file; when
    /// the file changed meanwhile, the user is asked as for any file changed on both sides.
    fn restore_file(
        &mut self,
        state: &TabState,
        text: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Tab, String> {
        let Some(text) = text else {
            let file = read_to_open(&state.path).map_err(|why| why.says(&state.path))?;
            // Plain text with ASCII only is UTF-8, whatever it was.
            let shown = is_basic(&state.path) || !file.bytes.is_ascii();
            let had = Declared {
                encoding: state.format.encoding,
                declared: shown && hash(&file.bytes) == state.disk,
                strings: None,
            };
            let mut tab = self.file_tab(state.path.clone(), &file, Some(had), window, cx);
            // That was the encoding it had, not one that the server says is declared.
            tab.declared = assumed(&state.path);
            return Ok(tab);
        };
        // One that would not open now has no stamp here, so it is looked at again and not written over.
        let file = read_to_open(&state.path).ok();
        let mut tab = self.make_tab(state.path.clone(), true, &text, state.format, window, cx);
        tab.disk.clone_from(&state.disk);
        match file {
            None => {
                tab.missing = true;
                tab.saved.1 = state.saved_format;
                let was_saved = encode(&text, state.format).is_ok_and(|bytes| hash(&bytes) == state.disk);
                tab.saved_unknown = !was_saved;
            }
            Some(OnDisk { bytes, stamp }) => {
                tab.stamp = stamp;
                if hash(&bytes) == state.disk {
                    let (saved, format) = decode(&bytes, state.saved_format.encoding);
                    tab.saved = (saved.into(), format);
                } else if encode(&text, state.format).as_ref() == Ok(&bytes) {
                    tab.disk = hash(&bytes);
                } else {
                    // What was last saved is not known any more; the text is not it.
                    tab.saved = (decode(&bytes, state.saved_format.encoding).0.into(), state.saved_format);
                    tab.conflict = Some(bytes);
                }
            }
        }
        Ok(tab)
    }
}
