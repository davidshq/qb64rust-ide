//! What the variables of a stopped program hold: reading them from the debugger, the rows of the tabs Variables and Watch,
//! which rows are open, and what changed since the stop before (design D5 and D6 of the OpenSpec change `debugger`). It also
//! finds the variable that a place in the code names. Nothing here knows about the window.

use std::collections::{HashMap, HashSet};
use std::pin::Pin;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::dap_client::{DapClient, answer};

/// What a row of Watch says about an expression.
const NO_EXPRESSION: &str = "Watch takes a variable, an element or a member, and not an expression yet";

/// The adapter's name for the variables of the SUB or FUNCTION itself.
const LOCALS: &str = "Locals";

/// The owner of the watched names, where a scope has its SUB or FUNCTION.
const WATCHED: &str = "Watch";

/// A variable, an element of an array or a member of a record.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Node {
    /// Its name, such as `TOTAL` or `A(1)`.
    pub name: String,
    /// What it holds, as BASIC writes it.
    pub value: String,
    /// Its type, as BASIC spells it.
    pub kind: String,
    /// The number that the debugger gives its parts by; 0 when it has none.
    reference: i64,
    /// Its parts, read when its row is open.
    parts: Vec<Node>,
}

impl Node {
    /// Reads an answer of the adapter, whose value is called `value` in a list and `result` for one name.
    fn read(name: &str, value: &Value) -> Self {
        let text = |key: &str| value[key].as_str().unwrap_or_default().to_string();
        let held = if value["value"].is_string() { "value" } else { "result" };
        Self {
            name: name.to_string(),
            value: text(held),
            kind: text("type"),
            reference: value["variablesReference"].as_i64().unwrap_or(0),
            parts: Vec::new(),
        }
    }

    /// Whether it is a number or a string, which can be changed.
    fn is_plain(&self) -> bool {
        let collection = self.kind.starts_with("LIST") || self.kind.starts_with("MAP");
        let number = |c: char| c.is_ascii_digit() || "-.\"&".contains(c);
        let not_finite = ["inf", "nan"].contains(&self.value.to_lowercase().as_str());
        let plain = self.value.starts_with(number) || self.value.starts_with("CHR$(") || not_finite;
        self.reference == 0 && !collection && plain
    }
}

/// The variables of a SUB, a FUNCTION or the main module.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Scope {
    /// Whose they are, such as `SUB show`.
    owner: String,
    /// How deep the call is, which tells the calls of a SUB that calls itself apart.
    depth: usize,
    /// The number that a variable of it is changed by.
    reference: i64,
    nodes: Vec<Node>,
}

/// Where the program is stopped, as far as its values depend on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The number of the chosen SUB's frame at the adapter.
    pub frame: i64,
    /// `SUB show`, `FUNCTION twice&` or `Main module`.
    pub owner: String,
    /// How many calls lead to it.
    pub depth: usize,
}

/// All values of a stop that are shown.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Read {
    scopes: Vec<Scope>,
    watched: Vec<(String, Result<Node, String>)>,
}

/// How a value is named to the adapter when it is changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// The variable of this name in the list of this number.
    Listed(i64, String),
    /// A name that is watched.
    Named(String),
}

/// A row of Variables or Watch.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Row {
    /// What tells it from every other row, at the next stop too.
    pub key: String,
    /// How far it is indented.
    pub depth: usize,
    /// The variable's name, or whose variables follow.
    pub name: String,
    /// What it holds.
    pub value: String,
    /// Its type.
    pub kind: String,
    /// Why there is no value.
    pub note: String,
    /// Whether the variables of a SUB or of the main module follow.
    pub heading: bool,
    /// Whether its parts are shown; `None` when it has none.
    pub open: Option<bool>,
    /// Whether its value differs from the one at the stop before.
    pub changed: bool,
    /// How to change it; `None` when it cannot be.
    pub target: Option<Target>,
}

impl Row {
    /// What a screen reader says about it.
    pub fn says(&self) -> String {
        if self.heading {
            return self.name.clone();
        }
        if !self.note.is_empty() {
            return format!("{}: {}", self.name, self.note);
        }
        if self.kind.is_empty() && self.value.is_empty() {
            return self.name.clone();
        }
        let changed = if self.changed { ", changed" } else { "" };
        format!("{} = {}, {}{changed}", self.name, self.value, self.kind)
    }
}

