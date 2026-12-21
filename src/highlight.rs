//! Colors for BASIC, as semantic tokens for the editor.
//!
//! This is a stand-in. The language server does not answer `textDocument/semanticTokens` yet, and there is no
//! Tree-sitter grammar for QB64. So this file tells comments, strings, numbers and a short list of keywords
//! apart by itself. When the server gives tokens, this file goes.

use gpui_kit::App;
use gpui_kit::component::highlighter::{GrammarConfig, LanguageRegistry};
use gpui_kit::component::input::language_config::LanguageConfig;
use gpui_kit::component::input::{AutoClosingPair, BracketPair, set_language_config};
use lsp_types::{SemanticToken, SemanticTokenType, SemanticTokens, SemanticTokensLegend};

/// The editor's name for BASIC.
pub const LANGUAGE: &str = "qb64";

/// Registers `qb64` with the editor. The editor paints semantic tokens and diagnostics only for a language that
/// has a tree-sitter grammar, so `qb64` takes the JSON grammar gpui-kit builds in, with an empty highlights query:
/// it parses, and draws nothing of its own. The pairs the editor closes by itself are `()` and `""` only: the
/// editor's default also closes `'`, which in BASIC starts a comment, and `[]` and `{}`, which BASIC does not use.
pub fn register(cx: &mut App) {
    let config = GrammarConfig::new(LANGUAGE, tree_sitter_json::LANGUAGE.into(), vec![], "", "", "");
    LanguageRegistry::singleton().register(LANGUAGE, &config);
    let pairs = [("(", ")"), ("\"", "\"")];
    let editing = LanguageConfig::default()
        .brackets([BracketPair::new("(", ")")])
        .auto_closing_pairs(pairs.map(|(open, close)| AutoClosingPair::new(open, close)));
    set_language_config(LANGUAGE, editing, cx);
}

/// The kinds of token, in the order of the legend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A word of the language.
    Keyword,
    /// A quoted string.
    Text,
    /// From `'` or `REM` to the end of the line.
    Comment,
    /// A number.
    Number,
}

/// The names the editor's theme gives colors to, one per `Kind`.
pub fn legend() -> SemanticTokensLegend {
    SemanticTokensLegend {
        token_types: ["keyword", "string", "comment", "number"]
            .map(SemanticTokenType::new)
            .to_vec(),
        token_modifiers: vec![],
    }
}

/// Statements, operators and types a first program meets. Not the language's whole list.
const KEYWORDS: &[&str] = &[
    "AND",
    "AS",
    "BEEP",
    "CALL",
    "CASE",
    "CIRCLE",
    "CLOSE",
    "CLS",
    "COLOR",
    "CONST",
    "DATA",
    "DECLARE",
    "DIM",
    "DO",
    "DOUBLE",
    "ELSE",
    "ELSEIF",
    "END",
    "EXIT",
    "FOR",
    "FUNCTION",
    "GET",
    "GOSUB",
    "GOTO",
    "IF",
    "INPUT",
    "INTEGER",
    "IS",
    "LET",
    "LINE",
    "LOCATE",
    "LONG",
    "LOOP",
    "MOD",
    "NEXT",
    "NOT",
    "ON",
    "OPEN",
    "OPTION",
    "OR",
    "OUTPUT",
    "PAINT",
    "PLAY",
    "PRINT",
    "PSET",
    "PUT",
    "RANDOMIZE",
    "READ",
    "REDIM",
    "RESTORE",
    "RETURN",
    "SCREEN",
    "SELECT",
    "SHARED",
    "SINGLE",
    "SLEEP",
    "SOUND",
    "STATIC",
    "STEP",
    "STRING",
    "SUB",
    "SWAP",
    "SYSTEM",
    "THEN",
    "TO",
    "TYPE",
    "UNTIL",
    "USING",
    "WEND",
    "WHILE",
    "XOR",
];

/// One token: its line, its first column and its length, both in UTF-16 units as the protocol counts them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    /// The line, counted from 0.
    pub line: u32,
    /// The first column, counted from 0.
    pub start: u32,
    /// The length.
    pub length: u32,
    /// What it is.
    pub kind: Kind,
}

