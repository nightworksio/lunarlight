//! A manager's program, which answers as a test says.

use std::collections::VecDeque;
use std::sync::Arc;

use lunarlight_daemon::{Commands, CommandsError, Program, Ran};

use crate::awaited::awaited;
use crate::held::Held;

/// A [`Commands`] that runs nothing: each call is answered with the next
/// answer the test gave it, and kept as the words of its command line. Its
/// clones are one.
///
/// A call past the last answer is refused, as of a machine that has no such
/// program.
#[derive(Debug, Clone, Default)]
pub struct FakeCommands(Arc<Held<Calls>>);

#[derive(Default)]
struct Calls {
    answers: VecDeque<Ran>,
    asked: Vec<String>,
    given: Vec<String>,
}

impl FakeCommands {
    /// Commands with no answer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Answers the next call that has no answer yet with `status`, and with
    /// `said` on its output, or on its error output where `status` is not
    /// `0`.
    pub fn answer(&self, status: i32, said: impl Into<Vec<u8>>) {
        let said = said.into();
        let (output, errors) = if status == 0 {
            (said, Vec::new())
        } else {
            (Vec::new(), said)
        };
        self.answer_with(Ran {
            status: Some(status),
            output,
            errors,
        });
    }

    /// Answers the next call that has no answer yet with `ran`.
    pub fn answer_with(&self, ran: Ran) {
        self.0.lock().answers.push_back(ran);
    }

    /// Each call that was waited for and not taken, in order: the program and
    /// its arguments, a space between them. An argument that is empty or holds
    /// a space is between quotes, so what was handed over as one word is not
    /// read as two.
    #[must_use]
    pub fn asked(&self) -> Vec<String> {
        self.0.lock().asked.clone()
    }

    /// What [`asked`](Self::asked) answers, taken from what it keeps: the calls
    /// of one step of a test, where the next asks for its own.
    #[must_use]
    pub fn take_asked(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().asked)
    }

    /// What each call was handed to read, in order, those that were handed
    /// nothing left out.
    #[must_use]
    pub fn given(&self) -> Vec<String> {
        self.0.lock().given.clone()
    }

    /// How many answers no call was given.
    #[must_use]
    pub fn left(&self) -> usize {
        self.0.lock().answers.len()
    }

    fn run_now(
        &self,
        program: Program,
        arguments: &[String],
        input: &[u8],
    ) -> Result<Ran, CommandsError> {
        let mut held = self.0.lock();
        let mut line = program.name().to_owned();
        for argument in arguments {
            let quote = if argument.is_empty() || argument.contains(' ') {
                "\""
            } else {
                ""
            };
            line.extend([" ", quote, argument.as_str(), quote]);
        }
        held.asked.push(line);
        if !input.is_empty() {
            held.given.push(String::from_utf8_lossy(input).into_owned());
        }
        held.answers
            .pop_front()
            .ok_or_else(|| CommandsError::new(program, "the test has no answer left"))
    }
}

impl Commands for FakeCommands {
    async fn run(
        &self,
        program: Program,
        arguments: Vec<String>,
        input: Vec<u8>,
    ) -> Result<Ran, CommandsError> {
        awaited(|| self.run_now(program, &arguments, &input)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::finished;

    #[test]
    fn each_call_is_kept_and_given_the_next_answer() {
        let commands = FakeCommands::new();
        commands.answer(0, "said");
        commands.answer(5, "refused");
        assert_eq!(commands.left(), 2);
        let run = |program, argument: &str| {
            finished(commands.clone().run(
                program,
                vec![argument.to_owned(), "x".to_owned()],
                Vec::new(),
            ))
        };
        let well = Ran {
            status: Some(0),
            output: b"said".to_vec(),
            errors: Vec::new(),
        };
        assert_eq!(run(Program::Systemctl, "show"), Ok(well));
        let ill = Ran {
            status: Some(5),
            output: Vec::new(),
            errors: b"refused".to_vec(),
        };
        assert_eq!(run(Program::Launchctl, "print"), Ok(ill));
        assert_eq!(commands.left(), 0);
        let none = CommandsError::new(Program::Schtasks, "the test has no answer left");
        assert_eq!(run(Program::Schtasks, "/Query"), Err(none));
        let asked = ["systemctl show x", "launchctl print x", "schtasks /Query x"];
        assert_eq!(commands.asked(), asked);
        assert_eq!(commands.take_asked(), asked);
        assert_eq!(commands.asked(), Vec::<String>::new());
        assert_eq!(commands.given(), Vec::<String>::new());
    }

    #[test]
    fn an_argument_that_is_one_word_is_not_kept_as_two() {
        let commands = FakeCommands::new();
        commands.answer(0, "");
        let arguments = ["stop", "two words", ""].map(str::to_owned).to_vec();
        assert!(finished(commands.run(Program::Systemctl, arguments, b"read".to_vec())).is_ok());
        assert_eq!(commands.asked(), [r#"systemctl stop "two words" """#]);
        for _ in 0..2 {
            assert_eq!(commands.given(), ["read"]);
        }
    }
}
