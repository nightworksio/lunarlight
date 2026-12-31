//! The questions, each written to the output and answered by a line of the
//! input.

use std::fmt;
use std::fmt::Write as _;
use std::io::{self, BufRead, IsTerminal, Read, Stderr, StdinLock, Write};

use lunarlight_secret::Secret;
use lunarlight_shown::{Shown, ShownLines};
use zeroize::{Zeroize, Zeroizing};

use crate::echo::Terminal;
use crate::error::PromptError;

/// The most bytes an answer takes, its line's end left out.
pub const MOST_ANSWER: usize = 4096;

/// How often a question is asked before it is refused as answered wrongly.
pub const TRIES: usize = 3;

/// The most bytes one read of an answer takes: [`MOST_ANSWER`], and the two
/// of a line's end, `\r\n`. Held as both of the types it is used as.
const READ: usize = 4098;
const READ_BYTES: u64 = 4098;

/// Questions asked on an output and answered by lines of an input.
///
/// [`Prompt::standard`] asks on the standard error, so that the program's
/// standard output holds its output alone, and reads the standard input.
/// [`Prompt::new`] asks on any output and reads any input, as a test does.
pub struct Prompt<I, O> {
    input: I,
    output: O,
    /// The terminal the input is, where it is one: its echo shows what is
    /// typed, and is turned off for a secret.
    terminal: Option<Terminal>,
    /// Whether a secret may be read as a line of an input that is no
    /// terminal.
    piped: bool,
}

impl Prompt<StdinLock<'static>, Stderr> {
    /// Questions asked on the standard error and answered on the standard
    /// input, which holds the standard input for as long as it lives.
    ///
    /// Where the standard input is no terminal, as where a script pipes its
    /// answers in, each question still reads a line of it, and a secret is
    /// refused unless [`Prompt::secrets_piped`] says it may be read so.
    #[must_use]
    pub fn standard() -> Self {
        let input = io::stdin();
        let terminal = input.is_terminal().then_some(Terminal::standard());
        Self {
            input: input.lock(),
            output: io::stderr(),
            terminal,
            piped: false,
        }
    }
}

impl<I: BufRead, O: Write> Prompt<I, O> {
    /// Questions written to `output` and answered by lines of `input`, which
    /// is no terminal.
    #[must_use]
    pub const fn new(input: I, output: O) -> Self {
        Self {
            input,
            output,
            terminal: None,
            piped: false,
        }
    }

    /// The same, reading a secret as a line of an input that is no terminal,
    /// as a program does that is told to take its secret from the standard
    /// input. At a terminal, a secret is typed with the echo off either way.
    #[must_use]
    pub fn secrets_piped(self) -> Self {
        Self {
            piped: true,
            ..self
        }
    }

    /// Whether the input is a terminal, where a person answers.
    #[must_use]
    pub const fn is_terminal(&self) -> bool {
        self.terminal.is_some()
    }

    /// The answer to `question`, as it was typed, without its line's end.
    ///
    /// # Errors
    ///
    /// [`PromptError::Closed`] where the input ended first, and the
    /// refusals of every answer (see [`PromptError`]).
    pub fn ask(&mut self, question: &str) -> Result<String, PromptError> {
        let mut answer = self.answer(&format!("{}: ", ShownLines(question)))?;
        Ok(std::mem::take(&mut *answer))
    }

    /// The answer to `question` as it was typed, or `default` where none
    /// was typed but blanks.
    ///
    /// # Errors
    ///
    /// As [`Prompt::ask`].
    pub fn ask_or(&mut self, question: &str, default: &str) -> Result<String, PromptError> {
        let asked = format!("{} [{}]: ", ShownLines(question), Shown(default));
        let mut answer = self.answer(&asked)?;
        if answer.trim().is_empty() {
            return Ok(default.to_owned());
        }
        Ok(std::mem::take(&mut *answer))
    }

    /// Whether `question` is answered yes: `y` or `yes`, and no for `n` or
    /// `no`, in any case. An answer of blanks is `default`, where there is
    /// one, which the question shows in capitals.
    ///
    /// # Errors
    ///
    /// [`PromptError::Wrong`] where none of these is typed [`TRIES`] times
    /// over, and the refusals of every answer.
    pub fn confirm(&mut self, question: &str, default: Option<bool>) -> Result<bool, PromptError> {
        let marks = match default {
            None => "y/n",
            Some(true) => "Y/n",
            Some(false) => "y/N",
        };
        let asked = format!("{} [{marks}]: ", ShownLines(question));
        self.until(&asked, |answer| match answer {
            "" => default,
            yes if yes.eq_ignore_ascii_case("y") || yes.eq_ignore_ascii_case("yes") => Some(true),
            no if no.eq_ignore_ascii_case("n") || no.eq_ignore_ascii_case("no") => Some(false),
            _ => None,
        })
    }

