//! A small language server client: it starts `qb64rust lsp` and speaks JSON-RPC with it over its pipes.
//!
//! Nothing here knows about the window. A request gives a channel that the answer arrives on, and what the server
//! sends unasked (its diagnostics) arrives on `notifications`.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use smol::channel::{Receiver, Sender};

/// An answer to a request: the `result`, or the server's error message.
pub type Answer = Result<Value, String>;

/// A method and its parameters, sent by the server without a request.
pub type Notification = (String, Value);

/// Writes one message with its `Content-Length` header.
pub fn write_message(out: &mut impl Write, message: &Value) -> std::io::Result<()> {
    let body = message.to_string();
    write!(out, "Content-Length: {}\r\n\r\n{}", body.len(), body)?;
    out.flush()
}

/// Reads one message; `None` at the end of the stream or on a message that is not JSON.
pub fn read_message(input: &mut impl BufRead) -> Option<Value> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some(value) = line.strip_prefix("Content-Length:") {
            length = value.trim().parse::<usize>().ok();
        }
    }
    let mut body = vec![0; length?];
    input.read_exact(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
}

/// The `file:` address of a path, as the server reads it: `/` between the parts, and every byte that is not a
/// letter, a digit or one of `-._~/:` written as `%XX`.
pub fn file_uri(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let mut uri = String::from(if text.starts_with('/') { "file://" } else { "file:///" });
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/:".contains(&byte) {
            uri.push(byte as char);
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

/// The path a `file:` address names, `None` for another kind of address. The server writes a drive's colon as `%3A`,
/// so addresses are compared as paths, never as text.
pub fn path_of(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let mut bytes = Vec::with_capacity(rest.len());
    let mut left = rest.bytes();
    while let Some(byte) = left.next() {
        if byte == b'%' {
            let digits = [left.next()?, left.next()?];
            bytes.push(u8::from_str_radix(std::str::from_utf8(&digits).ok()?, 16).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    let text = String::from_utf8(bytes).ok()?;
    if !text.starts_with('/') {
        // `server/share/a.bas` is a file on a network share, which only Windows names so.
        return cfg!(windows).then(|| PathBuf::from(format!(r"\\{}", text.replace('/', r"\"))));
    }
    // `/C:/games` is `C:\games`.
    let drive = text.as_bytes().get(2) == Some(&b':') && text.starts_with('/');
    Some(if drive {
        PathBuf::from(text[1..].replace('/', std::path::MAIN_SEPARATOR_STR))
    } else {
        PathBuf::from(text)
    })
}

/// What the reader thread and the callers share.
struct Shared {
    stdin: Mutex<Box<dyn Write + Send>>,
    waiting: Mutex<HashMap<i64, Sender<Answer>>>,
}

impl Shared {
    /// Sends one message to the server. A failure means the server is gone, and the caller's channel then closes.
    fn send(&self, message: &Value) {
        if let Ok(mut stdin) = self.stdin.lock() {
            let _ = write_message(&mut *stdin, message);
        }
    }
}

/// A running `qb64rust lsp`.
pub struct LspClient {
    shared: Arc<Shared>,
    next_id: AtomicI64,
    /// The server's process; `None` for a test's stand-in.
    child: Mutex<Option<Child>>,
    /// What the server says it can do.
    pub capabilities: Value,
    /// The server's kinds of token, in the order it numbers them; empty when it gives no colors.
    pub token_types: Vec<String>,
    /// What the server sends unasked.
    pub notifications: Receiver<Notification>,
    /// What answers in place of a server in a window's test.
    #[cfg(test)]
    stand_in: Option<Arc<StandIn>>,
}

impl LspClient {
    /// Starts the server `compiler lsp` in `folder` and does the opening handshake.
    pub fn start(compiler: &Path, folder: &Path) -> anyhow::Result<Arc<Self>> {
        let mut command = Command::new(compiler);
        command
            .arg("lsp")
            .current_dir(folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        crate::compiler::no_console_window(&mut command);
        let mut child = command.spawn()?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| anyhow::anyhow!("the server has no input pipe"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| anyhow::anyhow!("the server has no output pipe"))?;
        let shared = Arc::new(Shared {
            stdin: Mutex::new(Box::new(stdin)),
            waiting: Mutex::new(HashMap::new()),
        });
        let (notify, notifications) = smol::channel::unbounded();
        let reader = shared.clone();
        std::thread::spawn(move || read_loop(BufReader::new(stdout), &reader, &notify));
        let mut client = Self {
            shared,
            next_id: AtomicI64::new(1),
            child: Mutex::new(Some(child)),
            capabilities: Value::Null,
            token_types: Vec::new(),
            notifications,
            #[cfg(test)]
            stand_in: None,
        };
        let answer = client.request(
            "initialize",
            json!({
                "processId": std::process::id(),
                "rootUri": file_uri(folder),
                // The server looks for the program of an include file only in its workspace. A file may be opened from
                // anywhere, so that is the whole drive; it looks no further than the folders above the file.
                "workspaceFolders": workspace_folders(folder),
                "capabilities": {},
            }),
        );
        let able = smol::block_on(answer.recv())?.map_err(|e| anyhow::anyhow!("initialize failed: {e}"))?;
        let kinds = &able["capabilities"]["semanticTokensProvider"]["legend"]["tokenTypes"];
        client.token_types = serde_json::from_value(kinds.clone()).unwrap_or_default();
        client.capabilities = able["capabilities"].clone();
        client.notify("initialized", json!({}));
        Ok(Arc::new(client))
    }

    /// Sends a request; its answer arrives on the channel given back. The channel closes if the server ends first.
    pub fn request(&self, method: &str, params: Value) -> Receiver<Answer> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (answer, receiver) = smol::channel::bounded(1);
        #[cfg(test)]
        if let Some(stand_in) = &self.stand_in {
            if stand_in.held.lock().unwrap().as_deref() == Some(method) {
                *stand_in.waiting.lock().unwrap() = Some(answer);
            } else {
                let found = stand_in.answers.lock().unwrap().get(method).cloned();
                let _ = answer.try_send(found.unwrap_or(Ok(Value::Null)));
            }
            let mut sent = stand_in.sent.lock().unwrap();
            sent.push(json!({ "method": method, "params": params }));
            return receiver;
        }
        if let Ok(mut waiting) = self.shared.waiting.lock() {
            waiting.insert(id, answer);
        }
        self.shared
            .send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        receiver
    }

    /// Sends a notification, which has no answer.
    pub fn notify(&self, method: &str, params: Value) {
        #[cfg(test)]
        if let Some(stand_in) = &self.stand_in {
            let mut sent = stand_in.sent.lock().unwrap();
            sent.push(json!({ "method": method, "params": params }));
            return;
        }
        self.shared
            .send(&json!({ "jsonrpc": "2.0", "method": method, "params": params }));
    }
}

impl Drop for LspClient {
    fn drop(&mut self) {
        self.notify("exit", Value::Null);
        if let Ok(Some(child)) = self.child.lock().as_deref_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// The roots of the drives of `folder` and of the user's Documents, as the server's workspace.
fn workspace_folders(folder: &Path) -> Vec<Value> {
    let root = |path: &Path| path.ancestors().last().map(Path::to_path_buf);
    let mut roots: Vec<PathBuf> = [root(folder), dirs::document_dir().and_then(|d| root(&d))]
        .into_iter()
        .flatten()
        .filter(|root| root.is_absolute())
        .collect();
    roots.dedup();
    roots
        .iter()
        .map(|root| json!({ "uri": file_uri(root), "name": root.to_string_lossy() }))
        .collect()
}

/// Reads the server's messages until its output ends, and hands each to whoever waits for it.
fn read_loop(mut input: impl BufRead, shared: &Shared, notify: &Sender<Notification>) {
    while let Some(message) = read_message(&mut input) {
        let id = message.get("id").cloned();
        let method = message.get("method").and_then(Value::as_str).map(str::to_string);
        match (id, method) {
            // A request of the server's own, such as a question about settings: this client has none to give.
            (Some(id), Some(_)) => shared.send(&json!({ "jsonrpc": "2.0", "id": id, "result": null })),
            (None, Some(method)) => {
                let _ = notify.try_send((method, message.get("params").cloned().unwrap_or(Value::Null)));
            }
            (Some(id), None) => {
                let waiting = id.as_i64().and_then(|id| shared.waiting.lock().ok()?.remove(&id));
                if let Some(answer) = waiting {
                    let result = match message.get("error") {
                        Some(error) => Err(error
                            .get("message")
                            .and_then(Value::as_str)
                            .unwrap_or("error")
                            .to_string()),
                        None => Ok(message.get("result").cloned().unwrap_or(Value::Null)),
                    };
                    let _ = answer.try_send(result);
                }
            }
            (None, None) => {}
        }
    }
    // The server is gone: close every waiting channel, so that no caller waits for ever.
    if let Ok(mut waiting) = shared.waiting.lock() {
        waiting.clear();
    }
}

/// A stand-in for the server, for the window's tests: it keeps every message the window sends and answers a request at
/// once with what the test gave for its method, else with null.
#[cfg(test)]
pub struct StandIn {
    answers: Mutex<HashMap<String, Answer>>,
    sent: Mutex<Vec<Value>>,
    /// The method whose answer waits, and the last request of it.
    held: Mutex<Option<String>>,
    waiting: Mutex<Option<Sender<Answer>>>,
    notify: Sender<Notification>,
}

#[cfg(test)]
impl StandIn {
    /// A client whose server is the stand-in, and the stand-in.
    pub fn client() -> (Arc<LspClient>, Arc<Self>) {
        Self::client_able(Value::Null)
    }

    /// [`StandIn::client`] with these capabilities.
    pub fn client_able(capabilities: Value) -> (Arc<LspClient>, Arc<Self>) {
        let (notify, notifications) = smol::channel::unbounded();
        let stand_in = Arc::new(Self {
            answers: Mutex::default(),
            sent: Mutex::default(),
            held: Mutex::default(),
            waiting: Mutex::default(),
            notify,
        });
        let client = LspClient {
            shared: Arc::new(Shared {
                stdin: Mutex::new(Box::new(std::io::sink())),
                waiting: Mutex::default(),
            }),
            next_id: AtomicI64::new(1),
            child: Mutex::new(None),
            capabilities,
            token_types: ["keyword", "function", "type", "string", "number", "comment", "macro"]
                .map(String::from)
                .to_vec(),
            notifications,
            stand_in: Some(stand_in.clone()),
        };
        (Arc::new(client), stand_in)
    }

    /// Sets the answer to a method, `Value::Null` being the answer to one that has none.
    pub fn answer(&self, method: &str, answer: Value) {
        self.answers.lock().unwrap().insert(method.into(), Ok(answer));
    }

    /// Makes the server refuse a method, with this message.
    pub fn refuse(&self, method: &str, message: &str) {
        self.answers.lock().unwrap().insert(method.into(), Err(message.into()));
    }

    /// Makes the answers of a method wait for [`StandIn::release`].
    pub fn hold(&self, method: &str) {
        *self.held.lock().unwrap() = Some(method.into());
    }

    /// Answers the last request that waits.
    pub fn release(&self, answer: Value) {
        let waiting = self.waiting.lock().unwrap().take().expect("a request waits");
        waiting.try_send(Ok(answer)).unwrap();
    }

    /// Sends the window a notification.
    pub fn notify(&self, method: &str, params: Value) {
        self.notify.try_send((method.into(), params)).unwrap();
    }

    /// The parameters of the messages of a method the window has sent, in order.
    pub fn sent(&self, method: &str) -> Vec<Value> {
        let sent = self.sent.lock().unwrap();
        let of_method = sent.iter().filter(|m| m["method"] == method);
        of_method.map(|m| m["params"].clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_written_is_read_back() {
        let mut bytes = Vec::new();
        let message = json!({ "jsonrpc": "2.0", "method": "x", "params": { "text": "größe" } });
        write_message(&mut bytes, &message).unwrap();
        write_message(&mut bytes, &json!(2)).unwrap();
        let mut input = BufReader::new(bytes.as_slice());
        assert_eq!(read_message(&mut input), Some(message));
        assert_eq!(read_message(&mut input), Some(json!(2)));
        assert_eq!(read_message(&mut input), None);
    }

    #[test]
    fn a_path_becomes_a_file_address() {
        assert_eq!(
            file_uri(Path::new(r"C:\my games\a#1.bas")),
            "file:///C:/my%20games/a%231.bas"
        );
        assert_eq!(file_uri(Path::new("/home/me/a.bas")), "file:///home/me/a.bas");
    }

    /// An address gives its path back, as this client writes it and as the server does.
    #[test]
    fn a_file_address_becomes_a_path() {
        #[cfg(windows)]
        for uri in ["file:///C:/my%20games/a%231.bas", "file:///C%3A/my%20games/a%231.bas"] {
            assert_eq!(path_of(uri), Some(PathBuf::from(r"C:\my games\a#1.bas")));
        }
        // A network share, as the server writes it and as this client does.
        #[cfg(windows)]
        {
            let share = Path::new(r"\\server\my share\a.bas");
            for uri in ["file://server/my%20share/a.bas", &file_uri(share)] {
                let path = path_of(uri).unwrap();
                assert!(crate::files::same_path(&path, share), "{uri} is {path:?}");
            }
        }
        assert_eq!(
            path_of("file:///home/me/%C3%A9.bas"),
            Some(PathBuf::from("/home/me/é.bas"))
        );
        assert_eq!(path_of("https://example.org/"), None);
        assert_eq!(path_of("file:///a%2"), None);
    }

    #[test]
    fn an_answer_reaches_its_request_and_a_notification_its_channel() {
        let mut from_server = Vec::new();
        write_message(
            &mut from_server,
            &json!({ "jsonrpc": "2.0", "method": "note", "params": [1] }),
        )
        .unwrap();
        write_message(
            &mut from_server,
            &json!({ "jsonrpc": "2.0", "id": 7, "result": "seven" }),
        )
        .unwrap();
        write_message(
            &mut from_server,
            &json!({ "jsonrpc": "2.0", "id": 8, "error": { "message": "no" } }),
        )
        .unwrap();
        // A child whose input pipe stands in for the server's: nothing is written to it in this test.
        let mut child = Command::new(std::env::current_exe().unwrap())
            .arg("--list")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let shared = Shared {
            stdin: Mutex::new(Box::new(child.stdin.take().unwrap())),
            waiting: Mutex::new(HashMap::new()),
        };
        let (seven, got_seven) = smol::channel::bounded(1);
        let (eight, got_eight) = smol::channel::bounded(1);
        shared.waiting.lock().unwrap().extend([(7, seven), (8, eight)]);
        let (notify, notifications) = smol::channel::unbounded();
        read_loop(BufReader::new(from_server.as_slice()), &shared, &notify);
        let _ = child.wait();
        assert_eq!(got_seven.try_recv().unwrap(), Ok(json!("seven")));
        assert_eq!(got_eight.try_recv().unwrap(), Err("no".to_string()));
        assert_eq!(notifications.try_recv().unwrap(), ("note".to_string(), json!([1])));
    }
}
