//! Minimal persistent LSP client for a trusted local Rust workspace.
use crate::rust_queries::{self, Kind, Query};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const MAX_MESSAGE: usize = 8 * 1024 * 1024;
type Result<T> = std::result::Result<T, String>;

fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn send(w: &mut impl Write, value: &Value) -> Result<()> {
    let bytes = serde_json::to_vec(value).map_err(error)?;
    if bytes.len() > MAX_MESSAGE {
        return Err("LSP message exceeds limit".into());
    }
    write!(w, "Content-Length: {}\r\n\r\n", bytes.len()).map_err(error)?;
    w.write_all(&bytes).map_err(error)?;
    w.flush().map_err(error)
}

fn receive(r: &mut impl BufRead) -> Result<Value> {
    let mut length = None;
    for _ in 0..16 {
        let mut line = Vec::new();
        let n = (&mut *r)
            .take(8193)
            .read_until(b'\n', &mut line)
            .map_err(error)?;
        if n == 0 || n > 8192 || !line.ends_with(b"\r\n") {
            return Err("Invalid or closed LSP header".into());
        }
        if line == b"\r\n" {
            let n = length.ok_or("Missing Content-Length")?;
            let mut body = vec![0; n];
            r.read_exact(&mut body).map_err(error)?;
            return serde_json::from_slice(&body).map_err(error);
        }
        let line = std::str::from_utf8(&line[..line.len() - 2]).map_err(error)?;
        let (key, value) = line.split_once(':').ok_or("Malformed LSP header")?;
        if key.eq_ignore_ascii_case("Content-Length") {
            let n = value.trim().parse::<usize>().map_err(error)?;
            if n == 0 || n > MAX_MESSAGE || length.replace(n).is_some() {
                return Err("Invalid LSP Content-Length".into());
            }
        }
    }
    Err("Too many LSP headers".into())
}

fn file_uri(path: &Path) -> Result<String> {
    let raw = path.to_str().ok_or("Non-UTF-8 paths are not supported")?;
    let normalized = if cfg!(windows) {
        let p = raw.strip_prefix(r"\\?\").unwrap_or(raw);
        if p.starts_with(r"\\") || p.starts_with("UNC\\") {
            return Err("Network workspace paths are not supported yet".into());
        }
        p.replace('\\', "/")
    } else {
        raw.to_owned()
    };
    let mut uri = String::from("file://");
    if !normalized.starts_with('/') {
        uri.push('/');
    }
    for b in normalized.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/:".contains(&b) {
            uri.push(char::from(b));
        } else {
            uri.push_str(&format!("%{b:02X}"));
        }
    }
    Ok(uri)
}

#[derive(Default)]
pub struct Status {
    pub state: String,
    pub diagnostics: String,
    pub ready: bool,
    pub pending: bool,
    pub answer: String,
}

pub struct Session {
    stop: Arc<AtomicBool>,
    status: Arc<Mutex<Status>>,
    worker: JoinHandle<()>,
    queries: mpsc::SyncSender<Query>,
}

impl Session {
    pub fn start(root: std::path::PathBuf, relative: String) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let status = Arc::new(Mutex::new(Status {
            state: "Starting rust-analyzer…".into(),
            ..Status::default()
        }));
        let cancel = Arc::clone(&stop);
        let shared = Arc::clone(&status);
        let (queries, requests) = mpsc::sync_channel(1);
        let worker = thread::spawn(move || {
            let result = run(&root, &relative, &cancel, &shared, requests);
            let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
            s.state = result.err().unwrap_or_else(|| "Stopped".into());
            s.ready = false;
            s.pending = false;
        });
        Self {
            stop,
            status,
            worker,
            queries,
        }
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn finished(&self) -> bool {
        self.worker.is_finished()
    }

    pub fn request(&self, query: Query) -> Result<()> {
        let mut s = self.status.lock().unwrap_or_else(|e| e.into_inner());
        if !s.ready || s.pending || self.stop.load(Ordering::Relaxed) {
            return Err("Language server is not ready or a query is pending".into());
        }
        self.queries.try_send(query).map_err(error)?;
        s.pending = true;
        s.answer = "Waiting for language server…".into();
        Ok(())
    }

    pub fn query_status(&self) -> (bool, bool, String) {
        let s = self.status.lock().unwrap_or_else(|e| e.into_inner());
        (s.ready, s.pending, s.answer.clone())
    }

    pub fn snapshot(&self) -> (String, String) {
        let s = self.status.lock().unwrap_or_else(|e| e.into_inner());
        (s.state.clone(), s.diagnostics.clone())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop();
    }
}

