// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A client of either age, message by message.

use stationowl_mcp::{Argument, Arguments, Json, Kind, Server, Told, Tool, VERSION};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

const TOOLS: [Tool; 1] = [Tool {
    name: "echo",
    about: "Says it again.",
    arguments: &[
        Argument {
            name: "word",
            kind: Kind::Text,
            needed: true,
            about: "what to say",
        },
        Argument {
            name: "times",
            kind: Kind::Number,
            needed: false,
            about: "how often",
        },
    ],
}];

fn echo(_: &Tool, given: &Arguments) -> Told {
    let word = given.get("word").unwrap_or_default();
    let times = given.get("times").map_or(1, |n| n.parse().unwrap());
    if word == "slow" {
        std::thread::sleep(Duration::from_millis(200));
    }
    Told {
        text: word.repeat(times),
        failed: false,
    }
}

/// Every answer to these lines.
fn talk(lines: &[&str]) -> Vec<Json> {
    let server = Server {
        name: "test",
        version: "1",
        instructions: "look",
        tools: &TOOLS,
    };
    let mut out = Vec::new();
    let input = lines.join("\n");
    server.serve(input.as_bytes(), &mut out, echo).unwrap();
    let text = String::from_utf8(out).unwrap();
    text.lines().map(|l| Json::parse(l).unwrap()).collect()
}

fn at<'a>(json: &'a Json, path: &str) -> &'a Json {
    let step = |json: &'a Json, key: &str| match key.parse::<usize>() {
        Ok(i) => &json.as_list()[i],
        Err(_) => json.get(key).unwrap_or(&Json::Null),
    };
    path.split('.').fold(json, step)
}

/// A request of the present revision.
fn modern(id: &str, method: &str, params: &str) -> String {
    let meta = format!(
        r#""_meta":{{"io.modelcontextprotocol/protocolVersion":"{VERSION}","io.modelcontextprotocol/clientCapabilities":{{}}}}"#
    );
    let more = if params.is_empty() { "" } else { "," };
    format!(
        r#"{{"jsonrpc":"2.0","id":{id},"method":"{method}","params":{{{meta}{more}{params}}}}}"#
    )
}

#[test]
fn every_message_of_the_present_revision_stands_alone() {
    let call = r#""name":"echo","arguments":{"word":"ha","times":2}"#;
    let all = talk(&[
        &modern("\"a\"", "server/discover", ""),
        &modern("2", "tools/list", ""),
        &modern("3", "tools/call", call),
        &modern("4", "ping", ""),
    ]);
    let find = |id: &str| all.iter().find(|m| at(m, "id").to_string() == id).unwrap();
    let discovered = find("\"a\"");
    assert_eq!(
        at(discovered, "result.supportedVersions.0"),
        &Json::text(VERSION)
    );
    assert_eq!(at(discovered, "result.cacheScope"), &Json::text("private"));
    let listed = find("2");
    assert_eq!(at(listed, "result.tools.0.name"), &Json::text("echo"));
    let schema = at(listed, "result.tools.0.inputSchema").to_string();
    assert_eq!(
        schema,
        r#"{"type":"object","properties":{"word":{"type":"string","description":"what to say"},"times":{"type":"number","description":"how often"}},"required":["word"],"additionalProperties":false}"#
    );
    let told = find("3");
    assert_eq!(at(told, "result.resultType"), &Json::text("complete"));
    assert_eq!(at(told, "result.content.0.text"), &Json::text("haha"));
    assert_eq!(at(told, "result.isError"), &Json::Bool(false));
    // gone with the handshake
    assert_eq!(at(find("4"), "error.code").to_string(), "-32601");
}

#[test]
fn a_client_with_a_handshake_is_served_as_well() {
    let hello = |version: &str| {
        format!(
            r#"{{"jsonrpc":"2.0","id":0,"method":"initialize","params":{{"protocolVersion":"{version}","capabilities":{{}},"clientInfo":{{"name":"c","version":"1"}}}}}}"#
        )
    };
    let all = talk(&[
        &hello("2025-06-18"),
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"echo","arguments":{"word":"x"}}}"#,
    ]);
    assert_eq!(all.len(), 4);
    assert_eq!(
        at(&all[0], "result.protocolVersion"),
        &Json::text("2025-06-18")
    );
    assert_eq!(at(&all[1], "result"), &Json::Object(Vec::new()));
    assert_eq!(at(&all[3], "result.content.0.text"), &Json::text("x"));
    let other = talk(&[&hello("1999-01-01")]);
    assert_eq!(
        at(&other[0], "result.protocolVersion"),
        &Json::text("2025-11-25")
    );
}

