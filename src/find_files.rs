//! The Search view: Find in Files with its boxes, the list it shares with Find All Uses, and Replace (design D8 to
//! D10 of the OpenSpec change `files-and-search`). The search itself is in `search.rs`.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme, Disableable as _, Sizable, h_flex, v_flex};
use gpui_kit::*;

use super::tabs::Tab;
use super::tools::{ClosedFile, count};
use super::{Ide, LeftTab, Status};
use crate::edits::{self, Applied};
use crate::files::{name_of, same_path};
use crate::folder::contains;
use crate::menus::{FindInFiles, ShowSearch};
use crate::search::{End, Finder, Found, FoundFile, OpenText, Progress, Query, Scope, lines, search};

/// A search that takes longer than this says how far it is.
const SLOW: Duration = Duration::from_secs(1);

/// How often it says so.
const TICK: Duration = Duration::from_millis(250);

/// The most files that Replace changes, since it opens them.
const MOST_FILES: usize = 50;

/// A line that was found.
pub struct Row {
    /// What its file is called.
    pub name: String,
    /// The line's text.
    pub text: String,
    /// The bytes of the matches in the text.
    pub marks: Vec<std::ops::Range<usize>>,
    /// The file.
    pub path: PathBuf,
    /// The line, from 0.
    pub line: u32,
    /// The column, from 0, in UTF-16 units.
    pub column: u32,
}

impl Row {
    /// The file, the line and the line's text.
    fn label(&self) -> String {
        format!("{}, line {}: {}", self.name, self.line + 1, self.text)
    }
}

/// The list in the Search view.
pub struct Results {
    /// What was looked for, and how much was found.
    pub title: String,
    /// The rows, file by file.
    pub rows: Rc<Vec<Row>>,
    /// The search that found them; `None` for the uses of a name.
    pub searched: Option<Rc<Searched>>,
}

/// A search that has ended.
pub struct Searched {
    query: Query,
    finder: Finder,
    files: Vec<FoundFile>,
    /// How many matches there are.
    matches: usize,
    /// Those of the open files that go by a name of the IDE's own.
    own: Vec<Own>,
    end: End,
}

/// An open file that goes by a name of the IDE's own: the scratch program, or a program never saved.
struct Own {
    path: PathBuf,
    name: String,
    /// Whether it was never saved, so that it is only in the window.
    unsaved: bool,
}

/// A search under way. When this is dropped, it ends.
struct Searching {
    progress: Arc<Progress>,
    /// Whether it takes long, so that the tab shows how far it is.
    slow: bool,
    _tasks: [Task<()>; 2],
}

impl Drop for Searching {
    /// Ends the search, which would go on without anybody to tell.
    fn drop(&mut self) {
        self.progress.stop.store(true, Ordering::Relaxed);
    }
}

/// What the Search view holds.
pub struct FindFiles {
    /// The box for the text to find.
    text: Entity<InputState>,
    /// The box for the new text.
    new: Entity<InputState>,
    match_case: bool,
    whole_word: bool,
    /// The folder that is searched alone.
    only: Option<PathBuf>,
    /// The text last searched for.
    last: Option<String>,
    searching: Option<Searching>,
    /// How many lists were asked for, so that a late answer does not take the place of a newer one.
    pub asked: usize,
    pub results: Option<Results>,
    /// Why the last search did not start, or why Replace changed nothing.
    trouble: Option<String>,
    list_scroll: UniformListScrollHandle,
    replacing: Option<Task<()>>,
    _typed: [Subscription; 2],
}