/// The key of a part of `key`.
fn key_of(key: &str, name: &str) -> String {
    format!("{key}\n{name}")
}

/// The values of the last stop, and how they are shown.
#[derive(Default)]
pub struct Values {
    read: Read,
    /// Why the values could not be read.
    pub failed: Option<String>,
    /// Whether they are those of the program as it is stopped now.
    pub current: bool,
    /// The keys of the open rows. They stay for the next stop.
    pub open: HashSet<String>,
    /// The number of the stop they are of.
    stop: Option<u64>,
    /// What was shown at this stop and at the one before, each value by its key and the depth of its call.
    now: HashMap<(usize, String), String>,
    before: HashMap<(usize, String), String>,
}

impl Values {
    /// Forgets the values; what is open stays open for the next run.
    pub fn forget(&mut self) {
        *self = Self {
            open: std::mem::take(&mut self.open),
            ..Self::default()
        };
    }

    /// Takes the values of the stop `stop` in one piece.
    pub fn take(&mut self, stop: u64, read: Result<Read, String>) {
        if self.stop != Some(stop) {
            self.stop = Some(stop);
            self.before = std::mem::take(&mut self.now);
        }
        self.current = true;
        match read {
            Ok(read) => {
                self.failed = None;
                self.read = read;
            }
            Err(why) => {
                self.failed = Some(why);
                self.read = Read::default();
            }
        }
        let mut now = std::mem::take(&mut self.now);
        for scope in &self.read.scopes {
            note(&mut now, &scope.nodes, scope.depth, &scope.owner);
        }
        for (_, node) in &self.read.watched {
            if let Ok(node) = node {
                note(&mut now, std::slice::from_ref(node), 0, WATCHED);
            }
        }
        self.now = now;
    }

    /// Opens a row, or closes it.
    pub fn toggle(&mut self, key: &str) {
        if !self.open.remove(key) {
            self.open.insert(key.to_string());
        }
    }

    /// The rows of the Variables tab.
    pub fn variables(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        for scope in &self.read.scopes {
            rows.push(Row {
                key: scope.owner.clone(),
                name: scope.owner.clone(),
                heading: true,
                ..Row::default()
            });
            for node in &scope.nodes {
                let target = Target::Listed(scope.reference, node.name.clone());
                self.add_rows(&mut rows, node, (&scope.owner, scope.depth), 1, target);
            }
        }
        rows
    }

    /// The rows of the Watch tab for these names. One without a value yet has its name only.
    pub fn watched(&self, names: &[String]) -> Vec<Row> {
        let mut rows = Vec::new();
        for name in names {
            let read = self.read.watched.iter().find(|(of, _)| of == name);
            match read {
                Some((_, Ok(node))) => {
                    self.add_rows(&mut rows, node, (WATCHED, 0), 0, Target::Named(name.clone()));
                }
                read => rows.push(Row {
                    key: key_of(WATCHED, name),
                    name: name.clone(),
                    note: read.and_then(|(_, node)| node.clone().err()).unwrap_or_default(),
                    ..Row::default()
                }),
            }
        }
        rows
    }

    /// Adds the row of `node`, and those of its parts when it is open. `of` is the key of what it is a part of, and the
    /// depth of the call.
    fn add_rows(&self, rows: &mut Vec<Row>, node: &Node, of: (&str, usize), indent: usize, target: Target) {
        let key = key_of(of.0, &node.name);
        let open = self.open.contains(&key);
        let before = self.before.get(&(of.1, key.clone()));
        rows.push(Row {
            depth: indent,
            name: node.name.clone(),
            value: node.value.clone(),
            kind: node.kind.clone(),
            open: (node.reference != 0).then_some(open),
            changed: before.is_some_and(|before| *before != node.value),
            target: node.is_plain().then_some(target),
            key: key.clone(),
            ..Row::default()
        });
        if open {
            for part in &node.parts {
                let target = Target::Listed(node.reference, part.name.clone());
                self.add_rows(rows, part, (&key, of.1), indent + 1, target);
            }
        }
    }
}

/// Notes what `nodes` and their parts hold.
fn note(now: &mut HashMap<(usize, String), String>, nodes: &[Node], depth: usize, of: &str) {
    for node in nodes {
        let key = key_of(of, &node.name);
        note(now, &node.parts, depth, &key);
        now.insert((depth, key), node.value.clone());
    }
}

