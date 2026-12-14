use std::str::FromStr;

use crate::error::Problem;
use crate::{Direction, Request, StackDirection};

/// A command as it is written after `paneleter` on the command line,
/// limited to those that act on the running daemon.
impl FromStr for Request {
    type Err = Problem;

    fn from_str(src: &str) -> Result<Self, Self::Err> {
        let words: Vec<&str> = src.split_whitespace().collect();
        let text = words.join(" ");
        let fail = |which: String| Problem(format!("runs `{text}`, which {which}"));
        let argument = |rest: &[&str], what: &str| match rest {
            [] => Err(fail(format!("needs a {what}"))),
            [one] => Ok(one.to_string()),
            _ => Err(fail("has more words than it takes".into())),
        };
        let direction = |rest: &[&str]| {
            let word = argument(rest, "direction")?;
            match word.as_str() {
                "left" => Ok(Direction::Left),
                "right" => Ok(Direction::Right),
                "up" => Ok(Direction::Up),
                "down" => Ok(Direction::Down),
                _ => Err(fail(format!("names an unknown direction `{word}`"))),
            }
        };
        match words.as_slice() {
            ["toggle"] => Ok(Request::TogglePlacement),
            ["place", "--center"] => Ok(Request::PlaceAtCenter),
            ["place", rest @ ..] => argument(rest, "panel").map(Request::Place),
            ["move", "display", rest @ ..] => direction(rest).map(Request::MoveDisplay),
            ["focus", "display", rest @ ..] => direction(rest).map(Request::FocusDisplay),
            ["focus", "stack", rest @ ..] => {
                let word = argument(rest, "stack direction")?;
                match word.as_str() {
                    "next" => Ok(Request::FocusStack(StackDirection::Next)),
                    "previous" => Ok(Request::FocusStack(StackDirection::Previous)),
                    _ => Err(fail(format!("names an unknown stack direction `{word}`"))),
                }
            }
            ["focus", "panel", rest @ ..] => argument(rest, "panel").map(Request::FocusPanel),
            ["swap", "panel", rest @ ..] => argument(rest, "panel").map(Request::SwapPanel),
            ["swap", rest @ ..] => direction(rest).map(Request::Swap),
            ["move", rest @ ..] => direction(rest).map(Request::Move),
            ["focus", rest @ ..] => direction(rest).map(Request::Focus),
            ["layout", "use", rest @ ..] => argument(rest, "layout").map(Request::LayoutUse),
            ["layout", "next"] => Ok(Request::LayoutNext),
            _ => Err(fail("is not a command for the daemon".into())),
        }
    }
}
