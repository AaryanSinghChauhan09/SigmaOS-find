// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for sigmaos-find-client (AAA pattern).
//!
//! Covers the JSON-lines wire contract and the client against a mock
//! daemon on a real Unix socket.

use sigmaos_find_client::{
    Client, Event, Passage, Recents, Request, Response, Status, socket_path,
};
use sigmaos_find_core::FileKind;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

fn tmpdir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sigmaos-find-client-test-{}-{}",
        std::process::id(),
        tag
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

// ---------------------------------------------------------------------------
// Wire format (serde contract)
// ---------------------------------------------------------------------------

#[test]
fn request_serializes_with_op_tag() {
    // Arrange
    let req = Request::Search {
        query: "dog on the beach".into(),
        limit: Some(10),
        kinds: vec![FileKind::Image],
        quick: true,
        session: Some("s1".into()),
    };

    // Act
    let json = serde_json::to_string(&req).unwrap();

    // Assert
    assert!(json.contains("\"op\":\"search\""), "got: {json}");
    assert!(json.contains("dog on the beach"));
    assert!(json.contains("\"quick\":true"));
    // round-trips
    let back: Request = serde_json::from_str(&json).unwrap();
    assert!(matches!(back, Request::Search { .. }));
}

#[test]
fn request_defaults_are_backward_compatible() {
    // Arrange: a minimal daemon-side line must deserialize
    let line = r#"{"op":"status"}"#;

    // Act
    let req: Request = serde_json::from_str(line).unwrap();

    // Assert
    assert!(matches!(req, Request::Status));
}

#[test]
fn response_hits_fills_defaults() {
    // Arrange: daemon may omit counts/chips/quick on older builds
    let line = r#"{"result":"hits","hits":[],"took_ms":1.5}"#;

    // Act
    let resp: Response = serde_json::from_str(line).unwrap();

    // Assert
    match resp {
        Response::Hits {
            hits,
            took_ms,
            counts,
            chips,
            quick,
        } => {
            assert!(hits.is_empty());
            assert_eq!(took_ms, 1.5);
            assert!(counts.is_empty());
            assert!(chips.is_empty());
            assert!(!quick);
        }
        other => panic!("unexpected: {other:?}"),
    }
}

