// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A server of the Model Context Protocol (<https://modelcontextprotocol.io>) over standard input
//! and output, with tools and nothing else.
//!
//! It speaks the revision 2026-07-28, where every message says its version itself, and the ones
//! before it that begin with a handshake ([`OLDER`]), because clients of both are in use.

pub use stationowl_core::json::Json;

use std::collections::HashSet;
use std::io::{self, BufRead, Write};
use std::sync::{Mutex, PoisonError, mpsc};
use std::thread;

/// Every message carries this one.
pub const VERSION: &str = "2026-07-28";
/// With `initialize`, the newest first.
pub const OLDER: [&str; 2] = ["2025-11-25", "2025-06-18"];
/// Tools at work at the same time; more of them wait.
const WORKERS: usize = 4;
/// The tools stay the same as long as the server runs.
const FRESH_MS: &str = "3600000";

const PARSE: i32 = -32700;
const INVALID: i32 = -32600;
const NO_METHOD: i32 = -32601;
const PARAMS: i32 = -32602;
const NO_VERSION: i32 = -32022;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Number,
    Flag,
}

/// Something a tool can be told.
#[derive(Clone, Copy, Debug)]
pub struct Argument {
    pub name: &'static str,
    pub kind: Kind,
    pub needed: bool,
    pub about: &'static str,
}

/// A tool that only looks.
#[derive(Clone, Copy, Debug)]
pub struct Tool {
    pub name: &'static str,
    pub about: &'static str,
    pub arguments: &'static [Argument],
}

/// What a tool says, and whether it could do its work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub text: String,
    pub failed: bool,
}

/// The arguments of a call. All of them are known to the tool and of the right kind.
#[derive(Debug)]
pub struct Arguments(Json);

impl Arguments {
    /// A text, or a number as it was written.
    pub fn get(&self, name: &str) -> Option<&str> {
        match self.0.get(name)? {
            Json::Text(text) | Json::Number(text) => Some(text),
            _ => None,
        }
    }

    pub fn is(&self, name: &str) -> bool {
        self.0.get(name) == Some(&Json::Bool(true))
    }
}

/// Who answers and with what.
pub struct Server<'a> {
    pub name: &'a str,
    pub version: &'a str,
    /// For the model that uses the tools.
    pub instructions: &'a str,
    pub tools: &'a [Tool],
}

/// A tool to be run.
struct Job {
    id: Json,
    tool: Tool,
    arguments: Arguments,
}

enum Next {
    Nothing,
    Answer(Json),
    Work(Job),
    /// The answer to this one is not wanted any more.
    Drop(Json),
}