#[test]
fn what_is_wrong_is_said_and_nothing_stops() {
    let bare = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
    let old = modern("1", "tools/list", "").replace(VERSION, "1900-01-01");
    let code = |line: &str, code: &str, word: &str| {
        let all = talk(&[line, &modern("99", "tools/list", "")]);
        assert_eq!(all.len(), 2, "{line}");
        assert_eq!(at(&all[0], "error.code").to_string(), code, "{line}");
        assert!(all[0].to_string().contains(word), "{}", all[0]);
        assert_eq!(at(&all[1], "id").to_string(), "99");
    };
    code("{nonsense", "-32700", "not JSON");
    code("[]", "-32600", "method");
    code(
        r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#,
        "-32600",
        "id",
    );
    code(bare, "-32602", "initialize");
    code(
        &old,
        "-32022",
        r#""supported":["2026-07-28"],"requested":"1900-01-01""#,
    );
    code(
        &modern("1", "resources/list", ""),
        "-32601",
        "resources/list",
    );
    code(
        &modern("1", "tools/call", r#""name":"rm""#),
        "-32602",
        "Unknown tool: rm",
    );
    // these are for the model
    let wrong = |arguments: &str, word: &str| {
        let params = format!(r#""name":"echo","arguments":{arguments}"#);
        let all = talk(&[&modern("1", "tools/call", &params)]);
        assert_eq!(
            at(&all[0], "result.isError"),
            &Json::Bool(true),
            "{arguments}"
        );
        assert!(all[0].to_string().contains(word), "{}", all[0]);
    };
    wrong("{}", "'word' is missing");
    wrong(r#"{"word":1}"#, "'word' is a text");
    wrong(
        r#"{"word":"a","size":1}"#,
        "there is no argument 'size'; echo takes word, times",
    );
    wrong("7", "object");
    // answers and notes that nobody waits for
    let quiet = [
        r#"{"jsonrpc":"2.0","id":5,"result":{}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/x"}"#,
        "",
    ];
    assert!(talk(&quiet).is_empty());
}

#[test]
fn a_call_that_is_not_wanted_any_more_gets_no_answer() {
    let call = |id: &str, word: &str| {
        let params = format!(r#""name":"echo","arguments":{{"word":"{word}"}}"#);
        modern(id, "tools/call", &params)
    };
    let all = talk(&[
        &call("1", "slow"),
        &call("2", "quick"),
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":1}}"#,
    ]);
    assert_eq!(all.len(), 1);
    assert_eq!(at(&all[0], "id").to_string(), "2");
    // the slow one does not hold up the others
    let all = talk(&[&call("1", "slow"), &call("1", "quick"), &call("2", "quick")]);
    let ids: Vec<_> = all.iter().map(|m| at(m, "id").to_string()).collect();
    assert_eq!(ids, ["1", "2", "1"]);
    assert_eq!(at(&all[0], "error.code").to_string(), "-32600");
}

#[test]
fn no_more_than_four_work_at_once() {
    static NOW: AtomicU32 = AtomicU32::new(0);
    static MOST: AtomicU32 = AtomicU32::new(0);
    let server = Server {
        name: "test",
        version: "1",
        instructions: "",
        tools: &TOOLS,
    };
    let lines: Vec<String> = (0..12)
        .map(|n| {
            let params = r#""name":"echo","arguments":{"word":"x"}"#;
            modern(&n.to_string(), "tools/call", params)
        })
        .collect();
    let mut out = Vec::new();
    let call = |_: &Tool, _: &Arguments| {
        let now = NOW.fetch_add(1, Ordering::SeqCst) + 1;
        MOST.fetch_max(now, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(20));
        NOW.fetch_sub(1, Ordering::SeqCst);
        Told {
            text: String::new(),
            failed: false,
        }
    };
    let input = lines.join("\n");
    server.serve(input.as_bytes(), &mut out, call).unwrap();
    assert_eq!(out.iter().filter(|b| **b == b'\n').count(), 12);
    assert!(MOST.load(Ordering::SeqCst) <= 4);
}