impl FindFiles {
    /// The tab with nothing looked for yet.
    pub fn new(window: &mut Window, cx: &mut Context<Ide>) -> Self {
        let text = cx.new(|cx| InputState::new(window, cx).placeholder("Find in Files"));
        let new = cx.new(|cx| InputState::new(window, cx).placeholder("Replace with"));
        let typed = cx.subscribe_in(&text, window, |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => this.start_search(window, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        let new_typed = cx.subscribe(&new, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            text,
            new,
            match_case: false,
            whole_word: false,
            only: None,
            last: None,
            searching: None,
            asked: 0,
            results: None,
            trouble: None,
            list_scroll: UniformListScrollHandle::new(),
            replacing: None,
            _typed: [typed, new_typed],
        }
    }

    /// What the box and the choices say now.
    fn query(&self, cx: &App) -> Query {
        Query {
            text: self.text.read(cx).value().to_string(),
            match_case: self.match_case,
            whole_word: self.whole_word,
        }
    }

    /// A new list is asked for, whose number this gives. The search under way ends.
    pub fn ask(&mut self) -> usize {
        self.searching = None;
        self.replacing = None;
        self.trouble = None;
        self.asked += 1;
        self.asked
    }
}

impl Searched {
    /// Whether `path` was a program never saved when it was searched.
    fn is_unsaved(&self, path: &Path) -> bool {
        self.own.iter().any(|own| own.unsaved && own.path == path)
    }
}

/// What the button for Replace says, whether it can be used, and why not.
struct ReplaceButton {
    label: String,
    on: bool,
    why: Option<String>,
}

impl Ide {
    /// View, Search, and the view's icon: shows the view as it was left, with the keys in its box.
    pub(super) fn show_search(&mut self, _: &ShowSearch, window: &mut Window, cx: &mut Context<Self>) {
        self.open_left(LeftTab::Search, cx);
        self.give_keys(self.find.text.focus_handle(cx), window, cx);
    }

    /// Ctrl+Shift+F: opens the Search view with the keys in its box, to search the whole folder.
    pub(super) fn find_in_files(&mut self, _: &FindInFiles, window: &mut Window, cx: &mut Context<Self>) {
        self.find.only = None;
        self.open_find(window, cx);
    }

    /// Find in This Folder, in the Files panel.
    pub(super) fn find_in_folder(&mut self, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.find.only = Some(folder);
        self.open_find(window, cx);
    }

    /// Opens the view. Its box gets the selected text when that is within a line, else the text last searched for.
    fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.tab().editor.read(cx);
        let selected = state.value()[state.selected_range()].to_string();
        let one_line = !selected.is_empty() && !selected.contains('\n');
        let text = if one_line {
            Some(selected)
        } else {
            self.find.last.clone()
        };
        self.find.text.update(cx, |state, cx| {
            if let Some(text) = text {
                state.set_value(text, window, cx);
            }
            state.select_all(window, cx);
        });
        self.show_search(&ShowSearch, window, cx);
    }

    /// The folder to search, and the only one in it when the user chose one. That one counts while it is in the folder.
    fn search_folders(&self) -> (Option<&Path>, Option<&Path>) {
        let folder = self.files.folder.shown();
        let is_in = |only: &&Path| folder.is_some_and(|folder| contains(folder, only));
        (folder, self.find.only.as_deref().filter(is_in))
    }

    /// Where a search looks, for the user.
    fn search_place(&self) -> String {
        match self.search_folders() {
            (Some(folder), Some(only)) => shown_path(folder, only),
            (Some(folder), None) => name_of(folder),
            (None, _) => "the open files".into(),
        }
    }

    /// Enter in the box: searches in the background, in place of a search under way.
    fn start_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.find.query(cx);
        if query.text.is_empty() {
            return;
        }
        let number = self.find.ask();
        let Some(finder) = Finder::new(&query) else {
            self.find.trouble = Some("The text is too long to look for".into());
            cx.notify();
            return;
        };
        self.find.last = Some(query.text.clone());
        self.texts(window, cx);
        let place = self.search_place();
        let (folder, only) = self.search_folders();
        let (folder, only) = (folder.map(Path::to_path_buf), only.map(Path::to_path_buf));
        // The program that the IDE started with gives way to the first file opened, and nobody wrote it.
        let is_users = |tab: &&Tab| folder.is_none() || tab.named || !tab.started || tab.changed();
        let open = self.tabs.iter().filter(is_users).map(|tab| OpenText {
            path: tab.path.clone(),
            text: tab.seen.clone(),
        });
        let scope = Scope {
            open: open.collect(),
            folder,
            only,
        };
        let own = self.tabs.iter().filter(|tab| !tab.named || tab.scratch).map(|tab| Own {
            path: tab.path.clone(),
            name: tab.name(),
            unsaved: !tab.named,
        });
        let own = own.collect();
        let progress = Arc::new(Progress::default());
        let work = {
            let (finder, progress) = (finder.clone(), progress.clone());
            cx.background_spawn(async move { (search(&finder, &scope, &progress), scope) })
        };
        let ending = cx.spawn(async move |this, cx| {
            let (found, scope) = work.await;
            let _ = this.update(cx, |this, cx| {
                if this.find.asked == number {
                    this.search_ended((query, finder, own), found, &scope, &place, cx);
                }
            });
        });
        let telling = cx.spawn(async move |this, cx| {
            let mut wait = SLOW;
            loop {
                cx.background_executor().timer(wait).await;
                wait = TICK;
                if this.update(cx, |this, cx| this.tell_progress(cx)).is_err() {
                    return;
                }
            }
        });
        self.find.searching = Some(Searching {
            progress,
            slow: false,
            _tasks: [ending, telling],
        });
        cx.notify();
    }

