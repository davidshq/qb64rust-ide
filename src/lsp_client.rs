//! A small language server client: it starts `qb64rust lsp` and speaks JSON-RPC with it over its pipes.
//!
//! Nothing here knows about the window. A request gives a channel that the answer arrives on, and what the server
//! sends unasked (its diagnostics) arrives on `notifications`.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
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

/// What the reader thread and the callers share.
struct Shared {
    stdin: Mutex<ChildStdin>,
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
    child: Mutex<Child>,
    /// What the server sends unasked.
    pub notifications: Receiver<Notification>,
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
            stdin: Mutex::new(stdin),
            waiting: Mutex::new(HashMap::new()),
        });
        let (notify, notifications) = smol::channel::unbounded();
        let reader = shared.clone();
        std::thread::spawn(move || read_loop(BufReader::new(stdout), &reader, &notify));
        let client = Arc::new(Self {
            shared,
            next_id: AtomicI64::new(1),
            child: Mutex::new(child),
            notifications,
        });
        let answer = client.request(
            "initialize",
            json!({
                "processId": std::process::id(),
                "rootUri": file_uri(folder),
                "capabilities": {},
            }),
        );
        smol::block_on(answer.recv())?.map_err(|e| anyhow::anyhow!("initialize failed: {e}"))?;
        client.notify("initialized", json!({}));
        Ok(client)
    }

    /// Sends a request; its answer arrives on the channel given back. The channel closes if the server ends first.
    pub fn request(&self, method: &str, params: Value) -> Receiver<Answer> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (answer, receiver) = smol::channel::bounded(1);
        if let Ok(mut waiting) = self.shared.waiting.lock() {
            waiting.insert(id, answer);
        }
        self.shared
            .send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        receiver
    }

    /// Sends a notification, which has no answer.
    pub fn notify(&self, method: &str, params: Value) {
        self.shared
            .send(&json!({ "jsonrpc": "2.0", "method": method, "params": params }));
    }
}

impl Drop for LspClient {
    fn drop(&mut self) {
        self.notify("exit", Value::Null);
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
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
            stdin: Mutex::new(child.stdin.take().unwrap()),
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