/// Asks the debugger for the variables at `place`, for the parts of the `open` ones, and for the watched `names`.
pub async fn read(client: &DapClient, place: Place, open: HashSet<String>, names: Vec<String>) -> Result<Read, String> {
    let scopes = answer(client.request("scopes", json!({ "frameId": place.frame }))).await?;
    let mut read = Read::default();
    for scope in scopes["scopes"].as_array().into_iter().flatten() {
        let reference = scope["variablesReference"].as_i64().unwrap_or(0);
        if reference == 0 {
            continue;
        }
        let name = scope["name"].as_str().unwrap_or_default();
        let (owner, depth) = if name == LOCALS {
            (place.owner.clone(), place.depth)
        } else {
            (name.to_string(), 0)
        };
        let nodes = parts_of(client, reference, &owner, &open).await?;
        read.scopes.push(Scope {
            owner,
            depth,
            reference,
            nodes,
        });
    }
    for name in names {
        let node = watch(client, &name, place.frame, &open).await;
        read.watched.push((name, node));
    }
    Ok(read)
}

/// What a watched name holds, or why there is no value.
async fn watch(client: &DapClient, name: &str, frame: i64, open: &HashSet<String>) -> Result<Node, String> {
    if !is_place(name) {
        return Err(NO_EXPRESSION.into());
    }
    let asked = json!({ "expression": name, "frameId": frame, "context": "watch" });
    let mut node = Node::read(name, &answer(client.request("evaluate", asked)).await?);
    let key = key_of(WATCHED, name);
    if node.reference != 0 && open.contains(&key) {
        node.parts = parts_of(client, node.reference, &key, open).await?;
    }
    Ok(node)
}

/// The variables, elements or members of the number `reference`, whose key is `of`.
fn parts_of<'a>(
    client: &'a DapClient,
    reference: i64,
    of: &'a str,
    open: &'a HashSet<String>,
) -> Pin<Box<dyn Future<Output = Result<Vec<Node>, String>> + 'a>> {
    Box::pin(async move {
        let asked = json!({ "variablesReference": reference });
        let found = answer(client.request("variables", asked)).await?;
        let mut nodes = Vec::new();
        for item in found["variables"].as_array().into_iter().flatten() {
            let mut node = Node::read(item["name"].as_str().unwrap_or_default(), item);
            let key = key_of(of, &node.name);
            if node.reference != 0 && open.contains(&key) {
                node.parts = parts_of(client, node.reference, &key, open).await?;
            }
            nodes.push(node);
        }
        Ok(nodes)
    })
}

/// Asks the debugger for the value of the name under the mouse. The task ends with it and its type, or with nothing when
/// it is no variable.
pub async fn under_mouse(client: Arc<DapClient>, name: String, frame: i64) -> Option<(String, String)> {
    let asked = json!({ "expression": name, "frameId": frame, "context": "hover" });
    let asked = client.request("evaluate", asked);
    // Only the session keeps the debugger running.
    drop(client);
    let node = Node::read(&name, &answer(asked).await.ok()?);
    Some((node.value, node.kind))
}

// Names in the code.

/// Whether a character can be in a name.
fn in_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The characters that end a name with its type.
const SUFFIXES: [char; 7] = ['$', '%', '&', '!', '#', '~', '`'];

/// The length of the name that `text` starts with, with its suffix.
fn name_length(text: &str) -> Option<usize> {
    if !text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
        return None;
    }
    let after = text.trim_start_matches(in_name).trim_start_matches(SUFFIXES);
    Some(text.len() - after.len())
}

/// The length of the subscripts that `text` starts with, when all of them are constants.
fn constant_subscripts(text: &str) -> Option<usize> {
    let (inside, _) = text.strip_prefix('(')?.split_once(')')?;
    let constant = |part: &str| {
        let part = part.trim();
        let digits = part.strip_prefix('-').unwrap_or(part);
        !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
    };
    inside.split(',').all(constant).then_some(inside.len() + 2)
}

/// Whether `text` is a variable, an element with constant subscripts, or a member.
fn is_place(text: &str) -> bool {
    let mut rest = text;
    loop {
        let Some(length) = name_length(rest) else { return false };
        rest = &rest[length..];
        rest = &rest[constant_subscripts(rest).unwrap_or(0)..];
        match rest.strip_prefix('.') {
            Some(member) => rest = member,
            None => return rest.is_empty(),
        }
    }
}