    /// Shows how far the search under way is.
    pub(crate) fn tell_progress(&mut self, cx: &mut Context<Self>) {
        if let Some(searching) = &mut self.find.searching {
            searching.slow = true;
            cx.notify();
        }
    }

    /// Lists what a search of `place` found.
    fn search_ended(
        &mut self,
        (query, finder, own): (Query, Finder, Vec<Own>),
        found: Found,
        scope: &Scope,
        place: &str,
        cx: &mut Context<Self>,
    ) {
        self.find.searching = None;
        let top = scope.only.as_deref().or(scope.folder.as_deref());
        let mut rows = Vec::new();
        for file in &found.files {
            let own = own.iter().find(|own| own.path == file.path);
            let name = match (own, top) {
                (Some(own), _) => own.name.clone(),
                (None, Some(top)) if contains(top, &file.path) => shown_path(top, &file.path),
                (None, _) => with_folder(&file.path),
            };
            for line in &file.lines {
                rows.push(Row {
                    name: name.clone(),
                    marks: line.marks.clone(),
                    text: line.text.clone(),
                    path: file.path.clone(),
                    line: line.number,
                    column: line.columns[0].start,
                });
            }
        }
        let matches = found.files.iter().flat_map(|file| &file.lines);
        let matches = matches.map(|line| line.columns.len()).sum();
        self.find.results = Some(Results {
            title: title(&query, &found, matches, place),
            rows: Rc::new(rows),
            searched: Some(Rc::new(Searched {
                query,
                finder,
                files: found.files,
                matches,
                own,
                end: found.end,
            })),
        });
        self.find.list_scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    /// Stop: the search ends at its next file, and lists what it has found.
    fn stop_search(&mut self, cx: &mut Context<Self>) {
        if let Some(searching) = &self.find.searching {
            searching.progress.stop.store(true, Ordering::Relaxed);
            cx.notify();
        }
    }

    /// Goes to the line of a row.
    fn go_to_row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(results) = &self.find.results else { return };
        let Some(row) = results.rows.get(ix) else { return };
        let is_unsaved = |searched: &Rc<Searched>| searched.is_unsaved(&row.path);
        if results.searched.as_ref().is_some_and(is_unsaved) && self.tab_of(&row.path).is_none() {
            // Its file in the temporary folder is not the user's.
            self.say(Status::Problem(format!("Not found: {NOT_THERE}")), cx);
            return;
        }
        self.go_to_found(row.path.clone(), (row.line, row.column), window, cx);
    }