    /// Which of `choices` answers `question`, by its place among them from
    /// zero. Each is listed under the question by a number from one, and is
    /// chosen by its number or by its whole text.
    ///
    /// # Errors
    ///
    /// [`PromptError::NoChoices`] where `choices` is empty,
    /// [`PromptError::Wrong`] where none is chosen [`TRIES`] times over, and
    /// the refusals of every answer.
    pub fn choose(&mut self, question: &str, choices: &[&str]) -> Result<usize, PromptError> {
        if choices.is_empty() {
            return Err(PromptError::NoChoices);
        }
        let mut asked = format!("{}\n", ShownLines(question));
        for (at, choice) in choices.iter().enumerate() {
            // Writing to a String does not fail.
            let _ = writeln!(asked, "  {}) {}", at.saturating_add(1), Shown(choice));
        }
        let _ = write!(asked, "[1-{}]: ", choices.len());
        self.until(&asked, |answer| {
            let numbered = answer.parse::<usize>().ok().and_then(|number| {
                let at = number.checked_sub(1)?;
                (at < choices.len()).then_some(at)
            });
            numbered.or_else(|| choices.iter().position(|choice| *choice == answer))
        })
    }

    /// A secret, typed in answer to `question` with the terminal's echo off,
    /// so nothing of it shows. Its line's end is left out, and the bytes it
    /// was read into are cleared.
    ///
    /// # Errors
    ///
    /// [`PromptError::NoTerminal`] where the input is no terminal and
    /// [`Prompt::secrets_piped`] was not said, [`PromptError::Echoing`]
    /// where the echo could not be turned off, and the refusals of every
    /// answer.
    pub fn secret(&mut self, question: &str) -> Result<Secret<String>, PromptError> {
        let hidden = match self.terminal {
            Some(terminal) => Some(terminal.hide().map_err(|_| PromptError::Echoing)?),
            None if self.piped => None,
            None => return Err(PromptError::NoTerminal),
        };
        self.put(&format!("{}: ", ShownLines(question)))?;
        let answer = self.line();
        drop(hidden);
        // Nothing of the answer was shown, the end of its line neither.
        self.output.write_all(b"\n")?;
        let mut answer = answer?;
        Ok(Secret::new(std::mem::take(&mut *answer)))
    }

    /// The answer to what `asked` writes that `read` takes, asked again
    /// until it is one, [`TRIES`] times at most.
    fn until<T>(
        &mut self,
        asked: &str,
        read: impl Fn(&str) -> Option<T>,
    ) -> Result<T, PromptError> {
        for _ in 0..TRIES {
            let answer = self.answer(asked)?;
            if let Some(taken) = read(answer.trim()) {
                return Ok(taken);
            }
        }
        Err(PromptError::Wrong)
    }

    /// The line that answers what `asked` writes. A terminal shows the line
    /// as it is typed, its end too; any other input is shown nothing of, so
    /// its line is ended here, and the next question starts on a line of
    /// its own.
    fn answer(&mut self, asked: &str) -> Result<Zeroizing<String>, PromptError> {
        self.put(asked)?;
        let answer = self.line();
        if self.terminal.is_none() {
            self.output.write_all(b"\n")?;
        }
        answer
    }

    /// Writes `asked` where it is read before the answer is waited for.
    fn put(&mut self, asked: &str) -> Result<(), PromptError> {
        self.output.write_all(asked.as_bytes())?;
        Ok(self.output.flush()?)
    }

    /// The next line of the input, without its end.
    ///
    /// It is read into room for the most an answer takes, so the bytes are
    /// never moved to more room, leaving a copy behind, and are cleared once
    /// they are dropped. A line too long is read to its end and dropped, so
    /// the next question is not answered by its rest.
    fn line(&mut self) -> Result<Zeroizing<String>, PromptError> {
        let mut bytes = Zeroizing::new(Vec::with_capacity(READ));
        let read = (&mut self.input)
            .take(READ_BYTES)
            .read_until(b'\n', &mut bytes)?;
        if read == 0 {
            return Err(PromptError::Closed);
        }
        if bytes.last() == Some(&b'\n') {
            bytes.pop();
            if bytes.last() == Some(&b'\r') {
                bytes.pop();
            }
        } else if read == READ {
            self.drain()?;
            return Err(PromptError::TooLong);
        }
        if bytes.len() > MOST_ANSWER {
            return Err(PromptError::TooLong);
        }
        match String::from_utf8(std::mem::take(&mut *bytes)) {
            Ok(text) => Ok(Zeroizing::new(text)),
            Err(error) => {
                error.into_bytes().zeroize();
                Err(PromptError::NotText)
            }
        }
    }

    /// Reads past the rest of a line.
    fn drain(&mut self) -> Result<(), PromptError> {
        loop {
            let held = self.input.fill_buf()?;
            if held.is_empty() {
                return Ok(());
            }
            let end = held.iter().position(|byte| *byte == b'\n');
            let used = end.map_or(held.len(), |at| at.saturating_add(1));
            self.input.consume(used);
            if end.is_some() {
                return Ok(());
            }
        }
    }
}

impl<I, O> fmt::Debug for Prompt<I, O> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Prompt")
            .field("terminal", &self.terminal.is_some())
            .field("secrets_piped", &self.piped)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
