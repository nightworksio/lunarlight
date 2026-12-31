use std::error::Error as _;

use super::*;

/// What `ask` answers of a prompt that reads `input`, and what it wrote.
fn asked<T>(input: &str, ask: impl FnOnce(&mut Prompt<&[u8], &mut Vec<u8>>) -> T) -> (T, String) {
    let mut written = Vec::new();
    let answer = ask(&mut Prompt::new(input.as_bytes(), &mut written));
    (answer, String::from_utf8(written).unwrap())
}

/// The kind of what `answered` was refused as.
fn refused<T: fmt::Debug>(answered: Result<T, PromptError>) -> &'static str {
    answered.unwrap_err().kind()
}

#[test]
fn a_text_is_its_line_as_typed_without_its_end() {
    let (answer, written) = asked("  notes \n", |prompt| prompt.ask("Name"));
    assert_eq!(answer.unwrap(), "  notes ");
    // No terminal showed the answer, so its line is ended for it.
    assert_eq!(written, "Name: \n");
    let (answer, _) = asked("notes\r\n", |prompt| prompt.ask("Name"));
    assert_eq!(answer.unwrap(), "notes");
    // The last line of a script may have no end.
    let (answer, _) = asked("notes", |prompt| prompt.ask("Name"));
    assert_eq!(answer.unwrap(), "notes");
    let (answer, _) = asked("\n", |prompt| prompt.ask("Name"));
    assert_eq!(answer.unwrap(), "");
}

#[test]
fn a_default_is_shown_and_answers_where_only_blanks_are_typed() {
    let (answer, written) = asked(" \n", |prompt| prompt.ask_or("Region", "eu"));
    assert_eq!(answer.unwrap(), "eu");
    assert_eq!(written, "Region [eu]: \n");
    let (answer, _) = asked("us\n", |prompt| prompt.ask_or("Region", "eu"));
    assert_eq!(answer.unwrap(), "us");
}

#[test]
fn a_yes_or_a_no_is_read_in_any_case_and_a_blank_is_the_default() {
    for (typed, yes) in [
        ("y", true),
        ("YES", true),
        (" Yes ", true),
        ("n", false),
        ("No", false),
    ] {
        let (answer, _) = asked(&format!("{typed}\n"), |prompt| prompt.confirm("Go?", None));
        assert_eq!(answer.unwrap(), yes, "{typed}");
    }
    let (answer, written) = asked("\n", |prompt| prompt.confirm("Go?", Some(true)));
    assert!(answer.unwrap());
    assert_eq!(written, "Go? [Y/n]: \n");
    let (answer, written) = asked("\n", |prompt| prompt.confirm("Go?", Some(false)));
    assert!(!answer.unwrap());
    assert_eq!(written, "Go? [y/N]: \n");
}

#[test]
fn a_wrong_answer_is_asked_again_as_often_as_a_question_is_tried() {
    // A blank is no answer where there is no default.
    let (answer, written) = asked("\nsure\ny\n", |prompt| prompt.confirm("Go?", None));
    assert!(answer.unwrap());
    assert_eq!(written, "Go? [y/n]: \n".repeat(3));
    let (answer, written) = asked("a\nb\nc\ny\n", |prompt| prompt.confirm("Go?", None));
    assert_eq!(refused(answer), "wrong");
    assert_eq!(written, "Go? [y/n]: \n".repeat(TRIES));
}

#[test]
fn a_choice_is_listed_by_number_and_taken_by_its_number_or_its_text() {
    let plans = ["free", "team", "enterprise"];
    let (answer, written) = asked("2\n", |prompt| prompt.choose("Plan", &plans));
    assert_eq!(answer.unwrap(), 1);
    assert_eq!(
        written,
        "Plan\n  1) free\n  2) team\n  3) enterprise\n[1-3]: \n"
    );
    let (answer, _) = asked(" enterprise \n", |prompt| prompt.choose("Plan", &plans));
    assert_eq!(answer.unwrap(), 2);
    // Neither a number past the last nor zero is one of them.
    let (answer, _) = asked("4\n0\n1\n", |prompt| prompt.choose("Plan", &plans));
    assert_eq!(answer.unwrap(), 0);
    let (answer, _) = asked("Team\n", |prompt| prompt.choose("Plan", &plans));
    assert_eq!(refused(answer), "closed");
    let (answer, written) = asked("1\n", |prompt| prompt.choose("Plan", &[]));
    assert_eq!(refused(answer), "no_choices");
    assert_eq!(written, "");
}

