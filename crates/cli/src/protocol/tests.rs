use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::thread;

use crate::control::Operation;
use paneleter_core::{Direction, Request};

use super::*;

/// A socket path in a fresh directory, removed with it.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("paneleter-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        Scratch(dir)
    }

    fn socket(&self) -> PathBuf {
        self.0.join("s.sock")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_valid_command_is_carried_out_and_answered_ok() {
    let mut seen = Vec::new();
    assert_eq!(
        answer("focus left", |r| {
            seen.push(r);
            Ok(())
        }),
        "ok"
    );
    assert_eq!(seen, [Operation::Window(Request::Focus(Direction::Left))]);
}

#[test]
fn an_invalid_command_is_answered_with_the_problem_and_not_carried_out() {
    let mut seen = Vec::new();
    assert_eq!(
        answer("daemon", |r| {
            seen.push(r);
            Ok(())
        }),
        "error: runs `daemon`, which is not a command for the daemon"
    );
    assert!(seen.is_empty());
}

#[test]
fn a_command_travels_to_the_daemon_and_back() {
    let (client, daemon) = UnixStream::pair().expect("a socket pair");
    let server = thread::spawn(move || {
        let stream = daemon;
        let mut seen = Vec::new();
        serve(stream, |r| {
            seen.push(r);
            Ok(())
        });
        seen
    });
    assert_eq!(exchange(client, "place main"), Ok(()));
    assert_eq!(
        server.join().expect("server"),
        [Operation::Window(Request::Place("main".into()))]
    );
}

#[test]
fn an_error_from_the_daemon_is_returned() {
    let (client, daemon) = UnixStream::pair().expect("a socket pair");
    let server = thread::spawn(move || {
        let stream = daemon;
        serve(stream, |_| Ok(()));
    });
    assert_eq!(
        exchange(client, "swap"),
        Err("runs `swap`, which needs a direction".into())
    );
    server.join().expect("server");
}

#[test]
fn without_a_daemon_sending_fails() {
    let scratch = Scratch::new("absent");
    let error = send(&scratch.socket(), "focus left").expect_err("no daemon");
    assert!(error.starts_with("no daemon is running"), "{error}");
}

#[test]
fn a_command_longer_than_any_command_is_refused_without_waiting_for_its_end() {
    let (client, daemon) = UnixStream::pair().expect("a socket pair");
    let mut seen = Vec::new();
    {
        use std::io::Write;
        (&client).write_all(&[b'x'; 2 * LONGEST]).expect("write");
    }
    serve(daemon, |r| {
        seen.push(r);
        Ok(())
    });
    let mut reply = String::new();
    use std::io::BufRead;
    std::io::BufReader::new(&client)
        .read_line(&mut reply)
        .expect("a reply");
    assert_eq!(
        reply.trim(),
        format!("error: a command is at most {LONGEST} bytes")
    );
    assert!(seen.is_empty());
}

#[test]
fn a_failed_restore_is_reported_to_the_client() {
    assert_eq!(
        answer("snapshot restore absent", |_| Err(
            "snapshot not found".into()
        )),
        "error: snapshot not found"
    );
}