/// The tokens of one line.
fn line_tokens(line: u32, text: &str, tokens: &mut Vec<Token>) {
    let chars: Vec<char> = text.chars().collect();
    // The UTF-16 column of each character, and of the end of the line.
    let mut columns = Vec::with_capacity(chars.len() + 1);
    let mut column = 0;
    for c in &chars {
        columns.push(column);
        column += c.len_utf16() as u32;
    }
    columns.push(column);
    let mut push = |from: usize, to: usize, kind| {
        tokens.push(Token {
            line,
            start: columns[from],
            length: columns[to] - columns[from],
            kind,
        });
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            push(i, chars.len(), Kind::Comment);
            return;
        }
        if c == '"' {
            let end = chars[i + 1..]
                .iter()
                .position(|&c| c == '"')
                .map_or(chars.len(), |p| i + p + 2);
            push(i, end, Kind::Text);
            i = end;
        } else if c.is_ascii_digit() {
            let end = chars[i..]
                .iter()
                .position(|c| !(c.is_ascii_alphanumeric() || *c == '.'))
                .map_or(chars.len(), |p| i + p);
            push(i, end, Kind::Number);
            i = end;
        } else if c.is_alphabetic() || c == '_' {
            let end = chars[i..]
                .iter()
                .position(|c| !(c.is_alphanumeric() || *c == '_'))
                .map_or(chars.len(), |p| i + p);
            let word: String = chars[i..end].iter().collect::<String>().to_ascii_uppercase();
            if word == "REM" {
                push(i, chars.len(), Kind::Comment);
                return;
            }
            if KEYWORDS.contains(&word.as_str()) {
                push(i, end, Kind::Keyword);
            }
            i = end;
        } else {
            i += 1;
        }
    }
}

/// The tokens of a whole text, in order.
pub fn tokens(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    for (line, content) in text.lines().enumerate() {
        line_tokens(line as u32, content, &mut tokens);
    }
    tokens
}

/// The tokens of a text in the protocol's form, where each token's place is counted from the one before it.
pub fn semantic_tokens(text: &str) -> SemanticTokens {
    let mut data = Vec::new();
    let (mut last_line, mut last_start) = (0, 0);
    for token in tokens(text) {
        let delta_line = token.line - last_line;
        let delta_start = if delta_line == 0 {
            token.start - last_start
        } else {
            token.start
        };
        data.push(SemanticToken {
            delta_line,
            delta_start,
            length: token.length,
            token_type: token.kind as u32,
            token_modifiers_bitset: 0,
        });
        (last_line, last_start) = (token.line, token.start);
    }
    SemanticTokens { result_id: None, data }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A token, written short.
    fn t(line: u32, start: u32, length: u32, kind: Kind) -> Token {
        Token {
            line,
            start,
            length,
            kind,
        }
    }

    #[test]
    fn a_line_is_split_into_its_tokens() {
        let found = tokens("PRINT \"Hi\"; 42 ' say it\nrem all of this\nx = y1");
        assert_eq!(
            found,
            vec![
                t(0, 0, 5, Kind::Keyword),
                t(0, 6, 4, Kind::Text),
                t(0, 12, 2, Kind::Number),
                t(0, 15, 8, Kind::Comment),
                t(1, 0, 15, Kind::Comment),
            ]
        );
    }

    #[test]
    fn a_string_with_no_closing_quote_ends_with_its_line() {
        assert_eq!(tokens("a$ = \"open"), vec![t(0, 5, 5, Kind::Text)]);
    }

    #[test]
    fn places_are_counted_from_the_token_before() {
        let data = semantic_tokens("IF x THEN\n  END IF").data;
        let places: Vec<(u32, u32, u32)> = data.iter().map(|t| (t.delta_line, t.delta_start, t.length)).collect();
        assert_eq!(places, vec![(0, 0, 2), (0, 5, 4), (1, 2, 3), (0, 4, 2)]);
    }
}
