//! The command itself, run as a program: its arguments, its environment,
//! its streams and its exit code are the process's own, which no test of
//! the library reaches. Nothing here asks a service.

#![cfg(feature = "problem")]

#[cfg(test)]
mod command {
    use std::io;
    use std::process::Output;

    use lunarlight_testkit::Program;

    /// The command run with `arguments`, `input` on its standard input, and
    /// a variable, `LET_ME_IN`.
    fn ran(arguments: &[&str], input: &str) -> io::Result<Output> {
        Program::new(env!("CARGO_BIN_EXE_lunarlight-ask"))
            .arguments(arguments)
            .variable("LET_ME_IN", "\u{1}let-me-in")
            .ran(input)
    }

    fn text(bytes: Vec<u8>) -> String {
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn an_answer_is_on_the_standard_output_and_a_problem_on_the_standard_error() {
        let answered = ran(&["version", "bump", "-"], "Bump a from 1.0.0 to 2.0.0").unwrap();
        assert_eq!(answered.status.code(), Some(0));
        assert_eq!(text(answered.stderr), "");
        let answer = text(answered.stdout);
        assert!(answer.contains(r#""step":"major""#), "{answer}");
        assert!(answer.ends_with("}\n"), "{answer}");

        let refused = ran(&["version", "read", "semver", "1"], "").unwrap();
        assert_eq!(refused.status.code(), Some(2));
        assert_eq!(text(refused.stdout), "");
        let problem = text(refused.stderr);
        assert!(problem.contains(r#""code":"ASK_USAGE""#), "{problem}");
    }

    /// The variable holds what no header carries, so it is refused before
    /// anything is sent, and that says it was read.
    #[test]
    fn a_credential_is_read_from_the_environment_of_the_process() {
        let question = ["forge", "releases", "github", "acme/app", "--token-env"];
        let refused = ran(&[&question[..], &["LET_ME_IN"][..]].concat(), "").unwrap();
        let problem = text(refused.stderr);
        assert!(problem.contains(r#""kind":"bad_token""#), "{problem}");
        assert_eq!(refused.status.code(), Some(2));
    }
}
