//! The box "Find a file" above the tree of the Files view, and the files that take the tree's place while something is
//! typed in it (design D10 of the OpenSpec change `window-and-files`).

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::{ActiveTheme, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Ide, LeftTab};
use crate::files::{name_of, same_path};
use crate::menus::{CloseFindName, FIND_NAME_CONTEXT, FindFile, NextRow, PreviousRow, ShowFiles};
use crate::search::files_in;

/// The most files that are listed.
const MOST: usize = 100;

/// The most files of the folder that are looked through. The folder may be a whole disk.
const MOST_WALKED: usize = 20_000;

/// A file that can be found.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Named {
    /// Its whole path.
    path: PathBuf,
    /// Its path in the folder, in lower case and with `/`.
    folded: String,
    /// Where its name starts in that.
    name: usize,
}

impl Named {
    /// The file `path` in `folder`.
    fn new(folder: &Path, path: PathBuf) -> Self {
        let inside = path.strip_prefix(folder).unwrap_or(&path);
        let parts = inside.iter().map(|part| part.to_string_lossy().to_lowercase());
        let folded = parts.collect::<Vec<_>>().join("/");
        let name = folded.rfind('/').map_or(0, |slash| slash + 1);
        Self { path, folded, name }
    }
}

/// The files whose path holds each word that was typed, those with all of them in their name first.
fn matching(files: &[Named], typed: &str) -> Vec<PathBuf> {
    let typed = typed.to_lowercase().replace('\\', "/");
    let words: Vec<&str> = typed.split_whitespace().collect();
    let holds = |text: &str| words.iter().all(|word| text.contains(word));
    let found = files.iter().filter(|file| holds(&file.folded));
    let (named, others): (Vec<&Named>, Vec<&Named>) = found.partition(|file| holds(&file.folded[file.name..]));
    named.into_iter().chain(others).map(|file| file.path.clone()).collect()
}

/// What is said above the files found. `more` is whether the folder has files that were not looked through, or `None`
/// before the first walk ends.
fn note(more: Option<bool>, found: usize) -> Option<String> {
    let Some(more) = more else {
        return Some("Looking for the files…".into());
    };
    let about = match found {
        0 => Some("No file has this in its name or its folders.".to_string()),
        found if found > MOST => Some(format!(
            "The first {MOST} of {found} files. Type more of the name to see fewer."
        )),
        _ => None,
    };
    let cut = more.then(|| format!("Only the first {MOST_WALKED} files of the folder were looked through."));
    let said: Vec<String> = about.into_iter().chain(cut).collect();
    (!said.is_empty()).then(|| said.join(" "))
}

/// What the empty box says.
const PLACEHOLDER: &str = if cfg!(target_os = "macos") {
    "Find a file (Cmd+P)"
} else {
    "Find a file (Ctrl+P)"
};

/// The box, and what it found.
pub struct FindName {
    input: Entity<InputState>,
    /// The folder whose files these are.
    folder: Option<PathBuf>,
    /// The files of the folder; `None` before the first walk ends.
    files: Option<Vec<Named>>,
    /// Whether the folder has more files than these.
    more: bool,
    /// The walk under way.
    walking: Option<Task<()>>,
    /// Those that match what is typed.
    found: Rc<Vec<PathBuf>>,
    /// The index of the chosen one.
    chosen: usize,
    /// Whether Enter was pressed before the walk ended.
    entered: bool,
    scroll: UniformListScrollHandle,
    _typed: Subscription,
}

impl FindName {
    /// The empty box.
    pub fn new(window: &mut Window, cx: &mut Context<Ide>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(PLACEHOLDER));
        let typed = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::Focus => this.walk_for_names(window, cx),
            InputEvent::Change => {
                this.find_name.chosen = 0;
                this.find_name.entered = false;
                if this.find_name.folder.as_deref() != this.files.folder.shown() {
                    this.walk_for_names(window, cx);
                }
                this.names_changed(cx);
            }
            InputEvent::PressEnter { .. } => this.open_found_name(window, cx),
            InputEvent::Blur => {}
        });
        Self {
            input,
            folder: None,
            files: None,
            more: false,
            walking: None,
            found: Rc::default(),
            chosen: 0,
            entered: false,
            scroll: UniformListScrollHandle::new(),
            _typed: typed,
        }
    }
}

