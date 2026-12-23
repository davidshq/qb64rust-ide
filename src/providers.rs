//! What the editor asks the language server: completion, hover and go to definition.
//!
//! gpui-kit's editor has no language server client of its own. It has one trait per feature, which gives a task
//! that ends in the protocol's own type. This file fills each trait from `qb64rust lsp`.

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use anyhow::{Result, anyhow};
use gpui_kit::component::input::{
    CompletionProvider, DefinitionProvider, DocumentRangeSemanticTokensProvider, HoverProvider, Rope,
};
use gpui_kit::{App, AppContext as _, Task, Window};
use lsp_types::{
    CompletionContext, CompletionResponse, GotoDefinitionResponse, Hover, LocationLink, SemanticTokens,
    SemanticTokensLegend,
};
use serde_json::{Value, json};

use crate::edits;
use crate::files::Encoding;
use crate::highlight;
use crate::lsp_client::{Answer, LspClient};

/// The open document as the server knows it: its address, and the text last sent.
pub struct Document {
    client: Arc<LspClient>,
    uri: RefCell<String>,
    version: Cell<i32>,
    sent: RefCell<Option<String>>,
}

impl Document {
    /// A document not yet opened on the server.
    pub fn new(client: Arc<LspClient>) -> Rc<Self> {
        Rc::new(Self {
            client,
            uri: RefCell::new(String::new()),
            version: Cell::new(0),
            sent: RefCell::new(None),
        })
    }

    /// The document's address.
    pub fn uri(&self) -> String {
        self.uri.borrow().clone()
    }

    /// Tells the server the document is closed.
    pub fn close(&self) {
        if self.sent.borrow_mut().take().is_some() {
            self.client.notify(
                "textDocument/didClose",
                json!({ "textDocument": { "uri": self.uri() } }),
            );
        }
    }

    /// Tells the server the encoding of the document's file, which decides at which byte each character is.
    pub fn set_encoding(&self, encoding: Encoding) {
        self.client.notify(
            "qb64rust/documentEncoding",
            json!({ "uri": self.uri(), "encoding": encoding.id() }),
        );
    }

    /// Opens `text` under the address `uri`, closing the document that was open before. The encoding is sent first, so
    /// that the server never reads the text in another.
    pub fn open(&self, uri: String, encoding: Encoding, text: &str) {
        self.close();
        self.version.set(1);
        self.uri.borrow_mut().clone_from(&uri);
        self.set_encoding(encoding);
        self.client.notify(
            "textDocument/didOpen",
            json!({ "textDocument": { "uri": uri, "languageId": "qb64", "version": 1, "text": text } }),
        );
        *self.sent.borrow_mut() = Some(text.to_string());
    }

    /// Sends the whole text when it differs from the text last sent. The server takes whole documents only.
    pub fn sync(&self, text: &str) {
        if self.sent.borrow().as_deref() == Some(text) || self.sent.borrow().is_none() {
            return;
        }
        self.version.set(self.version.get() + 1);
        self.client.notify(
            "textDocument/didChange",
            json!({
                "textDocument": { "uri": self.uri(), "version": self.version.get() },
                "contentChanges": [{ "text": text }],
            }),
        );
        *self.sent.borrow_mut() = Some(text.to_string());
    }

    /// Tells the server the document was saved, and asks for its whole check. The server ignores the first; the
    /// second's errors arrive as those found while typing do.
    pub fn saved(&self) {
        self.client
            .notify("textDocument/didSave", json!({ "textDocument": { "uri": self.uri() } }));
        let _ = self.client.request("qb64rust/check", json!({ "uri": self.uri() }));
    }

    /// Asks the server about the place `offset`; the answer arrives on the channel.
    pub fn ask(&self, method: &str, text: &Rope, offset: usize) -> smol::channel::Receiver<Answer> {
        self.ask_at(method, &text.to_string(), offset, json!({}))
    }