impl Server<'_> {
    /// Answers until the input ends and everything that was asked before is answered.
    pub fn serve(
        &self,
        input: impl BufRead,
        output: impl Write + Send,
        call: impl Fn(&Tool, &Arguments) -> Told + Sync,
    ) -> io::Result<()> {
        let output = Mutex::new(output);
        // the ids that wait for an answer
        let open = Mutex::new(HashSet::new());
        let (send, receive) = mpsc::channel::<Job>();
        let receive = Mutex::new(receive);
        let lock = |set: &Mutex<HashSet<String>>, change: &dyn Fn(&mut HashSet<String>) -> bool| {
            change(&mut set.lock().unwrap_or_else(PoisonError::into_inner))
        };
        thread::scope(|scope| {
            for _ in 0..WORKERS {
                scope.spawn(|| {
                    loop {
                        let job = receive
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .recv();
                        let Ok(job) = job else { return };
                        let id = job.id.to_string();
                        if !lock(&open, &|open| open.contains(&id)) {
                            continue;
                        }
                        let told = call(&job.tool, &job.arguments);
                        if lock(&open, &|open| open.remove(&id)) {
                            // nobody reads any more: the input ends as well
                            let _ = write(&output, &answer(job.id, self.told(&told)));
                        }
                    }
                });
            }
            let mut handshake = false;
            let done = input.split(b'\n').try_for_each(|line| {
                let line = line?;
                let line = String::from_utf8_lossy(&line);
                if line.trim().is_empty() {
                    return Ok(());
                }
                match self.next(&line, &mut handshake) {
                    Next::Nothing => Ok(()),
                    Next::Answer(answer) => write(&output, &answer),
                    Next::Drop(id) => {
                        lock(&open, &|open| open.remove(&id.to_string()));
                        Ok(())
                    }
                    Next::Work(job) => {
                        if lock(&open, &|open| open.insert(job.id.to_string())) {
                            let _ = send.send(job);
                            Ok(())
                        } else {
                            write(&output, &refuse(Some(job.id), INVALID, "this id is in use"))
                        }
                    }
                }
            });
            drop(send);
            done
        })
    }

    fn next(&self, line: &str, handshake: &mut bool) -> Next {
        let Some(message) = Json::parse(line) else {
            return Next::Answer(refuse(None, PARSE, "this is not JSON"));
        };
        let id = message.get("id").cloned();
        let id = id.filter(|id| matches!(id, Json::Text(_) | Json::Number(_)));
        let Some(method) = message.get("method").and_then(Json::as_text) else {
            // an answer to something that was never asked
            if message.get("result").is_some() || message.get("error").is_some() {
                return Next::Nothing;
            }
            return Next::Answer(refuse(id, INVALID, "a message has a method"));
        };
        let params = message.get("params");
        let param = |name: &str| params.and_then(|p| p.get(name));
        let Some(id) = id else {
            if message.get("id").is_some() {
                let text = "an id is a text or a number";
                return Next::Answer(refuse(None, INVALID, text));
            }
            return match (method, param("requestId")) {
                ("notifications/cancelled", Some(id)) => Next::Drop(id.clone()),
                _ => Next::Nothing,
            };
        };
        if method == "initialize" {
            *handshake = true;
            let asked = param("protocolVersion").and_then(Json::as_text);
            let version = OLDER.into_iter().find(|v| Some(*v) == asked);
            let result = Json::object([
                ("protocolVersion", Json::text(version.unwrap_or(OLDER[0]))),
                ("capabilities", tools_only()),
                ("serverInfo", self.info()),
                ("instructions", Json::text(self.instructions)),
            ]);
            return Next::Answer(answer(id, result));
        }
        let meta = |name: &str| param("_meta")?.get(&format!("io.modelcontextprotocol/{name}"));
        match meta("protocolVersion").map(Json::as_text) {
            Some(Some(VERSION)) if meta("clientCapabilities").is_none() => {
                let text = "_meta needs io.modelcontextprotocol/clientCapabilities";
                return Next::Answer(refuse(Some(id), PARAMS, text));
            }
            Some(Some(VERSION)) => {}
            Some(asked) => {
                let data = Json::object([
                    ("supported", Json::List(vec![Json::text(VERSION)])),
                    ("requested", Json::text(asked.unwrap_or_default())),
                ]);
                let text = "Unsupported protocol version";
                return Next::Answer(refuse_with(Some(id), NO_VERSION, text, Some(data)));
            }
            None if *handshake => {
                if method == "ping" {
                    return Next::Answer(answer(id, Json::object([])));
                }
            }
            None => {
                let text = format!(
                    "_meta needs io.modelcontextprotocol/protocolVersion ({VERSION}), or begin \
                     with initialize ({})",
                    OLDER.join(", ")
                );
                return Next::Answer(refuse(Some(id), PARAMS, &text));
            }
        }
        match method {
            "server/discover" => {
                let result = self.lasting([
                    ("supportedVersions", Json::List(vec![Json::text(VERSION)])),
                    ("capabilities", tools_only()),
                    ("instructions", Json::text(self.instructions)),
                ]);
                Next::Answer(answer(id, result))
            }
            "tools/list" => {
                let tools = self.tools.iter().map(described).collect();
                let result = self.lasting([("tools", Json::List(tools))]);
                Next::Answer(answer(id, result))
            }
            "tools/call" => {
                let Some(name) = param("name").and_then(Json::as_text) else {
                    return Next::Answer(refuse(Some(id), PARAMS, "which tool?"));
                };
                let Some(tool) = self.tools.iter().find(|t| t.name == name) else {
                    let text = format!("Unknown tool: {name}");
                    return Next::Answer(refuse(Some(id), PARAMS, &text));
                };
                let none = Json::object([]);
                let given = param("arguments").unwrap_or(&none);
                match wrong(tool, given) {
                    // told as the tool would, so that the model can correct itself
                    Some(text) => {
                        let told = Told { text, failed: true };
                        Next::Answer(answer(id, self.told(&told)))
                    }
                    None => Next::Work(Job {
                        id,
                        tool: *tool,
                        arguments: Arguments(given.clone()),
                    }),
                }
            }
            _ => Next::Answer(refuse(
                Some(id),
                NO_METHOD,
                &format!("no method '{method}'"),
            )),
        }
    }

    fn info(&self) -> Json {
        Json::object([
            ("name", Json::text(self.name)),
            ("version", Json::text(self.version)),
        ])
    }

    fn meta(&self) -> Json {
        Json::object([("io.modelcontextprotocol/serverInfo", self.info())])
    }

    /// A result that a client may keep.
    fn lasting<const N: usize>(&self, fields: [(&str, Json); N]) -> Json {
        let mut all = vec![("resultType".to_string(), Json::text("complete"))];
        all.extend(fields.map(|(k, v)| (k.to_string(), v)));
        all.push(("ttlMs".to_string(), Json::Number(FRESH_MS.to_string())));
        all.push(("cacheScope".to_string(), Json::text("private")));
        all.push(("_meta".to_string(), self.meta()));
        Json::Object(all)
    }

    fn told(&self, told: &Told) -> Json {
        let content = Json::object([
            ("type", Json::text("text")),
            ("text", Json::text(&told.text)),
        ]);
        Json::object([
            ("resultType", Json::text("complete")),
            ("content", Json::List(vec![content])),
            ("isError", Json::Bool(told.failed)),
            ("_meta", self.meta()),
        ])
    }
}