#[test]
fn what_the_caller_hands_is_shown_with_its_control_characters_escaped() {
    let (_, written) = asked("\n", |prompt| prompt.ask_or("Clear\u{1b}[2J", "a\u{202e}b"));
    assert!(!written.contains('\u{1b}'));
    assert!(!written.contains('\u{202e}'));
    let (_, written) = asked("1\n", |prompt| {
        prompt.choose("Branch", &["main\nfake 2) x"])
    });
    assert_eq!(written.lines().count(), 3);
    // A question keeps the lines it was written in.
    let (_, written) = asked("\n", |prompt| prompt.ask("One\nTwo"));
    assert_eq!(written, "One\nTwo: \n");
}

#[test]
fn a_secret_is_refused_where_no_terminal_hides_it_unless_it_may_be_piped() {
    let (answer, written) = asked("hunter2\n", |prompt| prompt.secret("Token"));
    assert_eq!(refused(answer), "no_terminal");
    assert_eq!(written, "");
    let mut written = Vec::new();
    let token = Prompt::new(&b"hunter2\r\n"[..], &mut written)
        .secrets_piped()
        .secret("Token")
        .unwrap();
    assert_eq!(token.expose(), "hunter2");
    assert!(!format!("{token:?}").contains("hunter2"));
    assert!(!token.to_string().contains("hunter2"));
    assert_eq!(written, b"Token: \n");
}

#[test]
fn an_input_that_ends_first_answers_nothing() {
    let (answer, written) = asked("", |prompt| prompt.ask("Name"));
    assert_eq!(refused(answer), "closed");
    assert_eq!(written, "Name: \n");
    let mut written = Vec::new();
    let mut prompt = Prompt::new(&b""[..], &mut written).secrets_piped();
    assert_eq!(refused(prompt.secret("Token")), "closed");
}

#[test]
fn an_answer_too_long_is_refused_and_read_past() {
    let most = "a".repeat(MOST_ANSWER);
    let (answer, _) = asked(&format!("{most}\r\n"), |prompt| prompt.ask("Name"));
    assert_eq!(answer.unwrap(), most);
    // One byte over, its end within what one read takes.
    let over = format!("{most}b\nnext\n");
    let (answers, _) = asked(&over, |prompt| (prompt.ask("Name"), prompt.ask("Name")));
    assert_eq!(refused(answers.0), "too_long");
    assert_eq!(answers.1.unwrap(), "next");
    // Far over, its rest read past to its end.
    let far = format!("{}\nnext\n", most.repeat(3));
    let (answers, _) = asked(&far, |prompt| (prompt.ask("Name"), prompt.ask("Name")));
    assert_eq!(refused(answers.0), "too_long");
    assert_eq!(answers.1.unwrap(), "next");
    // A line that runs on to the input's end leaves nothing to read.
    let (answers, _) = asked(&most.repeat(2), |prompt| {
        (prompt.ask("Name"), prompt.ask("Name"))
    });
    assert_eq!(refused(answers.0), "too_long");
    assert_eq!(refused(answers.1), "closed");
}

#[test]
fn an_answer_that_is_no_text_is_refused() {
    let mut written = Vec::new();
    let mut prompt = Prompt::new(&b"\xff\xfe\n"[..], &mut written);
    assert_eq!(refused(prompt.ask("Name")), "not_text");
}

/// An output that takes nothing.
struct Broken;

