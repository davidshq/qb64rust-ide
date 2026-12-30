//! The Files view of the left panel: the folder of the program as a tree, whose files a click shows and a double-click
//! opens (design D1 to D4 of the OpenSpec change `files-and-search`, D8 to D18 of `window-and-files`). Which folder it is,
//! and reading one, is in `folder.rs`; changing the files is in `files_moving.rs`.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::tree::{TreeEvent, TreeItem, TreeState, tree};
use gpui_kit::component::{ActiveTheme, Icon, IconName, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::side::picture;
use super::{Ide, LeftTab, Panel, Status};
use crate::files::{name_of, path_key};
use crate::folder::{Entry, Folder, Level, contains, folders_to, read_level};
use crate::git_state::{self, Change, GitState};
use crate::menus::{CloseFolder, CloseNameBox, FILE_NAME_CONTEXT, FILES_CONTEXT, OpenFolder, OpenRow, ShowFiles};

#[path = "files_moving.rs"]
mod files_moving;

use files_moving::{Clip, Dragged, NEW_ROW, NameBox};

/// How far a row stands to the right of the folder it is in.
const INDENT: f32 = 14.;

/// What the ▷ of a row says under the mouse.
const RUNS: &str = "Run starts this program";

/// What the Files tab shows. Folders and files go by their [`path_key`], which is also the id of their rows.
pub struct FilesPanel {
    /// Which folder it is. Find in Files searches the same one.
    pub folder: Folder,
    tree: Entity<TreeState>,
    /// The folder whose tree is shown.
    root: Option<PathBuf>,
    /// What is in the folders read so far, each with the number of the reading.
    levels: HashMap<String, (u64, Level)>,
    /// The folders that are open in the tree.
    open: BTreeSet<String>,
    /// What the rows stand for.
    entries: HashMap<SharedString, Entry>,
    /// The number of the last reading, so that a slow one does not hide what a later one found.
    reading: u64,
    /// Whether the folders are to be read again before the tab is next drawn.
    stale: bool,
    /// The file in front that is marked.
    front: Option<PathBuf>,
    /// The file or the folder whose row is still to be brought into view, which waits until the folders around it are
    /// read.
    reveal: Option<PathBuf>,
    /// What is to be brought into view once the view is drawn.
    wanted: Option<PathBuf>,
    /// What Git last said, and about which folder.
    git: Option<Rc<GitState>>,
    git_folder: Option<PathBuf>,
    /// Whether it is to be asked again.
    git_stale: bool,
    /// The question under way. There is one at a time.
    asking_git: Option<Task<()>>,
    /// The box for a name, while it is open. The tree is not read again until it is closed.
    naming: Option<NameBox>,
    /// How many of them there were.
    names: u64,
    /// What was cut or copied.
    clip: Option<Clip>,
    _toggled: Subscription,
}

/// What the rows of the tree are marked with.
struct Marks {
    /// The files with errors, by their [`path_key`], each with how many.
    errors: HashMap<String, usize>,
    /// The folders around them.
    around: HashSet<String>,
    git: Option<Rc<GitState>>,
    /// The program that Run starts.
    runs: Option<String>,
}

impl Marks {
    /// The words at the right of a row, which are a dot for a folder, and the color of its name and of the words.
    fn of(&self, key: &str, folder: bool, cx: &App) -> (String, Option<Hsla>) {
        let theme = cx.theme();
        let errors = self.errors.get(key).copied().unwrap_or(0);
        let change = self.git.as_ref().and_then(|git| git.change(key));
        let color = match change {
            _ if errors > 0 || self.around.contains(key) => Some(theme.danger),
            Some(Change::Conflict) => Some(theme.magenta),
            Some(Change::Changed) => Some(theme.warning),
            Some(Change::Added) => Some(theme.cyan),
            Some(Change::Unknown) => Some(theme.success),
            None if self.git.as_ref().is_some_and(|git| git.is_ignored(key)) => {
                return (String::new(), Some(theme.muted_foreground));
            }
            None => None,
        };
        if folder {
            return (color.map(|_| "●".to_string()).unwrap_or_default(), color);
        }
        let number = (errors > 0).then(|| errors.to_string());
        let letter = change.map(|change| change.letter().to_string());
        let words: Vec<String> = number.into_iter().chain(letter).collect();
        (words.join(", "), color)
    }
}

impl FilesPanel {
    /// The tab with nothing read yet. `opened` is the folder that the user had opened in the last session.
    pub fn new(opened: Option<PathBuf>, cx: &mut Context<Ide>) -> Self {
        let tree = cx.new(|cx| TreeState::new(cx));
        let toggled = cx.subscribe(&tree, |this, _, event: &TreeEvent, cx| match event {
            TreeEvent::Expanded(id) => this.folder_toggled(id, true, cx),
            TreeEvent::Collapsed(id) => this.folder_toggled(id, false, cx),
        });
        Self {
            folder: Folder::new(opened),
            tree,
            root: None,
            levels: HashMap::new(),
            open: BTreeSet::new(),
            entries: HashMap::new(),
            reading: 0,
            stale: false,
            front: None,
            reveal: None,
            wanted: None,
            git: None,
            git_folder: None,
            git_stale: true,
            asking_git: None,
            naming: None,
            names: 0,
            clip: None,
            _toggled: toggled,
        }
    }

    /// Git's branch of the folder shown; `None` without Git and outside a repository.
    pub fn branch(&self) -> Option<String> {
        self.git.as_ref().map(|git| git.branch.clone())
    }

    /// The rows for what is in `folder`, with those of the open folders in it.
    fn items(&self, folder: &Path, entries: &mut HashMap<SharedString, Entry>) -> Vec<TreeItem> {
        let key = path_key(folder);
        let level = match self.levels.get(&key) {
            Some((_, Ok(level))) => level,
            Some((_, Err(why))) => {
                let says = format!("{} could not be read: {why}", name_of(folder));
                return vec![TreeItem::new(format!("{key}/?"), says).disabled(true)];
            }
            None => return Vec::new(),
        };
        let mut items = Vec::new();
        if self.naming.as_ref().is_some_and(|naming| naming.is_new_in(folder)) {
            items.push(TreeItem::new(NEW_ROW, ""));
        }
        for entry in level {
            let id = SharedString::from(path_key(&entry.path));
            let mut item = TreeItem::new(id.clone(), name_of(&entry.path)).folder(entry.folder);
            if entry.folder && self.open.contains(id.as_ref()) {
                item = item.expanded(true).children(self.items(&entry.path, entries));
            }
            entries.insert(id, entry.clone());
            items.push(item);
        }
        items
    }
}

impl Ide {
    /// Whether the Files tab is shown.
    fn files_shown(&self) -> bool {
        self.is_open(Panel::Left) && self.left_tab == LeftTab::Files
    }

    /// Makes the Files tab fit what is in front, before it is drawn: its folder, the mark, and what is on disk when that
    /// may have changed.
    pub(super) fn refresh_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.tab();
        let named = tab.named && !tab.scratch;
        let front = named.then(|| tab.path.clone());
        let main = tab.program.clone().or_else(|| front.clone()).filter(|_| named);
        if let Some(main) = main {
            self.files.folder.follow(&main);
        }
        // The status line shows the branch also while the tree is not shown.
        self.ask_git(cx);
        if !self.files_shown() {
            return;
        }
        let root = self.files.folder.shown().map(Path::to_path_buf);
        if root != self.files.root {
            self.files.root = root;
            self.files.levels.clear();
            self.files.open.clear();
            self.files.front = None;
            self.files.naming = None;
            self.files.stale = true;
            self.build_tree(cx);
            self.find_name_elsewhere(window, cx);
        }
        if front != self.files.front {
            self.files.front.clone_from(&front);
            self.files.reveal = None;
            if let Some(front) = front {
                self.reveal(front, cx);
            }
        }
        if let Some(wanted) = self.files.wanted.take() {
            self.reveal(wanted, cx);
        }
        if self.files.naming.is_none() && std::mem::take(&mut self.files.stale) {
            self.read_open_folders(cx);
        }
    }

    /// The disk may hold other files than before: they are read again when the tab is next drawn.
    pub(super) fn files_may_have_changed(&mut self, cx: &mut Context<Self>) {
        self.files.stale = true;
        self.files.git_stale = true;
        cx.notify();
    }

    /// Asks Git in the background which files differ, when that may have changed. The marks stay until it answers. While
    /// one question is under way, the next one waits for its answer.
    fn ask_git(&mut self, cx: &mut Context<Self>) {
        let files = &mut self.files;
        if files.git_folder.as_deref() != files.folder.shown() {
            files.git_folder = files.folder.shown().map(Path::to_path_buf);
            files.git = None;
            files.git_stale = true;
        }
        if !files.git_stale || files.asking_git.is_some() {
            return;
        }
        files.git_stale = false;
        let Some(folder) = files.git_folder.clone() else { return };
        let git = self.setup.git.clone();
        let asked = folder.clone();
        let work = cx.background_spawn(async move { git_state::ask(&git, &asked) });
        files.asking_git = Some(cx.spawn(async move |this, cx| {
            let state = work.await;
            let _ = this.update(cx, |this, cx| {
                this.files.asking_git = None;
                if this.files.git_folder.as_ref() == Some(&folder) {
                    this.files.git = state.map(Rc::new);
                }
                cx.notify();
            });
        }));
    }

    /// What the rows are marked with now.
    fn marks(&self) -> Marks {
        let errors: HashMap<String, usize> = self
            .problems
            .errors()
            .map(|(key, errors)| (key.to_string(), errors))
            .collect();
        let folders = |key: &String| {
            let ends: Vec<usize> = key.match_indices('/').map(|(at, _)| at).collect();
            ends.into_iter().map(|end| key[..end].to_string()).collect::<Vec<_>>()
        };
        Marks {
            around: errors.keys().flat_map(folders).collect(),
            errors,
            git: self.files.git.clone(),
            runs: self.program_to_run().ok().map(|program| path_key(&program)),
        }
    }

    /// Closes every folder of the tree.
    fn collapse_all(&mut self, cx: &mut Context<Self>) {
        self.files.open.clear();
        self.files.reveal = None;
        self.build_tree(cx);
    }

    /// The Files tab is opened: it is read again, and shows the file in front.
    pub(super) fn files_opened(&mut self) {
        self.files.stale = true;
        self.files.git_stale = true;
        self.files.front = None;
    }

    /// Opens the folders that `path` is in, and brings its row into view and chooses it.
    fn reveal(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let Some(root) = self.files.root.as_ref().filter(|root| contains(root, &path)) else {
            return;
        };
        let folders = folders_to(root, &path);
        self.files
            .open
            .extend(folders[1..].iter().map(|folder| path_key(folder)));
        self.files.reveal = Some(path);
        self.files.stale = true;
        self.build_tree(cx);
    }

    /// A click in the path above the code: shows a file or a folder in the Files view, with the keys there.
    pub(super) fn reveal_in_files(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.show_files(&ShowFiles, window, cx);
        if self.files.folder.shown().is_some_and(|folder| contains(folder, &path)) {
            self.files.wanted = Some(path);
        } else {
            let says = format!("{} is not in the folder that Files shows", name_of(&path));
            self.say(Status::Note(says), cx);
        }
    }

    /// Reads the folder shown and those open in it again.
    fn read_open_folders(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.files.root.clone() else { return };
        // One inside a closed folder is read when that is opened.
        let is_seen = |folder: &Path| {
            let around = folders_to(&root, folder);
            around[1..].iter().all(|f| self.files.open.contains(&path_key(f)))
        };
        let mut folders = vec![root.clone()];
        if let Some(path) = &self.files.reveal {
            // Not all of these have a row yet.
            folders.extend(folders_to(&root, path).into_iter().skip(1));
        }
        for (id, entry) in &self.files.entries {
            if entry.folder
                && self.files.open.contains(id.as_ref())
                && is_seen(&entry.path)
                && !folders.contains(&entry.path)
            {
                folders.push(entry.path.clone());
            }
        }
        self.read_folders(folders, cx);
    }

    /// Reads folders in the background, and shows what is in them all at once.
    fn read_folders(&mut self, folders: Vec<PathBuf>, cx: &mut Context<Self>) {
        self.files.reading += 1;
        let number = self.files.reading;
        let root = self.files.root.clone();
        let read = cx.background_spawn(async move {
            let read = folders
                .into_iter()
                .map(|folder| (path_key(&folder), read_level(&folder)));
            read.collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let read = read.await;
            let _ = this.update(cx, |this, cx| {
                if this.files.root == root {
                    this.folders_read(number, read, cx);
                }
            });
        })
        .detach();
    }

    /// Takes in what a reading found, unless a later one was there first. Folders that are open and were not in the
    /// tree before, such as one that was deleted and made again, are read next.
    fn folders_read(&mut self, number: u64, read: Vec<(String, Level)>, cx: &mut Context<Self>) {
        if self.files.naming.is_some() {
            // The row with the box for a name could go.
            self.files.stale = true;
            return;
        }
        let mut changed = false;
        for (key, level) in read {
            let old = self.files.levels.get(&key);
            if old.is_some_and(|(read, _)| *read > number) {
                continue;
            }
            changed |= old.is_none_or(|(_, old)| *old != level);
            self.files.levels.insert(key, (number, level));
        }
        // A tree that is the same stays as it is, with the menu that may be open on a row.
        if changed || self.files.reveal.is_some() {
            let before = std::mem::take(&mut self.files.entries);
            self.build_tree(cx);
            let is_old = |id: &str| self.files.levels.get(id).is_none_or(|(read, _)| *read < number);
            let came = self.files.entries.iter().filter(|(id, entry)| {
                entry.folder && self.files.open.contains(id.as_ref()) && !before.contains_key(*id) && is_old(id)
            });
            let came: Vec<PathBuf> = came.map(|(_, entry)| entry.path.clone()).collect();
            if !came.is_empty() {
                self.read_folders(came, cx);
            }
        }
        // With all folders around it read, a file without a row is one that is not shown, such as a hidden one.
        if let (Some(root), Some(path)) = (&self.files.root, &self.files.reveal) {
            let is_read = |folder: &PathBuf| self.files.levels.contains_key(&path_key(folder));
            if folders_to(root, path).iter().all(is_read) {
                self.files.reveal = None;
            }
        }
    }

    /// Makes the rows anew. The chosen one stays chosen, unless another is to be brought into view.
    fn build_tree(&mut self, cx: &mut Context<Self>) {
        let mut entries = HashMap::new();
        let items = match &self.files.root {
            Some(root) => self.files.items(root, &mut entries),
            None => Vec::new(),
        };
        self.files.entries = entries;
        let wanted = self
            .files
            .reveal
            .as_ref()
            .map(|path| SharedString::from(path_key(path)));
        let revealed = self.files.tree.update(cx, |tree, cx| {
            let chosen = tree.selected_item().map(|item| item.id.clone());
            tree.set_items(items, cx);
            let shown = wanted.and_then(|wanted| tree.index_of(&wanted));
            if let Some(ix) = shown {
                tree.scroll_to_item(ix, ScrollStrategy::Center);
            }
            let chosen = shown.or_else(|| chosen.and_then(|id| tree.index_of(&id)));
            tree.set_selected_index(chosen, cx);
            shown.is_some()
        });
        if revealed {
            self.files.reveal = None;
        }
        cx.notify();
    }

    /// The user opened or closed the folder with this key in the tree.
    fn folder_toggled(&mut self, key: &str, open: bool, cx: &mut Context<Self>) {
        if !open {
            self.files.open.remove(key);
            // What the user closes is not opened again for a file whose folders are still being read.
            self.files.reveal = None;
            return;
        }
        self.files.open.insert(key.to_string());
        self.build_tree(cx);
        // Those open in it were not read while it was closed.
        self.read_open_folders(cx);
    }

    /// Enter in the tree: opens the chosen file, and opens or closes the chosen folder.
    fn open_chosen_file(&mut self, _: &OpenRow, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.naming.is_some() {
            // Enter in the box for a name, which hands the key on.
            return;
        }
        let chosen = self.files.tree.read(cx).selected_item().map(|item| item.id.clone());
        let Some((id, entry)) = chosen.and_then(|id| Some((id.clone(), self.files.entries.get(&id)?.clone()))) else {
            return;
        };
        if entry.folder {
            let open = !self.files.open.contains(id.as_ref());
            self.folder_toggled(&id, open, cx);
            self.build_tree(cx);
        } else {
            self.go_to_file(entry.path, None, window, cx);
        }
    }

    /// Ctrl+Shift+E: opens the Files tab, with the keys in its tree.
    pub(super) fn show_files(&mut self, _: &ShowFiles, window: &mut Window, cx: &mut Context<Self>) {
        self.open_left(LeftTab::Files, cx);
        if self.finds_name(cx) {
            self.empty_find_name(window, cx);
        }
        self.give_keys(self.files.tree.focus_handle(cx), window, cx);
    }

    /// File, Open Folder: asks for a folder, which the Files tab then shows whatever is in front.
    pub(super) fn open_folder(&mut self, _: &OpenFolder, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = self.setup.dialogs.open_folder(cx);
        cx.spawn_in(window, async move |this, cx| {
            let chosen = chosen.await;
            let _ = this.update_in(cx, |this, window, cx| match chosen {
                Ok(Some(folder)) => {
                    this.files.folder.open(folder);
                    this.show_files(&ShowFiles, window, cx);
                    this.keep_soon(cx);
                }
                Ok(None) => {}
                Err(error) => this.dialog_failed(&error, cx),
            });
        })
        .detach();
    }

    /// File, Close Folder: the Files tab shows the folder of the program in front again.
    pub(super) fn close_folder(&mut self, _: &CloseFolder, _: &mut Window, cx: &mut Context<Self>) {
        self.files.folder.close();
        self.keep_soon(cx);
        cx.notify();
    }

    /// The Files tab: the folder's name, and its tree.
    pub(super) fn render_files(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let Some(root) = &self.files.root else {
            return v_flex()
                // The keys go to the tree also while there is none, so that Esc closes the panel.
                .track_focus(&self.files.tree.focus_handle(cx))
                .size_full()
                .p_2()
                .gap_2()
                .items_start()
                .child(
                    div()
                        .id("no-folder")
                        .test_support()
                        .aria_label("There is no folder yet.")
                        .child(Label::new("There is no folder yet.").text_color(muted)),
                )
                .child(
                    Button::new("open-folder")
                        .small()
                        .label("Open Folder…")
                        .on_click(cx.listener(|this, _, window, cx| this.open_folder(&OpenFolder, window, cx))),
                )
                .into_any_element();
        };
        // The top of a drive has no name.
        let name = root.file_name().map_or_else(
            || root.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let whole = SharedString::from(root.display().to_string());
        let top = root.clone();
        let drop_color = cx.theme().drop_target;
        let new = |id: &'static str, icon, says: &'static str, folder: bool, cx: &mut Context<Self>| {
            Button::new(id)
                .ghost()
                .xsmall()
                .icon(picture(icon))
                .tooltip(says)
                .on_click(cx.listener(move |this, _, window, cx| this.ask_new_at_chosen(folder, window, cx)))
        };
        let heading = h_flex()
            .px_2()
            .gap_1()
            .child(
                div()
                    .id("folder-name")
                    .test_support()
                    .aria_label(name.clone())
                    .flex_1()
                    .min_w_0()
                    .py_1()
                    .tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx))
                    .drag_over::<Dragged>(move |style, _, _, _| style.bg(drop_color))
                    .on_drop(cx.listener(move |this, dragged: &Dragged, window, cx| {
                        this.dropped(dragged.0.clone(), top.clone(), window, cx);
                    }))
                    .child(Label::new(name).text_sm().truncate().text_color(muted)),
            )
            .child(new("new-file", "file-plus", "New File", false, cx))
            .child(new("new-folder", "folder-plus", "New Folder", true, cx))
            .child(
                Button::new("collapse-all")
                    .ghost()
                    .xsmall()
                    .icon(picture("copy-minus"))
                    .tooltip("Collapse All")
                    .on_click(cx.listener(|this, _, _, cx| this.collapse_all(cx))),
            );
        let panel = v_flex().size_full().child(self.render_find_name(cx));
        if self.finds_name(cx) {
            let found = div().flex_1().min_h_0().child(self.render_found_names(cx));
            return panel.child(found).into_any_element();
        }
        let ide = cx.weak_entity();
        panel
            .child(heading)
            .child(
                div()
                    .id("files")
                    .test_support()
                    .key_context(FILES_CONTEXT)
                    .on_action(cx.listener(Self::open_chosen_file))
                    .on_action(cx.listener(Self::rename_chosen))
                    .on_action(cx.listener(Self::delete_chosen))
                    .on_action(cx.listener(Self::cut_chosen))
                    .on_action(cx.listener(Self::copy_chosen))
                    .on_action(cx.listener(Self::paste_at_chosen))
                    .flex_1()
                    .min_h_0()
                    .child(self.render_tree(cx))
                    // Beside the rows: what can be done with the folder at the top.
                    .context_menu(move |menu, _, cx| match ide.upgrade() {
                        Some(this) => this.read(cx).row_menu(None, menu, &ide),
                        None => menu,
                    }),
            )
            .into_any_element()
    }

    /// The tree of the Files tab.
    fn render_tree(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ide = cx.weak_entity();
        let front = self.files.front.as_ref().map(|front| path_key(front));
        let marks = self.marks();
        let (rows_ide, menu_ide) = (ide.clone(), ide);
        let naming = self.files.naming.as_ref();
        let naming = naming.map(|naming| {
            (
                naming.row(),
                naming.says(),
                naming.input.clone(),
                naming.refused.clone(),
            )
        });
        let cut = self
            .files
            .clip
            .as_ref()
            .filter(|clip| clip.cut)
            .map(|clip| path_key(&clip.path));
        tree(&self.files.tree, move |ix, entry, _, _, cx| {
            let item = entry.item();
            if let Some((_, says, input, refused)) = naming.as_ref().filter(|(row, ..)| *row == item.id) {
                return ListItem::new(("file", ix))
                    .accessibility_label(says.clone())
                    .px_1()
                    .py_0p5()
                    .pl(px(4. + INDENT * (entry.depth() + 1) as f32))
                    .child(render_name_box(input, refused.as_ref(), &rows_ide, cx));
            }
            let in_front = front.as_deref() == Some(item.id.as_ref());
            let icon = match (entry.is_folder(), entry.is_expanded()) {
                (true, true) => Some(IconName::ChevronDown),
                (true, false) => Some(IconName::ChevronRight),
                (false, _) => None,
            };
            let label = if in_front {
                format!("{}, in front", item.label).into()
            } else {
                item.label.clone()
            };
            let muted = cx.theme().muted_foreground;
            let (ide, id) = (rows_ide.clone(), item.id.clone());
            let folder = entry.is_folder();
            let (words, color) = marks.of(&item.id, folder, cx);
            let runs = marks.runs.as_deref() == Some(item.id.as_ref());
            let color = color.or(in_front.then_some(cx.theme().primary));
            let color = if cut.as_deref() == Some(item.id.as_ref()) {
                Some(muted)
            } else {
                color
            };
            let path = rows_ide
                .upgrade()
                .and_then(|ide| Some(ide.read(cx).files.entries.get(&id)?.path.clone()));
            let drop_color = cx.theme().drop_target;

            let marked = (!words.is_empty() || runs).then(|| {
                let says = [words.as_str(), if runs { "▷" } else { "" }];
                let says: Vec<&str> = says.into_iter().filter(|part| !part.is_empty()).collect();
                h_flex()
                    .id(("marks", ix))
                    .test_support()
                    .aria_label(says.join(" "))
                    .flex_none()
                    .gap_1()
                    .when(!words.is_empty(), |marks| {
                        marks.child(
                            Label::new(words.clone())
                                .text_xs()
                                .when_some(color, |label, color| label.text_color(color)),
                        )
                    })
                    .when(runs, |marks| {
                        marks.child(
                            div()
                                .id(("runs", ix))
                                .test_support()
                                .aria_label(RUNS)
                                .tooltip(|window, cx| Tooltip::new(RUNS).build(window, cx))
                                .child(picture("play").xsmall().text_color(muted)),
                        )
                    })
            });
            ListItem::new(("file", ix))
                .accessibility_label(label)
                .px_1()
                .py_0p5()
                .pl(px(4. + INDENT * entry.depth() as f32))
                .when_some(path, |row, path| {
                    let row = row.on_drag(Dragged(path.clone()), |dragged, _, _, cx| {
                        cx.stop_propagation();
                        cx.new(|_| dragged.clone())
                    });
                    if !folder {
                        return row;
                    }
                    let ide = rows_ide.clone();
                    row.drag_over::<Dragged>(move |style, _, _, _| style.bg(drop_color))
                        .on_drop(move |dragged: &Dragged, window, cx| {
                            let _ = ide.update(cx, |ide, cx| {
                                ide.dropped(dragged.0.clone(), path.clone(), window, cx);
                            });
                        })
                })
                .when(!folder, |row| {
                    row.on_click(move |event, window, cx| {
                        let twice = event.click_count() > 1;
                        let _ = ide.update(cx, |ide, cx| {
                            let Some(path) = ide.files.entries.get(&id).map(|entry| entry.path.clone()) else {
                                return;
                            };
                            if twice {
                                ide.go_to_file(path, None, window, cx);
                            } else {
                                ide.look_at_file(path, window, cx);
                            }
                        });
                    })
                })
                .child(
                    h_flex()
                        .w_full()
                        .gap_1()
                        .child(
                            div()
                                .flex_none()
                                .w(px(INDENT))
                                .children(icon.map(|icon| Icon::new(icon).xsmall().text_color(muted))),
                        )
                        .child(
                            Label::new(item.label.clone())
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .when(in_front, |label| label.font_weight(FontWeight::BOLD))
                                .when_some(color, |label, color| label.text_color(color))
                                .when(entry.is_disabled(), |label| label.text_color(muted)),
                        )
                        .children(marked),
                )
        })
        .context_menu(move |_, entry, menu, _, cx| {
            let Some(ide) = menu_ide.upgrade() else { return menu };
            let ide = ide.read(cx);
            match ide.files.entries.get(&entry.item().id) {
                Some(found) => ide.row_menu(Some(found.clone()), menu, &menu_ide),
                None => menu,
            }
        })
    }
}

/// The box for a name in a row, and under it why what was typed cannot be the name.
fn render_name_box(
    input: &Entity<InputState>,
    refused: Option<&String>,
    ide: &WeakEntity<Ide>,
    cx: &App,
) -> impl IntoElement + use<> {
    let (theme, ide) = (cx.theme(), ide.clone());
    let refused = refused.map(|why| {
        // Under the box and over the rows below, which all have one height.
        div().absolute().top_full().left_0().child(deferred(
            anchored().child(
                div()
                    .id("name-refused")
                    .test_support()
                    .aria_label(why.clone())
                    .occlude()
                    .max_w(px(320.))
                    .px_2()
                    .py_1()
                    .bg(theme.popover)
                    .border_1()
                    .border_color(theme.danger)
                    .child(Label::new(why.clone()).text_sm().text_color(theme.danger)),
            ),
        ))
    });
    v_flex()
        .relative()
        .w_full()
        .key_context(FILE_NAME_CONTEXT)
        .on_action(move |close: &CloseNameBox, window, cx| {
            let _ = ide.update(cx, |ide, cx| ide.close_name_box(close, window, cx));
        })
        // A click in the box is not one on the row, which would give the keys to the tree.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(Input::new(input).id("file-name").xsmall())
        .children(refused)
}