    /// [`Document::ask`] with more parameters.
    pub fn ask_at(&self, method: &str, text: &str, offset: usize, mut more: Value) -> smol::channel::Receiver<Answer> {
        more["position"] = json!(edits::position_of(text, offset));
        self.ask_about(method, text, more)
    }

    /// Asks the server about the document, with the parameters `more`. The text is sent first, so the server answers
    /// about what the editor shows.
    pub fn ask_about(&self, method: &str, text: &str, mut more: Value) -> smol::channel::Receiver<Answer> {
        self.sync(text);
        more["textDocument"] = json!({ "uri": self.uri() });
        self.client.request(method, more)
    }
}

/// Waits for an answer and reads it as `T`. A `null` answer is `T`'s `null`, so `Option<T>` reads it as `None`.
pub async fn answer<T: serde::de::DeserializeOwned>(waiting: smol::channel::Receiver<Answer>) -> Result<T> {
    let value = waiting
        .recv()
        .await
        .map_err(|_| anyhow!("the language server ended"))?
        .map_err(|e| anyhow!(e))?;
    Ok(serde_json::from_value(value)?)
}

/// The editor's providers, all answered by one document's server.
pub struct ServerProviders(pub Rc<Document>);

impl CompletionProvider for ServerProviders {
    fn completions(
        &self,
        text: &Rope,
        offset: usize,
        _trigger: CompletionContext,
        _window: &mut Window,
        cx: &mut App,
    ) -> Task<Result<CompletionResponse>> {
        if in_string_or_comment(&line_before(text, offset)) {
            return Task::ready(Ok(CompletionResponse::Array(vec![])));
        }
        let waiting = self.0.ask("textDocument/completion", text, offset);
        let typed = word_before(text, offset);
        cx.background_spawn(async move {
            let items = match answer(waiting).await? {
                None => vec![],
                Some(CompletionResponse::Array(items)) => items,
                Some(CompletionResponse::List(list)) => list.items,
            };
            Ok(CompletionResponse::Array(keep_matching(items, &typed)))
        })
    }

    fn is_completion_trigger(&self, _offset: usize, new_text: &str, _cx: &mut App) -> bool {
        // A letter, a digit, `_`, or the dot of a module or a record: what a name is made of.
        new_text
            .chars()
            .last()
            .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.')
    }
}

/// The text of the line from its start to `offset`.
fn line_before(text: &Rope, offset: usize) -> String {
    let before: String = text.chars_at(offset).reversed().take_while(|c| *c != '\n').collect();
    before.chars().rev().collect()
}

/// Whether the end of `line` is inside a string or a comment (`'`, or `REM` where a statement starts), where no
/// name is offered, as VS Code offers none there by default.
fn in_string_or_comment(line: &str) -> bool {
    let mut in_string = false;
    let mut statement_start = true;
    let chars: Vec<char> = line.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if in_string {
            in_string = c != '"';
            continue;
        }
        match c {
            '"' => in_string = true,
            '\'' => return true,
            ':' => statement_start = true,
            c if c.is_whitespace() => {}
            _ => {
                let rem = chars[i..]
                    .iter()
                    .take(3)
                    .collect::<String>()
                    .eq_ignore_ascii_case("rem");
                if statement_start && rem && chars.get(i + 3).is_some_and(|c| c.is_whitespace()) {
                    return true;
                }
                statement_start = false;
            }
        }
    }
    in_string
}

/// The part of a name typed before `offset`.
fn word_before(text: &Rope, offset: usize) -> String {
    let before: String = text
        .chars_at(offset)
        .reversed()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    before.chars().rev().collect()
}

/// The server sends every name it knows and leaves the choice to the editor, as VS Code does; gpui-kit's editor
/// shows what it is given. So this keeps the names that start with what was typed, ignoring case, in the
/// server's order (`sortText`, else the label).
fn keep_matching(items: Vec<lsp_types::CompletionItem>, typed: &str) -> Vec<lsp_types::CompletionItem> {
    let typed = typed.to_lowercase();
    let mut kept: Vec<_> = items
        .into_iter()
        .filter(|item| {
            let name = item.filter_text.as_deref().unwrap_or(&item.label);
            name.to_lowercase().starts_with(&typed)
        })
        .collect();
    kept.sort_by(|a, b| {
        let key = |item: &lsp_types::CompletionItem| item.sort_text.clone().unwrap_or_else(|| item.label.clone());
        key(a).cmp(&key(b))
    });
    kept
}

