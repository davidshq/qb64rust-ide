//! A small debug adapter client: it starts `qb64rust dap` and speaks the Debug Adapter Protocol with it over its pipes
//! (design D3 to D5 of the OpenSpec change `debugger`). Its messages are framed as the language server's are.
//!
//! Nothing here knows about the window. A request gives a channel that the answer arrives on, and what the adapter
//! sends unasked arrives on `incoming`.

use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use smol::channel::{Receiver, Sender};

use crate::lsp_client::{Answer, read_message, write_message};

/// How long the adapter may take to end the program before both are ended for it.
const PATIENCE: Duration = Duration::from_secs(2);

/// The command that the adapter wants run, and that becomes the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunCommand {
    /// The number of the request, for the answer.
    seq: i64,
    /// The executable and its arguments.
    pub args: Vec<String>,
    /// The folder to run it in.
    pub folder: Option<PathBuf>,
    /// The variables to set, or to remove where there is no value.
    pub variables: BTreeMap<String, Option<String>>,
}

/// What the adapter sends unasked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Incoming {
    /// An event: its name and its body.
    Event(String, Value),
    /// The adapter wants a command run.
    Run(RunCommand),
    /// The adapter has ended.
    Gone,
}

/// What the reader thread and the callers share.
struct Shared {
    stdin: Mutex<Box<dyn Write + Send>>,
    /// Who waits for the answer to each request; `None` when the adapter has ended, so that nobody waits any more.
    waiting: Mutex<Option<HashMap<i64, Sender<Answer>>>>,
    /// The number of the last message sent.
    sent: Mutex<i64>,
}

impl Shared {
    /// What a client starts with, writing to `stdin`.
    fn new(stdin: impl Write + Send + 'static) -> Arc<Self> {
        Arc::new(Self {
            stdin: Mutex::new(Box::new(stdin)),
            waiting: Mutex::new(Some(HashMap::new())),
            sent: Mutex::new(0),
        })
    }

    /// Sends a message under the next number. `answer` is where its answer goes. The numbers go out in their order.
    fn send(&self, mut message: Value, answer: Option<Sender<Answer>>) {
        let Ok(mut sent) = self.sent.lock() else { return };
        *sent += 1;
        message["seq"] = json!(*sent);
        if let Some(answer) = answer {
            match self.waiting.lock().as_deref_mut() {
                Ok(Some(waiting)) => waiting.insert(*sent, answer),
                // The channel closes, which is the answer of an adapter that has ended.
                _ => return,
            };
        }
        if let Ok(mut stdin) = self.stdin.lock() {
            // A failure means that the adapter is gone, which the reader sees.
            let _ = write_message(&mut *stdin, &message);
        }
    }
}

/// A running `qb64rust dap`.
pub struct DapClient {
    shared: Arc<Shared>,
    /// The adapter's process; `None` for a test's stand-in.
    child: Mutex<Option<Child>>,
    /// What the adapter sends unasked, in order.
    pub incoming: Receiver<Incoming>,
    /// What answers in place of an adapter in a window's test.
    #[cfg(test)]
    stand_in: Option<Arc<StandIn>>,
}

