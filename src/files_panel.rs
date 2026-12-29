//! The Files tab of the left panel: the folder of the program as a tree, whose files open with a click (design D1 to D4
//! of the OpenSpec change `files-and-search`). Which folder it is, and reading one, is in `folder.rs`.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use gpui_kit::component::button::Button;
use gpui_kit::component::label::Label;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::menu::PopupMenuItem;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::tree::{TreeEvent, TreeItem, TreeState, tree};
use gpui_kit::component::{ActiveTheme, Icon, IconName, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Ide, LeftTab, Panel};
use crate::files::{name_of, path_key};
use crate::folder::{Entry, Folder, Level, contains, folders_to, read_level};
use crate::menus::{CloseFolder, FILES_CONTEXT, OpenFolder, OpenRow, ShowFiles};

/// How far a row stands to the right of the folder it is in.
const INDENT: f32 = 14.;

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
    /// Whether its row is still to be brought into view, which waits until the folders around it are read.
    reveal: bool,
    _toggled: Subscription,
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
            reveal: false,
            _toggled: toggled,
        }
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
    pub(super) fn refresh_files(&mut self, cx: &mut Context<Self>) {
        let tab = self.tab();
        let named = tab.named && !tab.scratch;
        let front = named.then(|| tab.path.clone());
        let main = tab.program.clone().or_else(|| front.clone()).filter(|_| named);
        if let Some(main) = main {
            self.files.folder.follow(&main);
        }
        if !self.files_shown() {
            return;
        }
        let root = self.files.folder.shown().map(Path::to_path_buf);
        if root != self.files.root {
            self.files.root = root;
            self.files.levels.clear();
            self.files.open.clear();
            self.files.front = None;
            self.files.stale = true;
            self.build_tree(cx);
        }
        if front != self.files.front {
            self.files.front = front;
            self.reveal_front(cx);
        }
        if std::mem::take(&mut self.files.stale) {
            self.read_open_folders(cx);
        }
    }

    /// The disk may hold other files than before: they are read again when the tab is next drawn.
    pub(super) fn files_may_have_changed(&mut self, cx: &mut Context<Self>) {
        self.files.stale = true;
        cx.notify();
    }

    /// The Files tab is opened: it is read again, and shows the file in front.
    pub(super) fn files_opened(&mut self) {
        self.files.stale = true;
        self.files.front = None;
    }

    /// Opens the folders that the file in front is in, and brings its row into view.
    fn reveal_front(&mut self, cx: &mut Context<Self>) {
        let (Some(root), Some(front)) = (&self.files.root, &self.files.front) else {
            return;
        };
        self.files.reveal = contains(root, front);
        if self.files.reveal {
            let folders = folders_to(root, front);
            self.files
                .open
                .extend(folders[1..].iter().map(|folder| path_key(folder)));
            self.files.stale = true;
            self.build_tree(cx);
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
        if let Some(front) = self.files.front.as_ref().filter(|_| self.files.reveal) {
            // Not all of these have a row yet.
            folders.extend(folders_to(&root, front).into_iter().skip(1));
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
        if changed || self.files.reveal {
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
        if let (Some(root), Some(front)) = (&self.files.root, &self.files.front) {
            let is_read = |folder: &PathBuf| self.files.levels.contains_key(&path_key(folder));
            self.files.reveal &= !folders_to(root, front).iter().all(is_read);
        }
    }

    /// Makes the rows anew. The chosen one stays chosen, unless the file in front is to be brought into view.
    fn build_tree(&mut self, cx: &mut Context<Self>) {
        let mut entries = HashMap::new();
        let items = match &self.files.root {
            Some(root) => self.files.items(root, &mut entries),
            None => Vec::new(),
        };
        self.files.entries = entries;
        let front = self.files.front.as_ref().filter(|_| self.files.reveal);
        let front = front.map(|front| SharedString::from(path_key(front)));
        let revealed = self.files.tree.update(cx, |tree, cx| {
            let chosen = tree.selected_item().map(|item| item.id.clone());
            tree.set_items(items, cx);
            let shown = front.and_then(|front| tree.index_of(&front));
            if let Some(ix) = shown {
                tree.scroll_to_item(ix, ScrollStrategy::Center);
            }
            let chosen = shown.or_else(|| chosen.and_then(|id| tree.index_of(&id)));
            tree.set_selected_index(chosen, cx);
            shown.is_some()
        });
        if revealed {
            self.files.reveal = false;
        }
        cx.notify();
    }

    /// The user opened or closed the folder with this key in the tree.
    fn folder_toggled(&mut self, key: &str, open: bool, cx: &mut Context<Self>) {
        if !open {
            self.files.open.remove(key);
            // What the user closes is not opened again for a file whose folders are still being read.
            self.files.reveal = false;
            return;
        }
        self.files.open.insert(key.to_string());
        self.build_tree(cx);
        // Those open in it were not read while it was closed.
        self.read_open_folders(cx);
    }

    /// Enter in the tree: opens the chosen file, and opens or closes the chosen folder.
    fn open_chosen_file(&mut self, _: &OpenRow, window: &mut Window, cx: &mut Context<Self>) {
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
        let heading = div()
            .id("folder-name")
            .test_support()
            .aria_label(name.clone())
            .px_2()
            .py_1()
            .tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx))
            .child(Label::new(name).text_sm().text_color(muted));
        v_flex()
            .size_full()
            .child(heading)
            .child(
                div()
                    .id("files")
                    .key_context(FILES_CONTEXT)
                    .on_action(cx.listener(Self::open_chosen_file))
                    .flex_1()
                    .min_h_0()
                    .child(self.render_tree(cx)),
            )
            .into_any_element()
    }

    /// The tree of the Files tab.
    fn render_tree(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ide = cx.weak_entity();
        let front = self.files.front.as_ref().map(|front| path_key(front));
        let (rows_ide, menu_ide) = (ide.clone(), ide);
        tree(&self.files.tree, move |ix, entry, _, _, cx| {
            let item = entry.item();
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
            ListItem::new(("file", ix))
                .accessibility_label(label)
                .px_1()
                .py_0p5()
                .pl(px(4. + INDENT * entry.depth() as f32))
                .when(!folder, |row| {
                    row.on_click(move |_, window, cx| {
                        let _ = ide.update(cx, |ide, cx| {
                            if let Some(entry) = ide.files.entries.get(&id) {
                                ide.go_to_file(entry.path.clone(), None, window, cx);
                            }
                        });
                    })
                })
                .child(
                    h_flex()
                        .gap_1()
                        .child(
                            div()
                                .w(px(INDENT))
                                .children(icon.map(|icon| Icon::new(icon).xsmall().text_color(muted))),
                        )
                        .child(
                            Label::new(item.label.clone())
                                .text_sm()
                                .when(in_front, |label| {
                                    label.font_weight(FontWeight::BOLD).text_color(cx.theme().primary)
                                })
                                .when(entry.is_disabled(), |label| label.text_color(muted)),
                        ),
                )
        })
        .context_menu(move |_, entry, menu, _, cx| {
            let ide = menu_ide.clone();
            let found = ide
                .upgrade()
                .and_then(|ide| ide.read(cx).files.entries.get(&entry.item().id).cloned());
            let Some(found) = found else { return menu };
            let menu = if found.folder {
                let (ide, path) = (ide.clone(), found.path.clone());
                menu.item(
                    PopupMenuItem::new("Find in This Folder").on_click(move |_, window, cx| {
                        let _ = ide.update(cx, |ide, cx| ide.find_in_folder(path.clone(), window, cx));
                    }),
                )
            } else {
                let (ide, path) = (ide.clone(), found.path.clone());
                menu.item(PopupMenuItem::new("Open").on_click(move |_, window, cx| {
                    let _ = ide.update(cx, |ide, cx| ide.go_to_file(path.clone(), None, window, cx));
                }))
            };
            menu.item(PopupMenuItem::new("Show in Explorer").on_click(move |_, _, cx| {
                let _ = ide.update(cx, |ide, cx| {
                    ide.setup.dialogs.clone().show_in_explorer(&found.path, cx)
                });
            }))
        })
    }
}
