//! BASIC as the editor knows it. What each word of a program is comes from the language server
//! (`providers::ServerColors`), so this file holds no word of the language.

use gpui_kit::App;
use gpui_kit::component::input::language_config::LanguageConfig;
use gpui_kit::component::input::{AutoClosingPair, BracketPair, set_language_config};
use lsp_types::{SemanticTokenType, SemanticTokensLegend};

/// The editor's name for BASIC.
pub const LANGUAGE: &str = "qb64";

/// The editor's name for text without colors.
pub const PLAIN: &str = "text";

/// Registers `qb64` with the editor. The pairs the editor closes by itself are `()` and `""` only: the editor's
/// default also closes `'`, which in BASIC starts a comment, and `[]` and `{}`, which BASIC does not use. In plain text
/// it closes none.
pub fn register(cx: &mut App) {
    let pairs = [("(", ")"), ("\"", "\"")];
    let editing = LanguageConfig::default()
        .brackets([BracketPair::new("(", ")")])
        .auto_closing_pairs(pairs.map(|(open, close)| AutoClosingPair::new(open, close)));
    set_language_config(LANGUAGE, editing, cx);
    set_language_config(PLAIN, LanguageConfig::default().brackets([]).auto_closing_pairs([]), cx);
}

/// The server's kinds of token under the names that the themes give colors to. The themes have no `macro`, the server's
/// name for a metacommand such as `$CONSOLE`.
pub fn legend(server: &[String]) -> SemanticTokensLegend {
    let name = |kind: &String| match kind.as_str() {
        "macro" => SemanticTokenType::new("preproc"),
        other => SemanticTokenType::from(other.to_string()),
    };
    SemanticTokensLegend {
        token_types: server.iter().map(name).collect(),
        token_modifiers: vec![],
    }
}