/// The variable, the element or the member that the name around the byte `at` of a line of code stands for: `p.x` for the
/// `x` in it, `a(2)` for its `a`, and only `a` for `a(i)`. `None` when there is no name, or when it is a member of an
/// element whose subscript is not a constant.
pub fn place_at(line: &str, at: usize) -> Option<String> {
    let mut start = line[..at].trim_end_matches(in_name).len();
    let mut end = start + name_length(&line[start..])?;
    if end < at {
        return None;
    }
    end += constant_subscripts(&line[end..]).unwrap_or(0);
    while let Some(before) = line[..start].strip_suffix('.') {
        let mut record = before;
        if before.ends_with(')') {
            let open = before.rfind('(')?;
            if constant_subscripts(&before[open..]) != Some(before.len() - open) {
                return None;
            }
            record = &before[..open];
        }
        let name = record.trim_end_matches(SUFFIXES).trim_end_matches(in_name).len();
        name_length(&record[name..])?;
        start = name;
    }
    Some(line[start..end].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dap_client::StandIn;

    /// Reads the values at a stop in `SUB show`, called from the main module, where `n` holds `n` and `a(2)` holds `second`.
    fn stop(values: &mut Values, stop: u64, depth: usize, n: i32, second: i32, names: &[&str]) {
        let (client, stand_in) = StandIn::client();
        stand_in.answer("scopes", |_| {
            Ok(json!({ "scopes": [
                { "name": "Locals", "variablesReference": 1 },
                { "name": "Main module", "variablesReference": 2 },
            ] }))
        });
        let item = |name: &str, value: String, kind: &str, reference: i64| json!({ "name": name, "value": value, "type": kind, "variablesReference": reference });
        stand_in.answer("variables", move |asked| {
            Ok(json!({ "variables": match asked["variablesReference"].as_i64() {
                Some(1) => vec![item("N", n.to_string(), "INTEGER", 0)],
                Some(2) => vec![item("A", "(1 TO 2)".into(), "SINGLE", 3), item("S", "\"x\"".into(), "STRING", 0)],
                _ => vec![item("A(1)", "1".into(), "SINGLE", 0), item("A(2)", second.to_string(), "SINGLE", 0)],
            } }))
        });
        stand_in.answer("evaluate", move |asked| match asked["expression"].as_str() {
            Some("a") => Ok(json!({ "result": "(1 TO 2)", "type": "SINGLE", "variablesReference": 3 })),
            Some("n") => Ok(json!({ "result": n.to_string(), "type": "INTEGER", "variablesReference": 0 })),
            _ => Err("not a variable here".into()),
        });
        let place = Place {
            frame: 100,
            owner: "SUB show".into(),
            depth,
        };
        let names = names.iter().map(|name| (*name).to_string()).collect();
        let read = smol::block_on(read(&client, place, values.open.clone(), names));
        values.take(stop, read);
    }

    /// The rows as a screen reader says them, each indented.
    fn said(rows: &[Row]) -> Vec<String> {
        let says = |row: &Row| format!("{}{}", " ".repeat(row.depth), row.says());
        rows.iter().map(says).collect()
    }

    #[test]
    fn a_row_opens_and_stays_open_and_what_changed_stands_out() {
        let mut values = Values::default();
        stop(&mut values, 1, 1, 5, 2, &[]);
        let closed = [
            "SUB show",
            " N = 5, INTEGER",
            "Main module",
            " A = (1 TO 2), SINGLE",
            " S = \"x\", STRING",
        ];
        assert_eq!(said(&values.variables()), closed);
        let array = values.variables()[3].key.clone();
        values.toggle(&array);
        // Reading again at the same stop changes nothing else.
        stop(&mut values, 1, 1, 5, 2, &[]);
        assert_eq!(
            said(&values.variables())[4..6],
            ["  A(1) = 1, SINGLE", "  A(2) = 2, SINGLE"]
        );
        stop(&mut values, 2, 1, 5, 7, &[]);
        let rows = values.variables();
        assert_eq!(said(&rows)[4..6], ["  A(1) = 1, SINGLE", "  A(2) = 7, SINGLE, changed"]);
        assert_eq!(rows.iter().filter(|row| row.changed).count(), 1);
        stop(&mut values, 3, 1, 5, 7, &[]);
        assert!(!values.variables().iter().any(|row| row.changed));
    }

    /// The `n` of another call of the SUB is another variable.
    #[test]
    fn a_call_of_itself_has_variables_of_its_own() {
        let mut values = Values::default();
        stop(&mut values, 1, 1, 5, 2, &[]);
        stop(&mut values, 2, 2, 4, 2, &[]);
        assert!(!values.variables().iter().any(|row| row.changed));
        stop(&mut values, 3, 2, 3, 2, &[]);
        assert_eq!(said(&values.variables())[1], " N = 3, INTEGER, changed");
    }

    #[test]
    fn a_watched_name_has_its_value_or_says_why_not() {
        let mut values = Values::default();
        let names = ["a", "n", "gone", "x + 1"];
        let all: Vec<String> = names.iter().map(|name| (*name).to_string()).collect();
        assert_eq!(said(&values.watched(&all)), names, "before a stop there are the names");
        stop(&mut values, 1, 1, 5, 2, &names);
        let array = values.watched(&all)[0].key.clone();
        values.toggle(&array);
        stop(&mut values, 2, 1, 6, 2, &names);
        assert_eq!(
            said(&values.watched(&all)),
            [
                "a = (1 TO 2), SINGLE",
                " A(1) = 1, SINGLE",
                " A(2) = 2, SINGLE",
                "n = 6, INTEGER, changed",
                "gone: not a variable here",
                "x + 1: Watch takes a variable, an element or a member, and not an expression yet",
            ]
        );
    }

    #[test]
    fn only_a_number_or_a_string_can_be_changed() {
        let mut values = Values::default();
        stop(&mut values, 1, 1, 5, 2, &["n"]);
        let targets: Vec<_> = values.variables().into_iter().map(|row| row.target).collect();
        let listed = |reference, name: &str| Some(Target::Listed(reference, name.into()));
        assert_eq!(targets, [None, listed(1, "N"), None, None, listed(2, "S")]);
        let row = &values.watched(&["n".to_string()])[0];
        assert_eq!(row.target, Some(Target::Named("n".into())));
        for (value, kind, plain) in [
            ("-1.5", "SINGLE", true),
            ("CHR$(9) + \"a\"", "STRING", true),
            ("inf", "DOUBLE", true),
            ("2 items", "LIST OF STRING", false),
            ("not listed: more than 1000", "", false),
        ] {
            let node = Node {
                value: value.into(),
                kind: kind.into(),
                ..Node::default()
            };
            assert_eq!(node.is_plain(), plain, "{value}");
        }
    }

    #[test]
    fn values_that_cannot_be_read_say_why() {
        let mut values = Values::default();
        stop(&mut values, 1, 1, 5, 2, &[]);
        values.take(2, Err("no".into()));
        assert_eq!(values.failed.as_deref(), Some("no"));
        assert!(values.variables().is_empty());
        values.forget();
        assert_eq!(values.failed, None);
        assert!(!values.current);
    }

    #[test]
    fn a_place_is_a_variable_an_element_or_a_member() {
        for text in [
            "x",
            "total&",
            "a(2)",
            "a(1, -2)",
            "p.x",
            "army(3).name",
            "_x",
            "n~%%",
            "s$",
        ] {
            assert!(is_place(text), "{text}");
        }
        for text in ["", "x + 1", "a(i)", "a(", "p.", "2", "x y", "-x", "f(1", "a(1)(2)"] {
            assert!(!is_place(text), "{text}");
        }
    }

    #[test]
    fn the_place_in_the_code_is_found() {
        // The place is that of the character after `^`.
        for (line, found) in [
            ("^x = 1", Some("x")),
            ("x = tot^al& + 1", Some("total&")),
            ("PRINT ^a(2)", Some("a(2)")),
            ("PRINT ^a(i)", Some("a")),
            ("PRINT a(^i)", Some("i")),
            ("PRINT ^p.x", Some("p")),
            ("PRINT p.^x", Some("p.x")),
            ("PRINT army(3).^men(2)", Some("army(3).men(2)")),
            ("PRINT army(i).^men", None),
            ("PRINT army(i)^", None),
            ("x = ^21", None),
            ("x ^= 21", None),
            ("x^ = 21", Some("x")),
            ("^", None),
        ] {
            let at = line.find('^').unwrap();
            assert_eq!(place_at(&line.replace('^', ""), at).as_deref(), found, "{line}");
        }
    }
}