fn write(output: &Mutex<impl Write>, message: &Json) -> io::Result<()> {
    let mut output = output.lock().unwrap_or_else(PoisonError::into_inner);
    output.write_all(format!("{message}\n").as_bytes())?;
    output.flush()
}

fn tools_only() -> Json {
    Json::object([("tools", Json::object([]))])
}

fn answer(id: Json, result: Json) -> Json {
    Json::object([
        ("jsonrpc", Json::text("2.0")),
        ("id", id),
        ("result", result),
    ])
}

fn refuse(id: Option<Json>, code: i32, text: &str) -> Json {
    refuse_with(id, code, text, None)
}

fn refuse_with(id: Option<Json>, code: i32, text: &str, data: Option<Json>) -> Json {
    let mut error = vec![
        ("code".to_string(), Json::Number(code.to_string())),
        ("message".to_string(), Json::text(text)),
    ];
    error.extend(data.map(|data| ("data".to_string(), data)));
    let mut out = vec![("jsonrpc".to_string(), Json::text("2.0"))];
    out.extend(id.map(|id| ("id".to_string(), id)));
    out.push(("error".to_string(), Json::Object(error)));
    Json::Object(out)
}

/// A tool as a client is told about it.
fn described(tool: &Tool) -> Json {
    let one = |a: &Argument| {
        let kind = match a.kind {
            Kind::Text => "string",
            Kind::Number => "number",
            Kind::Flag => "boolean",
        };
        let about = Json::object([
            ("type", Json::text(kind)),
            ("description", Json::text(a.about)),
        ]);
        (a.name.to_string(), about)
    };
    let needed = tool.arguments.iter().filter(|a| a.needed);
    Json::object([
        ("name", Json::text(tool.name)),
        ("description", Json::text(tool.about)),
        (
            "inputSchema",
            Json::object([
                ("type", Json::text("object")),
                (
                    "properties",
                    Json::Object(tool.arguments.iter().map(one).collect()),
                ),
                (
                    "required",
                    Json::List(needed.map(|a| Json::text(a.name)).collect()),
                ),
                ("additionalProperties", Json::Bool(false)),
            ]),
        ),
        (
            "annotations",
            Json::object([
                ("readOnlyHint", Json::Bool(true)),
                ("openWorldHint", Json::Bool(false)),
            ]),
        ),
    ])
}

/// Why a tool cannot be called like this.
fn wrong(tool: &Tool, given: &Json) -> Option<String> {
    let known = || {
        let names: Vec<_> = tool.arguments.iter().map(|a| a.name).collect();
        match names.as_slice() {
            [] => format!("{} takes no arguments", tool.name),
            names => format!("{} takes {}", tool.name, names.join(", ")),
        }
    };
    let Json::Object(fields) = given else {
        return Some("arguments are an object".to_string());
    };
    for (name, value) in fields {
        let Some(argument) = tool.arguments.iter().find(|a| a.name == name) else {
            return Some(format!("there is no argument '{name}'; {}", known()));
        };
        let what = match (argument.kind, value) {
            (Kind::Text, Json::Text(_))
            | (Kind::Number, Json::Number(_))
            | (Kind::Flag, Json::Bool(_)) => continue,
            (Kind::Text, _) => "a text",
            (Kind::Number, _) => "a number",
            (Kind::Flag, _) => "true or false",
        };
        return Some(format!("'{name}' is {what}"));
    }
    let mut needed = tool.arguments.iter().filter(|a| a.needed);
    let missing = needed.find(|a| given.get(a.name).is_none())?;
    Some(format!("'{}' is missing: {}", missing.name, missing.about))
}