fn set_state(status: &Mutex<Status>, state: &str) {
    status.lock().unwrap_or_else(|e| e.into_inner()).state = state.into();
}

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn run(
    root: &Path,
    relative: &str,
    stop: &AtomicBool,
    status: &Mutex<Status>,
    requests: mpsc::Receiver<Query>,
) -> Result<()> {
    let root_uri = file_uri(root)?;
    let document = if relative.trim().is_empty() {
        None
    } else {
        let path = root.join(relative).canonicalize().map_err(error)?;
        if !path.starts_with(root) || path.extension().and_then(|s| s.to_str()) != Some("rs") {
            return Err("Choose a Rust file inside the workspace".into());
        }
        let file = std::fs::File::open(&path).map_err(error)?;
        let mut text = String::new();
        file.take(262145).read_to_string(&mut text).map_err(error)?;
        if text.len() > 262144 {
            return Err("Rust file exceeds 256 KiB".into());
        }
        Some((file_uri(&path)?, text))
    };
    if stop.load(Ordering::Relaxed) {
        return Ok(());
    }
    let mut child = Process(
        Command::new("rust-analyzer")
            .current_dir(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(error)?,
    );
    let mut input = child.0.stdin.take().ok_or("Missing LSP stdin")?;
    let output = child.0.stdout.take().ok_or("Missing LSP stdout")?;
    let (tx, rx) = mpsc::sync_channel(8);
    thread::spawn(move || {
        let mut reader = BufReader::new(output);
        loop {
            let result = receive(&mut reader);
            let end = result.is_err();
            if tx.send(result).is_err() || end {
                break;
            }
        }
    });
    let folders = json!([{"uri": root_uri, "name": "Rust workspace"}]);
    send(
        &mut input,
        &json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {"processId": std::process::id(), "rootUri": root_uri,
                "workspaceFolders": folders,
                "capabilities": {"general":{"positionEncodings":["utf-16"]},
                    "workspace": {"workspaceFolders": true},
                    "textDocument": {"publishDiagnostics": {}, "completion": {"completionItem":{"snippetSupport":false}},
                        "hover":{"contentFormat":["plaintext","markdown"]}, "definition":{"linkSupport":true}}}}
        }),
    )?;
    let mut initialized = false;
    let start = Instant::now();
    let mut closing = None;
    let mut pending: Option<(u64, Kind, Instant)> = None;
    let mut next_id = 3u64;
    loop {
        if initialized && closing.is_none() && !stop.load(Ordering::Relaxed) {
            if let Some((id, _, time)) = pending {
                if time.elapsed() > Duration::from_secs(15) {
                    send(
                        &mut input,
                        &json!({"jsonrpc":"2.0","method":"$/cancelRequest","params":{"id":id}}),
                    )?;
                    pending = None;
                    finish_query(status, "Query timed out; cancellation requested".into());
                }
            }
            if pending.is_none() {
                if let Ok(query) = requests.try_recv() {
                    match query.params(document.as_ref()) {
                        Ok(params) => {
                            let id = next_id;
                            next_id = next_id.checked_add(1).ok_or("LSP request ID exhausted")?;
                            send(
                                &mut input,
                                &json!({"jsonrpc":"2.0","id":id,"method":query.kind.method(),"params":params}),
                            )?;
                            pending = Some((id, query.kind, Instant::now()));
                        }
                        Err(e) => finish_query(status, e),
                    }
                }
            }
        }
        if stop.load(Ordering::Relaxed) && closing.is_none() {
            if !initialized {
                return Ok(());
            }
            set_state(status, "Stopping rust-analyzer…");
            {
                let mut s = status.lock().unwrap_or_else(|e| e.into_inner());
                s.ready = false;
                s.pending = false;
            }
            if let Some((id, _, _)) = pending.take() {
                send(
                    &mut input,
                    &json!({"jsonrpc":"2.0","method":"$/cancelRequest","params":{"id":id}}),
                )?;
            }
            if let Some((uri, _)) = &document {
                send(
                    &mut input,
                    &json!({"jsonrpc":"2.0","method":"textDocument/didClose",
                    "params":{"textDocument":{"uri":uri}}}),
                )?;
            }
            send(
                &mut input,
                &json!({"jsonrpc":"2.0","id":2,"method":"shutdown","params":null}),
            )?;
            closing = Some(Instant::now());
        }
        if !initialized && start.elapsed() > Duration::from_secs(30) {
            return Err("rust-analyzer initialization timed out".into());
        }
        if closing.is_some_and(|t| t.elapsed() > Duration::from_secs(3)) {
            return Err("Shutdown timed out; server terminated".into());
        }
        let msg = match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(msg) => msg?,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err("LSP connection closed".into()),
        };
        if let Some(method) = msg["method"].as_str() {
            if let Some(id) = msg.get("id") {
                let response = match method {
                    "workspace/workspaceFolders" => json!({"result": folders}),
                    "workspace/configuration" => {
                        let n = msg["params"]["items"].as_array().map_or(0, |a| a.len());
                        json!({"result": vec![Value::Null; n.min(1024)]})
                    }
                    "window/workDoneProgress/create"
                    | "client/registerCapability"
                    | "client/unregisterCapability" => json!({"result":null}),
                    _ => json!({"error":{"code":-32601,"message":"Unsupported client method"}}),
                };
                let mut response = response;
                response["jsonrpc"] = json!("2.0");
                response["id"] = id.clone();
                send(&mut input, &response)?;
            } else if method == "textDocument/publishDiagnostics" && initialized {
                let params = &msg["params"];
                if document
                    .as_ref()
                    .is_some_and(|(uri, _)| params["uri"].as_str() == Some(uri.as_str()))
                {
                    let mut lines = Vec::new();
                    if let Some(items) = params["diagnostics"].as_array() {
                        lines.push(format!("{} diagnostics", items.len()));
                        for item in items.iter().take(100) {
                            let line = item["range"]["start"]["line"].as_u64().unwrap_or(0);
                            let col = item["range"]["start"]["character"].as_u64().unwrap_or(0);
                            let message: String = item["message"]
                                .as_str()
                                .unwrap_or("")
                                .chars()
                                .take(512)
                                .collect();
                            lines.push(format!(
                                "{}:{}  {}",
                                line.saturating_add(1),
                                col.saturating_add(1),
                                message
                            ));
                        }
                    }
                    status.lock().unwrap_or_else(|e| e.into_inner()).diagnostics = lines.join("\n");
                }
            }
        } else if msg["id"] == json!(1) && !initialized {
            if msg.get("error").is_some() || msg.get("result").is_none() {
                return Err("rust-analyzer rejected initialization".into());
            }
            if msg["result"]["capabilities"]["positionEncoding"]
                .as_str()
                .is_some_and(|s| s != "utf-16")
            {
                return Err("Server selected an unsupported position encoding".into());
            }
            send(
                &mut input,
                &json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
            )?;
            if let Some((uri, text)) = &document {
                send(
                    &mut input,
                    &json!({"jsonrpc":"2.0","method":"textDocument/didOpen",
                    "params":{"textDocument":{"uri":uri,"languageId":"rust","version":1,"text":text}}}),
                )?;
            }
            initialized = true;
            set_state(status, "Connected — waiting for diagnostics");
            status.lock().unwrap_or_else(|e| e.into_inner()).ready = true;
        } else if msg["id"] == json!(2) && closing.is_some() {
            send(&mut input, &json!({"jsonrpc":"2.0","method":"exit"}))?;
            drop(input);
            let deadline = Instant::now() + Duration::from_secs(2);
            while Instant::now() < deadline {
                if child.0.try_wait().map_err(error)?.is_some() {
                    return Ok(());
                }
                thread::sleep(Duration::from_millis(25));
            }
            return Ok(());
        } else if let Some((id, kind, _)) = pending {
            if msg["id"].as_u64() == Some(id) {
                pending = None;
                let answer = if let Some(e) = msg.get("error") {
                    let message: String = e["message"]
                        .as_str()
                        .unwrap_or("Unknown error")
                        .chars()
                        .take(1024)
                        .collect();
                    format!("{}: {message}", kind.label())
                } else {
                    rust_queries::display(kind, &msg["result"])
                };
                finish_query(status, answer);
            }
        }
    }
}

