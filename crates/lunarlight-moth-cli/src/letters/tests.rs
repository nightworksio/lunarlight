use lunarlight_testkit::answered;

use super::*;

#[test]
fn a_program_whose_application_keeps_no_letters_is_offered_no_command_of_them() {
    assert!(command(None).is_none());
    assert!(command(Some(&Letters::new())).is_none());
}

/// What the `letters` command `args` name came to where nothing is kept,
/// read by a command line that offers `again` and `vacuum`.
fn unkept(args: &[&str]) -> Outcome {
    let line = Command::new("letters")
        .subcommand(Command::new("again"))
        .subcommand(Command::new("vacuum"));
    let args = std::iter::once("letters").chain(args.iter().copied());
    let matches = line.try_get_matches_from(args).unwrap();
    answered(chosen(None, matches, None)).unwrap()
}

#[test]
fn a_command_that_clap_read_and_the_program_does_not_offer_is_refused() {
    let none = unkept(&[]);
    assert_eq!(none.code(), 2);
    assert_eq!(none.err(), "the program has no command `letters`\n");
    let vacuum = unkept(&["vacuum"]);
    assert_eq!(vacuum.code(), 2);
    assert_eq!(
        vacuum.err(),
        "the program has no command `letters vacuum`\n"
    );
    let again = unkept(&["again"]);
    assert_eq!(again.code(), 1);
    // With no redactor, no line is said as it is.
    assert!(!again.err().contains("queue"), "{}", again.err());
}

#[test]
fn a_line_is_withheld_where_there_is_no_redactor() {
    assert_eq!(
        shown(None, "password: hunter2"),
        "a line is withheld, as no redactor could be built"
    );
}

#[test]
fn a_text_is_one_line_whatever_it_holds() {
    assert_eq!(on_one_line("a\nb\r\u{1b}[2Jc é"), "a b  [2Jc é");
}