impl DapClient {
    /// Starts the adapter `compiler dap`, given `toolchain` as a build is.
    pub fn start(compiler: &Path, toolchain: Option<&Path>) -> std::io::Result<Arc<Self>> {
        let mut command = Command::new(compiler);
        command
            .arg("dap")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(toolchain) = toolchain {
            command.env(crate::compiler::TOOLCHAIN_VARIABLE, toolchain);
        }
        crate::compiler::no_console_window(&mut command);
        let mut child = command.spawn()?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(std::io::Error::other("the debugger has no pipes"));
        };
        let shared = Shared::new(stdin);
        let (tell, incoming) = smol::channel::unbounded();
        let reader = shared.clone();
        std::thread::spawn(move || read_loop(BufReader::new(stdout), &reader, &tell));
        Ok(Arc::new(Self {
            shared,
            child: Mutex::new(Some(child)),
            incoming,
            #[cfg(test)]
            stand_in: None,
        }))
    }

    /// Does the opening handshake. The error is why the adapter cannot debug, such as a toolchain with no debugger.
    pub async fn initialize(&self) -> Result<(), String> {
        let asked = self.request(
            "initialize",
            json!({
                "clientID": "qb64rust-ide",
                "adapterID": "qb64rust",
                "pathFormat": "path",
                "linesStartAt1": true,
                "columnsStartAt1": true,
                "supportsRunInTerminalRequest": true,
            }),
        );
        answer(asked).await.map(|_| ())
    }

    /// Sends a request; its answer arrives on the channel given back. The channel closes if the adapter ends first.
    pub fn request(&self, command: &str, arguments: Value) -> Receiver<Answer> {
        let (answer, receiver) = smol::channel::bounded(1);
        #[cfg(test)]
        if let Some(stand_in) = &self.stand_in {
            stand_in.asked(command, arguments, answer);
            return receiver;
        }
        let message = json!({ "type": "request", "command": command, "arguments": arguments });
        self.shared.send(message, Some(answer));
        receiver
    }

    /// Answers the adapter's request to run a command: with the process that was started, or with why it was not.
    pub fn answer_run(&self, run: &RunCommand, started: Result<u32, String>) {
        #[cfg(test)]
        if let Some(stand_in) = &self.stand_in {
            stand_in.ran.lock().unwrap().push(started);
            return;
        }
        let mut message = json!({ "type": "response", "request_seq": run.seq, "command": "runInTerminal" });
        match started {
            Ok(process) => {
                message["success"] = json!(true);
                message["body"] = json!({ "processId": process });
            }
            Err(why) => {
                message["success"] = json!(false);
                message["message"] = json!(why);
            }
        }
        self.shared.send(message, None);
    }

    /// Ends the program that is debugged, `process` when it is known, and then the adapter. It waits until both are
    /// gone, so that the executable can be written again. The program is not the process that the client started, so it
    /// is the adapter that ends it; when that does not answer, it is ended by its number.
    pub fn end(&self, process: Option<u32>) {
        let asked = self.request("disconnect", json!({ "terminateDebuggee": true }));
        let answered = smol::block_on(smol::future::or(
            async { matches!(asked.recv().await, Ok(Ok(_))) },
            async {
                smol::Timer::after(PATIENCE).await;
                false
            },
        ));
        self.kill();
        if let Some(process) = process.filter(|_| !answered) {
            end_process(process);
        }
    }

    /// Ends the adapter's process.
    fn kill(&self) {
        if let Ok(mut child) = self.child.lock()
            && let Some(mut child) = child.take()
        {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for DapClient {
    /// The adapter ends with its client, and `lldb-dap` and the program with the adapter (measured, task 1.4).
    fn drop(&mut self) {
        self.kill();
    }
}

/// Waits for an answer. An adapter that ended meanwhile gives an error.
pub async fn answer(asked: Receiver<Answer>) -> Answer {
    asked
        .recv()
        .await
        .unwrap_or_else(|_| Err("the debugger has ended".into()))
}

/// Ends a process by its number.
fn end_process(process: u32) {
    #[cfg(windows)]
    let mut command = {
        let mut command = Command::new(crate::health::system_program("taskkill.exe"));
        command.args(["/F", "/PID", &process.to_string()]);
        command
    };
    #[cfg(not(windows))]
    let mut command = {
        let mut command = Command::new("kill");
        command.args(["-9", &process.to_string()]);
        command
    };
    command.stdout(Stdio::null()).stderr(Stdio::null());
    crate::compiler::no_console_window(&mut command);
    // It fails when the program is gone already, which is what is wanted.
    let _ = command.status();
}

/// The text of a refusal: the one meant for the user, else the short one.
fn refusal(message: &Value) -> String {
    let long = message["body"]["error"]["format"].as_str();
    let text = long.or_else(|| message["message"].as_str());
    text.unwrap_or("the debugger refused it").to_string()
}

/// Reads the adapter's messages until its output ends, and hands each to whoever waits for it.
fn read_loop(mut input: impl BufRead, shared: &Shared, tell: &Sender<Incoming>) {
    while let Some(message) = read_message(&mut input) {
        match message["type"].as_str() {
            Some("event") => {
                let name = message["event"].as_str().unwrap_or_default().to_string();
                let _ = tell.try_send(Incoming::Event(name, message["body"].clone()));
            }
            Some("response") => {
                let number = message["request_seq"].as_i64().unwrap_or_default();
                let mut waiting = shared.waiting.lock();
                let waits = waiting.as_deref_mut().ok().and_then(Option::as_mut);
                if let Some(answer) = waits.and_then(|waiting| waiting.remove(&number)) {
                    let _ = answer.try_send(if message["success"] == true {
                        Ok(message["body"].clone())
                    } else {
                        Err(refusal(&message))
                    });
                }
            }
            Some("request") if message["command"] == "runInTerminal" => {
                let _ = tell.try_send(Incoming::Run(run_command(&message)));
            }
            Some("request") => shared.send(
                json!({
                    "type": "response",
                    "request_seq": message["seq"],
                    "command": message["command"],
                    "success": false,
                    "message": "not supported",
                }),
                None,
            ),
            _ => {}
        }
    }
    // The adapter is gone: close every waiting channel, so that no caller waits for ever.
    if let Ok(mut waiting) = shared.waiting.lock() {
        *waiting = None;
    }
    let _ = tell.try_send(Incoming::Gone);
}

/// What a `runInTerminal` request asks for.
fn run_command(message: &Value) -> RunCommand {
    let arguments = &message["arguments"];
    let folder = arguments["cwd"].as_str().filter(|folder| !folder.is_empty());
    let variables = arguments["env"].as_object().into_iter().flatten();
    RunCommand {
        seq: message["seq"].as_i64().unwrap_or_default(),
        args: serde_json::from_value(arguments["args"].clone()).unwrap_or_default(),
        folder: folder.map(PathBuf::from),
        variables: variables
            .map(|(name, value)| (name.clone(), value.as_str().map(str::to_string)))
            .collect(),
    }
}

/// How a stand-in answers a request: from its arguments.
#[cfg(test)]
type Answerer = Box<dyn Fn(&Value) -> Answer + Send>;

/// A stand-in for the adapter, for the window's tests: it keeps every request and answers it at once as the test said for
/// its command, else with nothing.
#[cfg(test)]
pub struct StandIn {
    answers: Mutex<HashMap<String, Answerer>>,
    sent: Mutex<Vec<(String, Value)>>,
    /// What the window answered to the requests to run a command.
    pub ran: Mutex<Vec<Result<u32, String>>>,
    /// The commands that are not answered.
    silent: Mutex<Vec<String>>,
    waiting: Mutex<Vec<Sender<Answer>>>,
    tell: Sender<Incoming>,
}

#[cfg(test)]
impl StandIn {
    /// A client whose adapter is the stand-in, and the stand-in.
    pub fn client() -> (Arc<DapClient>, Arc<Self>) {
        let (tell, incoming) = smol::channel::unbounded();
        let stand_in = Arc::new(Self {
            answers: Mutex::default(),
            sent: Mutex::default(),
            ran: Mutex::default(),
            silent: Mutex::default(),
            waiting: Mutex::default(),
            tell,
        });
        let client = DapClient {
            shared: Shared::new(std::io::sink()),
            child: Mutex::new(None),
            incoming,
            stand_in: Some(stand_in.clone()),
        };
        (Arc::new(client), stand_in)
    }

    /// Takes a request.
    fn asked(&self, command: &str, arguments: Value, to: Sender<Answer>) {
        let answer = self.answers.lock().unwrap().get(command).map(|give| give(&arguments));
        self.sent.lock().unwrap().push((command.into(), arguments));
        if self.silent.lock().unwrap().iter().any(|silent| silent == command) {
            self.waiting.lock().unwrap().push(to);
        } else {
            let _ = to.try_send(answer.unwrap_or(Ok(Value::Null)));
        }
    }

    /// Sets how a command is answered.
    pub fn answer(&self, command: &str, give: impl Fn(&Value) -> Answer + Send + 'static) {
        self.answers.lock().unwrap().insert(command.into(), Box::new(give));
    }

    /// Leaves a command without an answer.
    pub fn silence(&self, command: &str) {
        self.silent.lock().unwrap().push(command.into());
    }

    /// Sends the window an event.
    pub fn event(&self, name: &str, body: Value) {
        self.tell.try_send(Incoming::Event(name.into(), body)).unwrap();
    }

    /// Asks the window to run a command.
    pub fn run(&self, args: &[&str]) {
        let run = RunCommand {
            seq: 1,
            args: args.iter().map(ToString::to_string).collect(),
            folder: None,
            variables: BTreeMap::new(),
        };
        self.tell.try_send(Incoming::Run(run)).unwrap();
    }

    /// Ends, as an adapter that crashed.
    pub fn end(&self) {
        self.waiting.lock().unwrap().clear();
        self.tell.try_send(Incoming::Gone).unwrap();
    }

    /// The arguments of the requests of a command, in order.
    pub fn sent(&self, command: &str) -> Vec<Value> {
        let sent = self.sent.lock().unwrap();
        let of_command = sent.iter().filter(|(of, _)| of == command);
        of_command.map(|(_, arguments)| arguments.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pipe's end that keeps what is written to it.
    #[derive(Clone, Default)]
    struct Kept(Arc<Mutex<Vec<u8>>>);

    impl Write for Kept {
        /// Keeps the bytes.
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend(bytes);
            Ok(bytes.len())
        }

        /// Has nothing to do.
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// The bytes of these messages.
    fn bytes(messages: &[Value]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for message in messages {
            write_message(&mut bytes, message).unwrap();
        }
        bytes
    }

    /// A client whose adapter's input is kept.
    fn client() -> (DapClient, Kept) {
        let kept = Kept::default();
        let client = DapClient {
            shared: Shared::new(kept.clone()),
            child: Mutex::new(None),
            incoming: smol::channel::unbounded().1,
            stand_in: None,
        };
        (client, kept)
    }

    /// Reads these messages as the adapter's; gives what came unasked.
    fn read(client: &DapClient, messages: &[Value]) -> Vec<Incoming> {
        let (tell, incoming) = smol::channel::unbounded();
        read_loop(bytes(messages).as_slice(), &client.shared, &tell);
        std::iter::from_fn(|| incoming.try_recv().ok()).collect()
    }

    /// The messages the client wrote.
    fn written(kept: &Kept) -> Vec<Value> {
        let bytes = kept.0.lock().unwrap().clone();
        let mut input = bytes.as_slice();
        std::iter::from_fn(|| read_message(&mut input)).collect()
    }

    #[test]
    fn answers_reach_their_requests() {
        let (client, kept) = client();
        let next = client.request("next", json!({ "threadId": 4 }));
        let set = client.request("setVariable", json!({}));
        let lost = client.request("threads", json!({}));
        let long = json!({ "error": { "format": "40000 is out of range" } });
        read(
            &client,
            &[
                json!({ "seq": 1, "type": "response", "request_seq": 2, "success": false, "message": "no", "body": long }),
                json!({ "seq": 2, "type": "response", "request_seq": 1, "success": true, "body": { "a": 1 } }),
            ],
        );
        assert_eq!(next.try_recv().unwrap(), Ok(json!({ "a": 1 })));
        assert_eq!(set.try_recv().unwrap(), Err("40000 is out of range".into()));
        assert!(lost.is_closed(), "the adapter ended before it answered");
        let written = written(&kept);
        assert_eq!(written[0]["arguments"], json!({ "threadId": 4 }));
        assert_eq!([&written[0]["seq"], &written[2]["seq"]], [1, 3]);
    }

    #[test]
    fn a_request_after_the_end_does_not_wait() {
        let (client, _) = client();
        read(&client, &[]);
        let asked = client.request("next", json!({}));
        assert_eq!(smol::block_on(answer(asked)), Err("the debugger has ended".to_string()));
        client.end(None);
    }

    #[test]
    fn events_and_the_end_come_in_order() {
        let (client, _) = client();
        let stopped = json!({ "reason": "breakpoint" });
        let came = read(
            &client,
            &[
                json!({ "seq": 1, "type": "event", "event": "initialized" }),
                json!({ "seq": 2, "type": "event", "event": "stopped", "body": stopped }),
            ],
        );
        assert_eq!(
            came,
            [
                Incoming::Event("initialized".into(), Value::Null),
                Incoming::Event("stopped".into(), stopped),
                Incoming::Gone,
            ]
        );
    }

    #[test]
    fn the_adapter_asks_to_run_a_command() {
        let (client, kept) = client();
        let arguments = json!({
            "kind": "integrated",
            "args": ["lldb-dap.exe", "--launch-target", "a.exe"],
            "cwd": "C:/games",
            "env": { "A": "1", "B": null },
        });
        let came = read(
            &client,
            &[
                json!({ "seq": 7, "type": "request", "command": "runInTerminal", "arguments": arguments }),
                json!({ "seq": 8, "type": "request", "command": "startDebugging" }),
            ],
        );
        let Incoming::Run(run) = &came[0] else {
            panic!("{came:?}")
        };
        assert_eq!(run.args, ["lldb-dap.exe", "--launch-target", "a.exe"]);
        assert_eq!(run.folder.as_deref(), Some(Path::new("C:/games")));
        assert_eq!(run.variables["A"].as_deref(), Some("1"));
        assert_eq!(run.variables["B"], None);
        client.answer_run(run, Ok(12));
        client.answer_run(run, Err("not found".into()));
        let written = written(&kept);
        assert_eq!(written[0]["success"], false, "a request that is not known is refused");
        assert_eq!(
            (&written[1]["request_seq"], &written[1]["body"]["processId"]),
            (&json!(7), &json!(12))
        );
        assert_eq!(written[2]["message"], "not found");
    }

    #[test]
    fn a_refused_initialize_gives_its_reason() {
        let (client, stand_in) = StandIn::client();
        stand_in.answer("initialize", |_| Err("no lldb-dap at C:/x".into()));
        assert_eq!(
            smol::block_on(client.initialize()),
            Err("no lldb-dap at C:/x".to_string())
        );
        assert_eq!(stand_in.sent("initialize")[0]["supportsRunInTerminalRequest"], true);
    }

    #[test]
    fn an_adapter_that_does_not_answer_is_not_waited_for_long() {
        let (client, stand_in) = StandIn::client();
        stand_in.silence("disconnect");
        let started = std::time::Instant::now();
        client.end(None);
        assert!(started.elapsed() >= PATIENCE);
        assert!(started.elapsed() < PATIENCE * 4);
        assert_eq!(stand_in.sent("disconnect")[0]["terminateDebuggee"], true);
    }

    #[test]
    fn a_compiler_that_is_not_there_does_not_start() {
        assert!(DapClient::start(Path::new("no-such-qb64rust-here"), None).is_err());
    }
}
