//! One command per connection: the client writes a line, the daemon answers
//! with `ok` or `error: <problem>` on a line and closes.

#[cfg(any(test, target_os = "macos"))]
use std::io::Read;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;
#[cfg(any(test, target_os = "macos"))]
use std::time::Instant;

#[cfg(any(test, target_os = "macos"))]
use crate::control::Operation;

/// How long either side waits for the other. The daemon handles commands
/// one at a time on its only thread, so a client that stops talking must
/// not hold it up.
const PATIENCE: Duration = Duration::from_secs(1);

/// The daemon's answer to `line`, carrying the command out when it is one.
#[cfg(any(test, target_os = "macos"))]
pub fn answer(line: &str, carry_out: impl FnOnce(Operation) -> Result<(), String>) -> String {
    match line.parse::<Operation>() {
        Ok(request) => match carry_out(request) {
            Ok(()) => "ok".into(),
            Err(problem) => format!("error: {problem}"),
        },
        Err(problem) => format!("error: {problem}"),
    }
}

/// The longest command the daemon reads. Names in the layout file have no
/// limit of their own, so the bound sits far above any name a person writes;
/// it only keeps a client from holding the daemon's only thread with a line
/// that never ends.
#[cfg(any(test, target_os = "macos"))]
pub const LONGEST: usize = 4096;

/// Reads one command from `stream`, carries it out and answers.
#[cfg(any(test, target_os = "macos"))]
pub fn serve(stream: UnixStream, carry_out: impl FnOnce(Operation) -> Result<(), String>) {
    let _ = stream.set_write_timeout(Some(PATIENCE));
    let reply = match read_command(&stream) {
        Ok(line) => answer(line.trim(), carry_out),
        Err(problem) => format!("error: {problem}"),
    };
    if let Err(error) = writeln!(&stream, "{reply}") {
        tracing::debug!(%error, "a client left before the answer");
    }
}

/// One line from `stream`, given at most `PATIENCE` in all however slowly
/// the client writes, and at most `LONGEST` bytes.
#[cfg(any(test, target_os = "macos"))]
fn read_command(mut stream: &UnixStream) -> Result<String, String> {
    let deadline = Instant::now() + PATIENCE;
    let mut line = Vec::new();
    let mut chunk = [0; LONGEST];
    while !line.contains(&b'\n') {
        if line.len() > LONGEST {
            return Err(format!("a command is at most {LONGEST} bytes"));
        }
        let left = deadline
            .checked_duration_since(Instant::now())
            .filter(|left| !left.is_zero())
            .ok_or("the command did not arrive in time")?;
        let _ = stream.set_read_timeout(Some(left));
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => line.extend_from_slice(&chunk[..n]),
            Err(error) => return Err(format!("the command did not arrive: {error}")),
        }
    }
    let end = line.iter().position(|b| *b == b'\n').unwrap_or(line.len());
    if end > LONGEST {
        return Err(format!("a command is at most {LONGEST} bytes"));
    }
    String::from_utf8(line[..end].to_vec()).map_err(|_| "a command must be UTF-8".into())
}

/// Sends `command` to the daemon listening on `socket`.
pub fn send(socket: &Path, command: &str) -> Result<(), String> {
    let stream = UnixStream::connect(socket)
        .map_err(|error| format!("no daemon is running at {}: {error}", socket.display()))?;
    exchange(stream, command)
}

/// Writes `command` to a daemon on the other end of `stream` and reads its
/// answer.
pub fn exchange(stream: UnixStream, command: &str) -> Result<(), String> {
    let _ = stream.set_read_timeout(Some(PATIENCE * 5));
    writeln!(&stream, "{command}").map_err(|error| format!("cannot reach the daemon: {error}"))?;
    let mut reply = String::new();
    BufReader::new(&stream)
        .read_line(&mut reply)
        .map_err(|error| format!("the daemon did not answer: {error}"))?;
    match reply.trim() {
        "ok" => Ok(()),
        reply => Err(reply.strip_prefix("error: ").unwrap_or(reply).to_owned()),
    }
}

#[cfg(test)]
mod tests;
