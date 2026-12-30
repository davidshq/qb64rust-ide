//! The line above the code: the folders of the file in front, its name, and the SUB or FUNCTION that the cursor is in
//! (design D7 of the OpenSpec change `window-and-files`). The server says where each SUB begins and ends. It is asked
//! after a parse, never when the cursor moves.

use std::path::{Path, PathBuf};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme, Sizable, h_flex};
use gpui_kit::*;
use lsp_types::{DocumentSymbol, SymbolKind};
use serde_json::json;

use super::Ide;
use crate::files::name_of;
use crate::folder::{contains, folders_to};
use crate::providers::answer;

/// What stands between two parts of the line.
const BETWEEN: &str = "›";

/// A SUB or FUNCTION of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// Its name.
    name: String,
    /// Its first and its last line, from 0.
    lines: (u32, u32),
}

impl Section {
    /// Reads what the server says about a file. TYPE blocks and labels are no sections.
    fn read(symbols: &[DocumentSymbol]) -> Vec<Self> {
        let is_sub = |symbol: &&DocumentSymbol| matches!(symbol.kind, SymbolKind::METHOD | SymbolKind::FUNCTION);
        let subs = symbols.iter().filter(is_sub).map(|symbol| Self {
            name: symbol.name.clone(),
            lines: (symbol.range.start.line, symbol.range.end.line),
        });
        subs.collect()
    }
}

impl Ide {
    /// Asks the server where the SUBs of the file in front are, when it has parsed the file since they were asked for.
    pub(super) fn ask_sections(&mut self, cx: &mut Context<Self>) {
        let tab = &mut self.tabs[self.front];
        let Some(document) = tab.document.clone().filter(|_| tab.sections_stale) else {
            return;
        };
        tab.sections_stale = false;
        let id = tab.id;
        let asked = document.client().request(
            "textDocument/documentSymbol",
            json!({ "textDocument": { "uri": document.uri() } }),
        );
        cx.spawn(async move |this, cx| {
            // A failed answer leaves what is known.
            let Ok(found) = answer::<Option<Vec<DocumentSymbol>>>(asked).await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                if let Some(ix) = this.index_of(id) {
                    this.tabs[ix].sections = Section::read(&found.unwrap_or_default());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The folders above the code, each with what it is called there. A file outside the folder shown has its own.
    fn folders_above(&self, path: &Path) -> Vec<PathBuf> {
        match self.files.folder.shown() {
            Some(folder) if contains(folder, path) => folders_to(folder, path).into_iter().skip(1).collect(),
            _ => path.parent().map(Path::to_path_buf).into_iter().collect(),
        }
    }

    /// The line above the code.
    pub(super) fn render_path(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let tab = self.tab();
        let is_users = tab.named && !tab.scratch;
        let mut parts: Vec<(String, Option<PathBuf>)> = Vec::new();
        if is_users {
            let folders = self.folders_above(&tab.path).into_iter();
            parts.extend(folders.map(|folder| (name_of(&folder), Some(folder))));
        }
        parts.push((tab.name(), is_users.then(|| tab.path.clone())));
        let line = tab.editor.read(cx).cursor_position().line;
        let section = tab.sections.iter().find(|s| (s.lines.0..=s.lines.1).contains(&line));
        let mut names: Vec<&str> = parts.iter().map(|(name, _)| name.as_str()).collect();
        names.extend(section.map(|section| section.name.as_str()));
        let whole = names.join(&format!(" {BETWEEN} "));
        let between = || Label::new(BETWEEN).text_sm().text_color(muted);
        let mut row = h_flex()
            .id("code-path")
            .test_support()
            .aria_label(whole)
            .px_2()
            .gap_0p5()
            .overflow_hidden()
            .border_b_1()
            .border_color(cx.theme().border);
        for (ix, (name, path)) in parts.into_iter().enumerate() {
            if ix > 0 {
                row = row.child(between());
            }
            let part = Button::new(("path-part", ix)).ghost().xsmall().label(name);
            row = row.child(part.on_click(cx.listener(move |this, _, window, cx| {
                if let Some(path) = &path {
                    this.reveal_in_files(path.clone(), window, cx);
                }
            })));
        }
        if let Some(section) = section {
            let first = section.lines.0;
            row = row.child(between()).child(
                Button::new("path-sub")
                    .ghost()
                    .xsmall()
                    .label(section.name.clone())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let path = this.tab().path.clone();
                        this.go_to_file(path, Some((first, 0)), window, cx);
                    })),
            );
        }
        row.into_any_element()
    }
}