fn finish_query(status: &Mutex<Status>, answer: String) {
    let mut s = status.lock().unwrap_or_else(|e| e.into_inner());
    s.pending = false;
    s.answer = answer;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn framing_round_trip_and_bounds() {
        let msg = json!({"jsonrpc":"2.0","id":1,"result":"Привет"});
        let mut bytes = Vec::new();
        send(&mut bytes, &msg).unwrap();
        assert_eq!(receive(&mut Cursor::new(bytes)).unwrap(), msg);
        assert!(receive(&mut Cursor::new(b"Content-Length: 999999999\r\n\r\n")).is_err());
        assert!(
            receive(&mut Cursor::new(
                b"Content-Length: 2\r\nContent-Length: 2\r\n\r\n{}"
            ))
            .is_err()
        );
        assert!(receive(&mut Cursor::new(b"Content-Length: 4\r\n\r\n{}")).is_err());
    }

    #[test]
    fn local_uri_escapes_special_characters() {
        let p = if cfg!(windows) {
            Path::new(r"C:\a b\x#é.rs")
        } else {
            Path::new("/a b/x#é.rs")
        };
        let uri = file_uri(p).unwrap();
        assert!(uri.starts_with("file:///"));
        assert!(uri.ends_with("a%20b/x%23%C3%A9.rs"));
    }
}