impl Ide {
    /// Whether the files found stand in the tree's place.
    pub(super) fn finds_name(&self, cx: &App) -> bool {
        !self.find_name.input.read(cx).value().trim().is_empty()
    }

    /// Ctrl+P: opens the Files view with the keys in the box.
    pub(super) fn find_file(&mut self, _: &FindFile, window: &mut Window, cx: &mut Context<Self>) {
        self.open_left(LeftTab::Files, cx);
        if self.files.folder.shown().is_none() {
            self.show_files(&ShowFiles, window, cx);
            return;
        }
        let input = self.find_name.input.clone();
        input.update(cx, |state, cx| state.select_all(window, cx));
        self.walk_for_names(window, cx);
        self.give_keys(input.focus_handle(cx), window, cx);
    }

    /// Lists the files of the folder in the background. What was listed before stays until then.
    fn walk_for_names(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(folder) = self.files.folder.shown().map(Path::to_path_buf) else {
            return;
        };
        if self.find_name.folder.as_ref() != Some(&folder) {
            self.find_name.files = None;
            self.find_name.folder = Some(folder.clone());
        } else if self.find_name.walking.is_some() {
            return;
        }
        let work = cx.background_spawn(async move {
            let (files, more) = files_in(&folder, MOST_WALKED);
            let files = files.into_iter().map(|path| Named::new(&folder, path));
            (files.collect::<Vec<_>>(), more)
        });
        self.find_name.walking = Some(cx.spawn_in(window, async move |this, cx| {
            let (files, more) = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.find_name.files = Some(files);
                this.find_name.more = more;
                this.find_name.walking = None;
                this.names_changed(cx);
                if std::mem::take(&mut this.find_name.entered) {
                    this.open_found_name(window, cx);
                }
            });
        }));
    }

    /// Finds again what is typed. The chosen file stays chosen while it is found.
    fn names_changed(&mut self, cx: &mut Context<Self>) {
        let typed = self.find_name.input.read(cx).value();
        let find = &mut self.find_name;
        let chosen = find.found.get(find.chosen).filter(|_| find.chosen > 0).cloned();
        find.found = match &find.files {
            Some(files) if !typed.trim().is_empty() => Rc::new(matching(files, &typed)),
            _ => Rc::default(),
        };
        let again = chosen.and_then(|chosen| find.found.iter().take(MOST).position(|path| same_path(path, &chosen)));
        find.chosen = again.unwrap_or(0);
        find.scroll.scroll_to_item(find.chosen, ScrollStrategy::Top);
        cx.notify();
    }

    /// The folder shown is another one, whose files are to be found from now on.
    pub(super) fn find_name_elsewhere(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.finds_name(cx) {
            self.walk_for_names(window, cx);
        }
    }

    /// Up and Down in the box.
    fn choose_name(&mut self, down: bool, cx: &mut Context<Self>) {
        let find = &mut self.find_name;
        let last = find.found.len().min(MOST).saturating_sub(1);
        find.chosen = if down {
            (find.chosen + 1).min(last)
        } else {
            find.chosen.saturating_sub(1)
        };
        find.scroll.scroll_to_item(find.chosen, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// Enter in the box: opens the chosen file in a tab that stays, and empties the box.
    fn open_found_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.find_name.files.is_none() || self.find_name.folder.as_deref() != self.files.folder.shown() {
            self.find_name.entered = self.finds_name(cx);
            return;
        }
        if let Some(path) = self.find_name.found.get(self.find_name.chosen).cloned() {
            self.empty_find_name(window, cx);
            self.go_to_file(path, None, window, cx);
        }
    }

    /// Empties the box, which brings the tree back.
    pub(super) fn empty_find_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find_name.entered = false;
        let input = self.find_name.input.clone();
        input.update(cx, |state, cx| state.set_value("", window, cx));
        self.names_changed(cx);
    }

    /// Esc in the box: empties it, and gives the keys to the code.
    fn close_find_name(&mut self, _: &CloseFindName, window: &mut Window, cx: &mut Context<Self>) {
        self.empty_find_name(window, cx);
        self.give_keys(self.tab().editor.focus_handle(cx), window, cx);
    }

    /// The box above the tree.
    pub(super) fn render_find_name(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .id("find-name")
            .test_support()
            .key_context(FIND_NAME_CONTEXT)
            .on_action(cx.listener(Self::close_find_name))
            .on_action(cx.listener(|this, _: &NextRow, _, cx| this.choose_name(true, cx)))
            .on_action(cx.listener(|this, _: &PreviousRow, _, cx| this.choose_name(false, cx)))
            .px_2()
            .py_1()
            .child(Input::new(&self.find_name.input).small())
    }

    /// The files found, in the tree's place.
    pub(super) fn render_found_names(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let find = &self.find_name;
        let note = note(find.files.as_ref().map(|_| find.more), find.found.len());
        let (found, chosen) = (find.found.clone(), find.chosen);
        let folder = find.folder.clone().unwrap_or_default();
        let list = uniform_list(
            "names",
            found.len().min(MOST),
            cx.processor(move |_, range: std::ops::Range<usize>, _, cx| {
                let rows = range.filter_map(|ix| Some((ix, found.get(ix)?.clone())));
                rows.map(|(ix, path)| {
                    let inside = path.strip_prefix(&folder).unwrap_or(&path);
                    let around = inside.parent().map(|f| f.display().to_string()).unwrap_or_default();
                    ListItem::new(("name", ix))
                        .accessibility_label(inside.display().to_string())
                        .selected(ix == chosen)
                        .w_full()
                        .px_2()
                        .py_0p5()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.find_name.chosen = ix;
                            this.open_found_name(window, cx);
                        }))
                        .child(
                            h_flex()
                                .gap_2()
                                .child(Label::new(name_of(&path)).text_sm())
                                .when(!around.is_empty(), |row| {
                                    row.child(Label::new(around).text_xs().text_color(cx.theme().muted_foreground))
                                }),
                        )
                })
                .collect()
            }),
        )
        .track_scroll(&find.scroll)
        .flex_1()
        .min_h_0();
        v_flex()
            .id("found-names")
            .test_support()
            .size_full()
            .children(note.map(|note| {
                div()
                    .id("names-note")
                    .test_support()
                    .aria_label(note.clone())
                    .p_2()
                    .child(Label::new(note).text_sm().text_color(muted))
            }))
            .child(list)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{Named, matching, note};
    use std::path::Path;

    /// The files found of these, by what is typed.
    fn found(files: &[&str], typed: &str) -> Vec<String> {
        let folder = Path::new("/cws");
        let named: Vec<Named> = files.iter().map(|file| Named::new(folder, folder.join(file))).collect();
        let inside = |path: &std::path::PathBuf| {
            let inside = path.strip_prefix(folder).unwrap();
            inside.to_string_lossy().replace('\\', "/")
        };
        matching(&named, typed).iter().map(inside).collect()
    }

    #[test]
    fn those_with_the_words_in_their_name_come_first() {
        let files = ["army/cities.bm", "Rules/Army.bm", "tests/army_test.bas", "cws.bas"];
        assert_eq!(
            found(&files, "ARMY"),
            ["Rules/Army.bm", "tests/army_test.bas", "army/cities.bm"]
        );
    }

    #[test]
    fn a_folder_that_was_not_walked_whole_is_said() {
        let cut = "Only the first 20000 files of the folder were looked through.";
        assert_eq!(note(Some(false), 3), None);
        assert_eq!(note(Some(true), 3).as_deref(), Some(cut));
        let none = note(Some(true), 0).unwrap();
        assert!(none.starts_with("No file has this") && none.ends_with(cut), "{none}");
        assert_eq!(note(None, 0).unwrap(), "Looking for the files…");
    }

    #[test]
    fn each_word_is_in_the_path_in_any_order() {
        let files = ["rules/rules.bm", "tests/rules_test.bas", "tests/map.bas"];
        assert_eq!(found(&files, "tests rules"), ["tests/rules_test.bas"]);
        assert_eq!(found(&files, " rules  tests "), ["tests/rules_test.bas"]);
        assert_eq!(found(&files, "tests\\m"), ["tests/map.bas"]);
        assert_eq!(found(&files, "tests/m"), ["tests/map.bas"]);
        assert!(found(&files, "navy").is_empty());
    }
}