impl Write for Broken {
    fn write(&mut self, _bytes: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_question_that_cannot_be_written_fails_with_why() {
    let mut prompt = Prompt::new(&b"notes\n"[..], Broken);
    let failed = prompt.ask("Name").unwrap_err();
    assert_eq!(failed.kind(), "failed");
    assert!(
        failed
            .to_string()
            .starts_with("the question could not be asked: ")
    );
    let cause = failed
        .source()
        .unwrap()
        .downcast_ref::<io::Error>()
        .unwrap();
    assert_eq!(cause.kind(), io::ErrorKind::BrokenPipe);
}

#[test]
fn each_refusal_says_what_it_is_and_has_no_cause_of_its_own() {
    let said = [
        (
            PromptError::Closed,
            "closed",
            "the input ended before the question was answered",
        ),
        (
            PromptError::TooLong,
            "too_long",
            "the answer is longer than 4096 bytes",
        ),
        (PromptError::NotText, "not_text", "the answer is not UTF-8"),
        (
            PromptError::Wrong,
            "wrong",
            "the question was not answered with what it takes",
        ),
        (
            PromptError::NoChoices,
            "no_choices",
            "there is nothing to choose from",
        ),
        (
            PromptError::NoTerminal,
            "no_terminal",
            "a secret is typed at a terminal, and the standard input is none",
        ),
        (
            PromptError::Echoing,
            "echoing",
            "the terminal's echo could not be turned off, so the secret was not asked",
        ),
    ];
    for (error, kind, text) in said {
        assert_eq!(error.kind(), kind);
        assert_eq!(error.to_string(), text);
        assert!(error.source().is_none());
    }
}

#[test]
fn a_prompt_shows_whether_it_is_at_a_terminal_and_nothing_it_holds() {
    let prompt = Prompt::new(&b"hunter2\n"[..], Vec::new());
    assert!(!prompt.is_terminal());
    assert_eq!(
        format!("{prompt:?}"),
        "Prompt { terminal: false, secrets_piped: false, .. }"
    );
    let prompt = prompt.secrets_piped();
    assert_eq!(
        format!("{prompt:?}"),
        "Prompt { terminal: false, secrets_piped: true, .. }"
    );
}

#[test]
fn the_standard_prompt_is_at_a_terminal_where_its_input_is_one() {
    use std::io::IsTerminal as _;
    let prompt = Prompt::standard();
    assert_eq!(prompt.is_terminal(), std::io::stdin().is_terminal());
    assert_eq!(
        format!("{prompt:?}"),
        format!(
            "Prompt {{ terminal: {}, secrets_piped: false, .. }}",
            prompt.is_terminal()
        )
    );
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod terminal {
    use std::io::BufReader;

    use crate::echo::tests::{Typed, echoes, pty, terminal};
    use crate::prompt::Prompt;

    /// How often a test looks for the echo to be off before it types: long
    /// enough for any machine, and short of a test that never ends.
    const LOOKS: usize = 1_000_000;

    #[test]
    fn a_secret_at_a_terminal_is_typed_with_its_echo_off_and_set_back_after() {
        let (typed, read) = pty();
        let mut written = Vec::new();
        let mut prompt = Prompt {
            input: BufReader::new(Typed(read)),
            output: &mut written,
            terminal: Some(terminal(read)),
            piped: false,
        };
        assert!(prompt.is_terminal());
        let typing = std::thread::Builder::new()
            .spawn(move || {
                let hidden = (0..LOOKS).any(|_| !echoes(read));
                rustix::io::write(&typed, b"hunter2\n").unwrap();
                (hidden, typed)
            })
            .unwrap();
        let token = prompt.secret("Token").unwrap();
        let (hidden, _typed) = typing.join().unwrap();
        assert!(hidden, "the echo was on while the secret was typed");
        assert!(echoes(read));
        assert_eq!(token.expose(), "hunter2");
        drop(prompt);
        // Nothing of the secret was shown, so its line is ended for it.
        assert_eq!(written, b"Token: \n");
    }

    #[test]
    fn a_question_at_a_terminal_leaves_its_line_to_the_terminal() {
        let (typed, read) = pty();
        let mut written = Vec::new();
        let mut prompt = Prompt {
            input: BufReader::new(Typed(read)),
            output: &mut written,
            terminal: Some(terminal(read)),
            piped: false,
        };
        rustix::io::write(&typed, b"notes\n").unwrap();
        assert_eq!(prompt.ask("Name").unwrap(), "notes");
        assert!(echoes(read));
        drop(prompt);
        assert_eq!(written, b"Name: ");
    }
}