impl HoverProvider for ServerProviders {
    fn hover(&self, text: &Rope, offset: usize, _window: &mut Window, cx: &mut App) -> Task<Result<Option<Hover>>> {
        let waiting = self.0.ask("textDocument/hover", text, offset);
        cx.background_spawn(async move { answer(waiting).await })
    }
}

impl DefinitionProvider for ServerProviders {
    fn definitions(
        &self,
        text: &Rope,
        offset: usize,
        _window: &mut Window,
        cx: &mut App,
    ) -> Task<Result<Vec<LocationLink>>> {
        let waiting = self.0.ask("textDocument/definition", text, offset);
        cx.background_spawn(async move {
            let found: Option<GotoDefinitionResponse> = answer(waiting).await?;
            let link = |location: lsp_types::Location| LocationLink {
                origin_selection_range: None,
                target_uri: location.uri,
                target_range: location.range,
                target_selection_range: location.range,
            };
            Ok(match found {
                None => vec![],
                Some(GotoDefinitionResponse::Scalar(location)) => vec![link(location)],
                Some(GotoDefinitionResponse::Array(locations)) => locations.into_iter().map(link).collect(),
                Some(GotoDefinitionResponse::Link(links)) => links,
            })
        })
    }
}

/// The colors of BASIC, from this program's own tokens until the server gives them (`highlight`).
pub struct LocalColors;

impl DocumentRangeSemanticTokensProvider for LocalColors {
    fn legend(&self) -> SemanticTokensLegend {
        highlight::legend()
    }

    fn semantic_tokens(
        &self,
        text: &Rope,
        _range: Range<usize>,
        _window: &mut Window,
        cx: &mut App,
    ) -> Task<Result<SemanticTokens>> {
        let text = text.to_string();
        cx.background_spawn(async move { Ok(highlight::semantic_tokens(&text)) })
    }
}

#[cfg(test)]
mod tests {
    use super::{in_string_or_comment, keep_matching, word_before};
    use gpui_kit::component::input::Rope;
    use lsp_types::CompletionItem;

    /// A completion item with a label and, if given, a sort key.
    fn item(label: &str, sort: Option<&str>) -> CompletionItem {
        CompletionItem {
            label: label.into(),
            sort_text: sort.map(str::to_string),
            ..Default::default()
        }
    }

    #[test]
    fn the_typed_part_of_a_name_is_found() {
        let text = Rope::from("SUB Greet\nx = Gr");
        assert_eq!(word_before(&text, text.len()), "Gr");
        assert_eq!(word_before(&text, 3), "SUB");
        assert_eq!(word_before(&Rope::from("x = "), 4), "");
    }

    #[test]
    fn strings_and_comments_are_found() {
        assert!(in_string_or_comment("PRINT \"a"));
        assert!(!in_string_or_comment("PRINT \"a\"; b"));
        assert!(in_string_or_comment("x = 1 ' note"));
        assert!(!in_string_or_comment("PRINT \"it's\"; x"));
        assert!(in_string_or_comment("REM note"));
        assert!(in_string_or_comment("x = 1: rem note"));
        assert!(!in_string_or_comment("REMAINING = 1"));
        assert!(!in_string_or_comment("x = REM"));
    }

    #[test]
    fn only_names_that_start_with_it_are_kept_in_order() {
        let items = vec![
            item("Asc", None),
            item("Greet", Some("0")),
            item("GOTO", Some("1")),
            item("End", None),
        ];
        let kept: Vec<_> = keep_matching(items, "g").into_iter().map(|i| i.label).collect();
        assert_eq!(kept, ["Greet", "GOTO"]);
    }
}
