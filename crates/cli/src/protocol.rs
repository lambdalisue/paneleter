//! One command per connection: the client writes a line, the daemon answers
//! with `ok` or `error: <problem>` on a line and closes.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use paneleter_core::Request;

/// How long either side waits for the other. The daemon handles commands
/// one at a time on its only thread, so a client that stops talking must
/// not hold it up.
const PATIENCE: Duration = Duration::from_secs(1);

/// The daemon's answer to `line`, carrying the command out when it is one.
pub fn answer(line: &str, carry_out: impl FnOnce(Request)) -> String {
    match line.parse::<Request>() {
        Ok(request) => {
            carry_out(request);
            "ok".into()
        }
        Err(problem) => format!("error: {problem}"),
    }
}

/// Reads one command from `stream`, carries it out and answers.
pub fn serve(stream: UnixStream, carry_out: impl FnOnce(Request)) {
    let _ = stream.set_read_timeout(Some(PATIENCE));
    let _ = stream.set_write_timeout(Some(PATIENCE));
    let mut line = String::new();
    if let Err(error) = BufReader::new(&stream).read_line(&mut line) {
        tracing::debug!(%error, "a client sent no command");
        return;
    }
    let reply = answer(line.trim(), carry_out);
    if let Err(error) = writeln!(&stream, "{reply}") {
        tracing::debug!(%error, "a client left before the answer");
    }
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