#[test]
fn response_variants_parse() {
    // Arrange & Act & Assert
    assert!(matches!(
        serde_json::from_str::<Response>(r#"{"result":"superseded"}"#).unwrap(),
        Response::Superseded
    ));
    assert!(matches!(
        serde_json::from_str::<Response>(r#"{"result":"ok"}"#).unwrap(),
        Response::Ok
    ));
    match serde_json::from_str::<Response>(r#"{"result":"error","message":"index locked"}"#)
        .unwrap()
    {
        Response::Error { message } => assert_eq!(message, "index locked"),
        other => panic!("unexpected: {other:?}"),
    }
}

#[test]
fn status_recents_passage_roundtrip() {
    // Arrange
    let status = Status {
        version: "0.0.1".into(),
        state: "indexing".into(),
        files: 42,
        paused: false,
        ..Status::default()
    };
    let recents = Recents {
        searches: vec![("cats".into(), 1_700_000_000)],
        ..Recents::default()
    };
    let passage = Passage {
        text: "hello".into(),
        before: "prev".into(),
        after: "next".into(),
    };

    // Act & Assert
    let s: Status = serde_json::from_str(&serde_json::to_string(&status).unwrap()).unwrap();
    assert_eq!(s.state, "indexing");
    assert_eq!(s.files, 42);
    let r: Recents = serde_json::from_str(&serde_json::to_string(&recents).unwrap()).unwrap();
    assert_eq!(r.searches.len(), 1);
    let p: Passage = serde_json::from_str(&serde_json::to_string(&passage).unwrap()).unwrap();
    assert_eq!(p.text, "hello");
}

#[test]
fn event_tags_parse() {
    // Arrange & Act & Assert
    assert!(matches!(
        serde_json::from_str::<Event>(r#"{"event":"indexed","path":"/tmp/a.png","kind":"image"}"#)
            .unwrap(),
        Event::Indexed { .. }
    ));
    assert!(matches!(
        serde_json::from_str::<Event>(
            r#"{"event":"failed","path":"/tmp/b.pdf","error":"encrypted"}"#
        )
        .unwrap(),
        Event::Failed { .. }
    ));
    // internally-tagged enum: Status fields are flattened next to "event"
    let mut obj = serde_json::to_value(Status::default()).unwrap();
    obj.as_object_mut()
        .unwrap()
        .insert("event".into(), "status".into());
    assert!(matches!(
        serde_json::from_value::<Event>(obj).unwrap(),
        Event::Status(_)
    ));
}

// ---------------------------------------------------------------------------
// Client against a mock daemon (real Unix socket, sequential: env is
// process-global so all socket scenarios live in one test).
// ---------------------------------------------------------------------------

/// Spawn a mock daemon: accepts one connection, runs `script` against
/// the request lines it reads, then the connection is dropped by the
/// client or the script ends.
fn mock_daemon(
    sock: &PathBuf,
    script: impl Fn(BufReader<std::os::unix::net::UnixStream>) + Send + 'static,
) {
    let _ = std::fs::remove_file(sock);
    let listener = UnixListener::bind(sock).unwrap();
    thread::spawn(move || {
        if let Ok((stream, _)) = listener.accept() {
            stream
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            script(BufReader::new(stream));
        }
    });
}

fn set_socket(sock: &PathBuf) {
    // SAFETY: tests in this binary mutate SIGMAOS_FIND_SOCKET only
    // inside this single sequential test; no other test reads env.
    unsafe { std::env::set_var("SIGMAOS_FIND_SOCKET", sock) };
}

#[test]
fn client_protocol_against_mock_daemon() {
    let dir = tmpdir("mock");
    let sock = dir.join("find.sock");

    // --- socket_path honors SIGMAOS_FIND_SOCKET ---
    set_socket(&sock);
    assert_eq!(socket_path(), sock);

    // --- simple request/response ---
    let sock1 = dir.join("s1.sock");
    mock_daemon(&sock1, |mut r| {
        let mut line = String::new();
        r.read_line(&mut line).unwrap();
        assert!(line.contains("\"op\":\"status\""), "got: {line}");
        r.get_mut().write_all(b"{\"result\":\"ok\"}\n").unwrap();
    });
    set_socket(&sock1);
    let mut c = Client::connect().unwrap();
    c.simple(&Request::Status).unwrap();

    // --- error response surfaces the daemon's message ---
    let sock2 = dir.join("s2.sock");
    mock_daemon(&sock2, |mut r| {
        let mut line = String::new();
        r.read_line(&mut line).unwrap();
        r.get_mut()
            .write_all(b"{\"result\":\"error\",\"message\":\"index is locked\"}\n")
            .unwrap();
    });
    set_socket(&sock2);
    let mut c = Client::connect().unwrap();
    let err = c.simple(&Request::Pause).unwrap_err();
    assert!(err.to_string().contains("index is locked"), "got: {err}");

    // --- hits response maps into Reply ---
    let sock3 = dir.join("s3.sock");
    mock_daemon(&sock3, |mut r| {
        let mut line = String::new();
        r.read_line(&mut line).unwrap();
        r.get_mut()
            .write_all(b"{\"result\":\"hits\",\"hits\":[],\"took_ms\":2.5,\"quick\":true}\n")
            .unwrap();
    });
    set_socket(&sock3);
    let mut c = Client::connect().unwrap();
    let reply = c
        .search_with(&Request::Search {
            query: "cats".into(),
            limit: None,
            kinds: vec![],
            quick: true,
            session: None,
        })
        .unwrap();
    assert!(reply.quick);
    assert_eq!(reply.took_ms, 2.5);
    assert!(reply.hits.is_empty());

    // --- superseded response maps to the flag ---
    let sock4 = dir.join("s4.sock");
    mock_daemon(&sock4, |mut r| {
        let mut line = String::new();
        r.read_line(&mut line).unwrap();
        r.get_mut()
            .write_all(b"{\"result\":\"superseded\"}\n")
            .unwrap();
    });
    set_socket(&sock4);
    let mut c = Client::connect().unwrap();
    let reply = c
        .search_with(&Request::Search {
            query: "cats".into(),
            limit: None,
            kinds: vec![],
            quick: false,
            session: Some("s".into()),
        })
        .unwrap();
    assert!(reply.superseded);

    // --- closed connection is an error, not a panic ---
    // (daemon reads the request, then dies without answering)
    let sock5 = dir.join("s5.sock");
    mock_daemon(&sock5, |mut r| {
        let mut line = String::new();
        r.read_line(&mut line).unwrap();
    });
    set_socket(&sock5);
    let mut c = Client::connect().unwrap();
    let err = c.request(&Request::Status).unwrap_err();
    assert!(
        err.to_string().contains("closed the connection"),
        "got: {err}"
    );

    // --- subscribe streams events until EOF ---
    let sock6 = dir.join("s6.sock");
    mock_daemon(&sock6, |mut r| {
        let mut line = String::new();
        r.read_line(&mut line).unwrap();
        assert!(line.contains("\"op\":\"subscribe\""), "got: {line}");
        let w = r.get_mut();
        w.write_all(
            b"{\"event\":\"indexed\",\"path\":\"/tmp/a.png\",\"kind\":\"image\"}\n\
              {\"event\":\"failed\",\"path\":\"/tmp/b.pdf\",\"error\":\"encrypted\"}\n",
        )
        .unwrap();
    });
    set_socket(&sock6);
    let c = Client::connect().unwrap();
    let (tx, rx) = mpsc::channel();
    c.subscribe(move |ev| {
        tx.send(ev).unwrap();
        true
    })
    .unwrap();
    let events: Vec<Event> = rx.try_iter().collect();
    assert_eq!(events.len(), 2);
    assert!(matches!(events[0], Event::Indexed { .. }));
    assert!(matches!(events[1], Event::Failed { .. }));

    // --- subscribe stops early when the callback declines ---
    let sock7 = dir.join("s7.sock");
    mock_daemon(&sock7, |mut r| {
        let mut line = String::new();
        r.read_line(&mut line).unwrap();
        let w = r.get_mut();
        for i in 0..3 {
            let _ = writeln!(
                w,
                "{{\"event\":\"indexed\",\"path\":\"/tmp/f{i}.png\",\"kind\":\"image\"}}"
            );
        }
    });
    set_socket(&sock7);
    let c = Client::connect().unwrap();
    let mut seen = 0;
    c.subscribe(|_ev| {
        seen += 1;
        false // stop after the first event
    })
    .unwrap();
    assert_eq!(seen, 1);

    // --- is_running reflects socket presence ---
    set_socket(&dir.join("nonexistent.sock"));
    assert!(!Client::is_running());
    set_socket(&sock1);
    // sock1's daemon already exited after one request; listener is gone
    // once accepted+closed, so is_running may be false — just ensure no panic.
    let _ = Client::is_running();
}