    /// What the button for Replace says; `None` while the uses of a name are listed.
    fn replace_button(&self, cx: &App) -> Option<ReplaceButton> {
        let off = |why: Option<&str>| {
            Some(ReplaceButton {
                label: "Replace".into(),
                on: false,
                why: why.map(str::to_string),
            })
        };
        let Some(results) = &self.find.results else {
            return off(None);
        };
        let searched = results.searched.as_ref()?;
        if searched.files.is_empty() {
            return off(None);
        }
        let files = searched.files.len();
        let why = if self.find.searching.is_some() || searched.end != End::Whole {
            Some("The search is not complete".to_string())
        } else if self.find.query(cx) != searched.query {
            Some("The text or a choice was changed: search again".into())
        } else if files > MOST_FILES {
            Some(format!("Replace changes up to {MOST_FILES} files at once"))
        } else {
            None
        };
        Some(ReplaceButton {
            label: format!("Replace {} in {}", searched.matches, count(files, "file")),
            on: why.is_none() && self.find.replacing.is_none(),
            why,
        })
    }

    /// Replaces every match of the list, or none (design D10). Files that are not open are read first, and opened only
    /// when all files still hold what is listed.
    fn replace_found(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.replace_button(cx).is_some_and(|button| button.on) {
            return;
        }
        let Some(searched) = self.find.results.as_ref().and_then(|results| results.searched.clone()) else {
            return;
        };
        self.find.trouble = None;
        let new = self.find.new.read(cx).value().to_string();
        let paths = searched.files.iter().map(|file| &file.path);
        let closed: Vec<PathBuf> = paths.filter(|path| self.tab_of(path).is_none()).cloned().collect();
        if closed.iter().any(|path| searched.is_unsaved(path)) {
            self.not_replaced(NOT_THERE, cx);
            return;
        }
        self.find.replacing = Some(cx.spawn_in(window, async move |this, cx| {
            let read = Self::read_closed(&this, closed, cx).await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.find.replacing = None;
                let replaced = read.and_then(|closed| this.replace_all(&searched, closed, &new, window, cx));
                match replaced {
                    Ok((0, _)) => this.say(Status::Note(format!("Every match is `{new}` already")), cx),
                    Ok((matches, files)) => {
                        this.find.results = None;
                        let were = if matches == 1 { "match" } else { "matches" };
                        let files = count(files, "file");
                        this.say(
                            Status::Note(format!("Replaced {matches} {were} in {files}, not saved yet")),
                            cx,
                        );
                    }
                    Err(why) => this.not_replaced(&why, cx),
                }
            });
        }));
        cx.notify();
    }

    /// Says in the tab why nothing was replaced.
    fn not_replaced(&mut self, why: &str, cx: &mut Context<Self>) {
        self.find.trouble = Some(format!("Nothing was replaced: {why}"));
        cx.notify();
    }

    /// Changes the listed matches to `new` in the open files and in `closed`, which it opens. Gives how many matches in
    /// how many files were changed. With an error nothing was.
    fn replace_all(
        &mut self,
        searched: &Searched,
        mut closed: Vec<ClosedFile>,
        new: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(usize, usize), String> {
        self.texts(window, cx);
        let mut changes: Vec<(&Path, Applied)> = Vec::new();
        let mut replaced = 0;
        for file in &searched.files {
            let path = file.path.as_path();
            let holds = |text: &str| {
                let matches = searched.finder.matches(text);
                let now = lines(text, &matches);
                let places = |lines: &[crate::search::Line]| -> Vec<_> {
                    lines.iter().map(|line| (line.number, line.columns.clone())).collect()
                };
                (places(&now) == places(&file.lines)).then_some(matches)
            };
            let (text, cursor) = match self.tab_of(path).map(|ix| &self.tabs[ix]) {
                Some(tab) => (tab.seen.clone(), tab.editor.read(cx).cursor()),
                None => {
                    let read = closed.iter().find(|closed| same_path(&closed.path, path));
                    let read = read.ok_or_else(|| format!("{} was closed meanwhile; try again", name_of(path)))?;
                    (read.text().into(), 0)
                }
            };
            let Some(matches) = holds(&text) else {
                let read = closed.iter().find(|closed| same_path(&closed.path, path));
                return Err(if read.is_some_and(|read| holds(&read.undeclared_text()).is_some()) {
                    format!(
                        "{} opens in another encoding than it was searched in; open it and search again",
                        name_of(path)
                    )
                } else {
                    format!("{} was changed since the search; search again", name_of(path))
                });
            };
            let differ = matches.iter().filter(|range| text[(*range).clone()] != *new).count();
            if differ > 0 {
                let edits = matches.into_iter().map(|range| (range, new.to_string())).collect();
                let applied = edits::apply_bytes(&text, edits, cursor);
                changes.push((path, applied.ok_or("two matches overlap")?));
                replaced += differ;
            }
        }
        let files = changes.len();
        for (path, new) in changes {
            if let Some(ix) = closed.iter().position(|closed| same_path(&closed.path, path)) {
                self.open_closed(closed.swap_remove(ix), window, cx);
            }
            if let Some(ix) = self.tab_of(path) {
                self.put_text(self.tabs[ix].id, &new, window, cx);
            }
        }
        self.close_hint(cx);
        Ok((replaced, files))
    }

    /// One of the two choices was clicked. The keys go back to the box, where Enter searches.
    fn choice_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.give_keys(self.find.text.focus_handle(cx), window, cx);
        cx.notify();
    }

    /// The Search view.
    pub(super) fn render_find(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let place = format!("in {}", self.search_place());
        let search_row = h_flex()
            .flex_wrap()
            .gap_x_3()
            .gap_y_1()
            .child(div().w_full().child(Input::new(&self.find.text).small()))
            .child(
                Checkbox::new("match-case")
                    .small()
                    .label("Match Case")
                    .checked(self.find.match_case)
                    .on_change(cx.listener(|this, on: &bool, window, cx| {
                        this.find.match_case = *on;
                        this.choice_changed(window, cx);
                    })),
            )
            .child(
                Checkbox::new("whole-word")
                    .small()
                    .label("Whole Word")
                    .checked(self.find.whole_word)
                    .on_change(cx.listener(|this, on: &bool, window, cx| {
                        this.find.whole_word = *on;
                        this.choice_changed(window, cx);
                    })),
            )
            .child(says("find-place", place, muted));
        let replace_row = self.replace_button(cx).map(|button| {
            h_flex()
                .flex_wrap()
                .gap_x_3()
                .gap_y_1()
                .child(div().w_full().child(Input::new(&self.find.new).small()))
                .child(
                    Button::new("replace-found")
                        .small()
                        .label(button.label)
                        .disabled(!button.on)
                        .on_click(cx.listener(|this, _, window, cx| this.replace_found(window, cx))),
                )
                .children(button.why.map(|why| says("replace-why", why, muted)))
        });
        let trouble = self.find.trouble.clone();
        let trouble = trouble.map(|trouble| says("find-trouble", trouble, cx.theme().danger));
        let slow = self.find.searching.as_ref().filter(|searching| searching.slow);
        let below = if let Some(searching) = slow {
            let looked = searching.progress.looked.load(Ordering::Relaxed);
            let looked = format!("Searching: looked in {} so far", count(looked, "file"));
            // In a narrow panel the button stands below the text.
            h_flex()
                .flex_wrap()
                .gap_x_3()
                .gap_y_1()
                .child(says("find-title", looked, muted))
                .child(
                    Button::new("stop-search")
                        .small()
                        .label("Stop")
                        .on_click(cx.listener(|this, _, _, cx| this.stop_search(cx))),
                )
                .into_any_element()
        } else if let Some(results) = &self.find.results {
            v_flex()
                .size_full()
                .child(says("find-title", results.title.clone(), muted))
                .child(div().flex_1().min_h_0().child(self.render_rows(&results.rows, cx)))
                .into_any_element()
        } else {
            let hint = "Enter searches the files. Shift+F12 lists the uses of the name under the cursor.";
            says("find-title", hint.into(), muted).into_any_element()
        };
        v_flex()
            .size_full()
            .px_2()
            .py_1()
            .gap_1()
            .child(search_row)
            .children(replace_row)
            .children(trouble)
            .child(div().flex_1().min_h_0().child(below))
            .into_any_element()
    }

    /// The rows of the list, each a button that goes to its line, under the names of their files. Only those in view are
    /// drawn.
    fn render_rows(&self, rows: &Rc<Vec<Row>>, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let rows = rows.clone();
        let muted = cx.theme().muted_foreground;
        let mut shown = Vec::new();
        for (ix, row) in rows.iter().enumerate() {
            if ix == 0 || rows[ix - 1].path != row.path {
                shown.push((ix, true));
            }
            shown.push((ix, false));
        }
        uniform_list(
            "uses",
            shown.len(),
            cx.processor(move |_, range: std::ops::Range<usize>, _, cx| {
                let mark = HighlightStyle {
                    font_weight: Some(FontWeight::BOLD),
                    color: Some(cx.theme().primary),
                    ..Default::default()
                };
                let line = |&(ix, is_name): &(usize, bool)| {
                    let row = &rows[ix];
                    if is_name {
                        return div()
                            .id(("use-file", ix))
                            .test_support()
                            .aria_label(row.name.clone())
                            .child(Label::new(row.name.clone()).text_sm().text_color(muted))
                            .into_any_element();
                    }
                    let number = format!("{}: ", row.line + 1);
                    let marks = row.marks.iter();
                    let marks = marks.map(|range| (number.len() + range.start..number.len() + range.end, mark));
                    let marks: Vec<_> = marks.collect();
                    let button = Button::new(("use", ix))
                        .ghost()
                        .small()
                        .accessibility_label(row.label())
                        .child(StyledText::new(number + &row.text).with_highlights(marks))
                        .on_click(cx.listener(move |this, _, window, cx| this.go_to_row(ix, window, cx)));
                    h_flex().pl_2().child(button).into_any_element()
                };
                shown.get(range).into_iter().flatten().map(line).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.find.list_scroll)
        .size_full()
    }

    /// The text of the search box, for the window's tests.
    #[cfg(test)]
    pub(crate) fn find_text(&self, cx: &App) -> String {
        self.find.text.read(cx).value().to_string()
    }

    /// The box for the new text, for the window's tests.
    #[cfg(test)]
    pub(crate) fn new_text_box(&self) -> Entity<InputState> {
        self.find.new.clone()
    }
}

/// Why a program never saved cannot be gone to or changed any more.
const NOT_THERE: &str = "a program that was never saved is not open any more; search again";

/// A line of text in the tab, which wraps in a narrow window.
fn says(id: &'static str, text: String, color: Hsla) -> impl IntoElement {
    div()
        .id(id)
        .test_support()
        .aria_label(text.clone())
        .child(Label::new(text).text_sm().text_color(color))
}

/// The path of a file or a folder from `top`, which it is in.
fn shown_path(top: &Path, path: &Path) -> String {
    let below: PathBuf = path.components().skip(top.components().count()).collect();
    below.display().to_string()
}

/// A file's name with that of its folder, for one that is elsewhere.
fn with_folder(path: &Path) -> String {
    match path.parent().and_then(Path::file_name) {
        Some(folder) => format!("{} ({})", name_of(path), folder.to_string_lossy()),
        None => name_of(path),
    }
}

/// What a search found, and what it left out.
fn title(query: &Query, found: &Found, matches: usize, place: &str) -> String {
    let looked = count(found.looked, "file");
    let mut title = if matches == 0 {
        format!("{} was not found; looked in {looked} in {place}", query.text)
    } else {
        let were = if matches == 1 { "match" } else { "matches" };
        let files = count(found.files.len(), "file");
        format!("{}: {matches} {were} in {files}, in {place}", query.text)
    };
    match found.end {
        End::Whole => {}
        End::Stopped => title += ". The search was stopped; there may be more",
        End::Full => {
            title += &format!(
                ". Only the first {} lines are listed; there may be more",
                crate::search::MOST_LINES
            )
        }
    }
    match found.large {
        0 => {}
        1 => title += ". 1 file over 4 MB was not searched",
        n => title += &format!(". {n} files over 4 MB were not searched"),
    }
    match found.unread {
        0 => {}
        1 => title += ". 1 file or folder could not be read",
        n => title += &format!(". {n} files or folders could not be read"),
    }
    title
}
