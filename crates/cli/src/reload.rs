//! Deciding what a fresh read of a watched file asks for.

use std::str::FromStr;

/// What a read of a watched file asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome<T> {
    /// Nothing changed since the content last applied or the problem last
    /// reported.
    Same,
    /// The file holds new valid content, to be applied.
    Changed(T),
    /// The file cannot be read or is invalid; the content applied before
    /// stays in effect.
    Failed(String),
}

/// The state of one watched file between reads.
#[derive(Debug, Default)]
pub struct Reload {
    /// The text last applied.
    applied: Option<String>,
    /// The problem last reported, until the file is fine again.
    reported: Option<String>,
}

impl Reload {
    /// Whether any content of the file has been applied yet.
    pub fn has_applied(&self) -> bool {
        self.applied.is_some()
    }

    pub fn take<T>(&mut self, read: std::io::Result<String>) -> Outcome<T>
    where
        T: FromStr,
        T::Err: std::fmt::Display,
    {
        self.take_with(read, str::parse::<T>)
    }

    pub fn take_with<T, E: std::fmt::Display>(
        &mut self,
        read: std::io::Result<String>,
        parse: impl FnOnce(&str) -> Result<T, E>,
    ) -> Outcome<T> {
        let problem = match read {
            Err(error) => format!("cannot be read: {error}"),
            Ok(text) if self.applied.as_ref() == Some(&text) => {
                self.reported = None;
                return Outcome::Same;
            }
            Ok(text) => match parse(&text) {
                Ok(content) => {
                    self.applied = Some(text);
                    self.reported = None;
                    return Outcome::Changed(content);
                }
                Err(error) => error.to_string(),
            },
        };
        if self.reported.as_ref() == Some(&problem) {
            return Outcome::Same;
        }
        self.reported = Some(problem.clone());
        Outcome::Failed(problem)
    }
}

#[cfg(test)]
mod tests;
