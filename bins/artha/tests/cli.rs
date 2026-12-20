//! Command-line acceptance: a short backtest writes its report, the server starts in under 3 seconds,
//! a non-loopback bind is refused, and the committed OpenAPI document is current. Synthetic market only.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn artha(data: &std::path::Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_artha"));
    c.arg("--config")
        .arg(repo().join("config"))
        .arg("--data-dir")
        .arg(data);
    c.env_remove("ARTHA__SERVER__ALLOW_REMOTE")
        .env_remove("ARTHA__SERVER__BIND");
    c
}

#[test]
fn backtest_writes_a_report() {
    let dir = tempfile::tempdir().unwrap();
    let out = artha(dir.path())
        .args([
            "backtest",
            "--seeds",
            "1..3",
            "--sessions",
            "3",
            "--universe",
            "50",
        ])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "backtest failed: {stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let file = stdout
        .lines()
        .find_map(|l| l.strip_prefix("file"))
        .map(|p| PathBuf::from(p.trim()))
        .expect("the report path is printed");
    assert!(file.starts_with(dir.path().join("runs")), "{file:?}");
    let report: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(
        report["seeds"].as_array().map(Vec::len),
        Some(3),
        "three seeds: {}",
        report["seeds"]
    );
    let listed = artha(dir.path()).arg("report").output().unwrap();
    assert!(listed.status.success());
    let id = report["report_id"].as_str().unwrap();
    assert!(
        String::from_utf8_lossy(&listed.stdout).contains(id),
        "the report is listed"
    );
}

/// Abstentions stored for every run of a one-seed, one-session backtest in `data`.
fn stored_abstentions(data: &std::path::Path, keep_events: bool) -> usize {
    let mut cmd = artha(data);
    cmd.args([
        "backtest",
        "--seeds",
        "7",
        "--sessions",
        "1",
        "--universe",
        "50",
        "--burn-in-sessions",
        "0",
    ]);
    if keep_events {
        cmd.arg("--keep-events");
    }
    let out = cmd.output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let reader = artha_store::Reader::open(data.join("artha.db")).unwrap();
    let page = artha_store::Page::first(500);
    let runs = reader
        .runs(&artha_store::RunFilter::default(), &page)
        .unwrap()
        .items;
    assert_eq!(runs.len(), 1, "one seed, one run");
    reader
        .abstentions(
            &runs[0].config.id,
            &artha_store::AbstentionFilter::default(),
            &page,
        )
        .unwrap()
        .items
        .len()
}

#[test]
fn keep_events_stores_the_whole_run_of_a_backtest() {
    let summary = tempfile::tempdir().unwrap();
    let full = tempfile::tempdir().unwrap();
    assert_eq!(
        stored_abstentions(summary.path(), false),
        0,
        "a backtest keeps trades and summaries only (docs/03 §10)"
    );
    assert!(
        stored_abstentions(full.path(), true) > 0,
        "--keep-events stores every event"
    );
}

#[test]
fn serve_starts_in_under_three_seconds() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let mut child = artha(dir.path())
        .args(["serve", "--bind", "127.0.0.1:0"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let line = lines.next().expect("a start-up line").unwrap();
    let addr = line
        .split("http://")
        .nth(1)
        .and_then(|r| r.split_whitespace().next())
        .unwrap_or_else(|| panic!("no address in {line:?}"))
        .to_owned();
    assert!(line.contains("synthetic market"), "{line}");
    let mut body = String::new();
    loop {
        if let Ok(mut s) = TcpStream::connect(&addr) {
            s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            write!(
                s,
                "GET /api/v1/health HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            body.clear();
            let _ = s.read_to_string(&mut body);
            if body.starts_with("HTTP/1.1 200") {
                break;
            }
        }
        assert!(
            t0.elapsed() < Duration::from_secs(3),
            "not healthy within 3 s: {body}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let took = t0.elapsed();
    child.kill().unwrap();
    let _ = child.wait();
    assert!(took < Duration::from_secs(3), "start-up took {took:?}");
    eprintln!("start-up to a healthy answer: {took:?}");
}

#[test]
fn non_loopback_bind_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let out = artha(dir.path())
        .args(["serve", "--bind", "0.0.0.0:0"])
        .output()
        .unwrap();
    assert!(!out.status.success(), "a non-loopback bind must be refused");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("refusing to bind"), "{err}");
}

#[test]
fn committed_openapi_document_is_current() {
    let dir = tempfile::tempdir().unwrap();
    let out = artha(dir.path())
        .args(["openapi", "--check", "--out"])
        .arg(repo().join("web/openapi.json"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// `artha case run … --dump` stops quietly when its reader closes the pipe (`… | head -1`), where it
/// used to panic with "failed printing to stdout: Broken pipe" (finding 164).
#[test]
fn case_dump_exits_cleanly_when_the_reader_closes_the_pipe() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = artha(dir.path())
        .arg("--cases")
        .arg(repo().join("cases"))
        .args(["case", "run", "abstain.halted", "--dump", "bar"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut first = String::new();
    {
        let mut out = BufReader::new(child.stdout.take().unwrap());
        out.read_line(&mut first).unwrap();
    } // the reader is dropped here: the pipe closes with hundreds of rows still to write
    let status = child.wait().unwrap();
    let mut err = String::new();
    child.stderr.take().unwrap().read_to_string(&mut err).unwrap();
    assert!(first.starts_with('{'), "first row is JSON: {first}");
    assert!(!err.contains("panicked"), "no panic on a closed pipe: {err}");
    assert!(status.success(), "exit status {status:?}, stderr {err}");
}
