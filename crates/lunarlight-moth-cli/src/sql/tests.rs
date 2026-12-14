use lunarlight_testkit::answered;

use super::*;

#[test]
fn a_program_whose_application_keeps_no_list_is_offered_no_migrate_command() {
    assert!(command(None).is_none());
    assert!(command(Some(&Migrating::default())).is_none());
}

#[test]
fn a_migrate_command_that_clap_read_and_the_program_does_not_offer_is_refused() {
    let none = answered(chosen(None, ArgMatches::default(), None)).unwrap();
    assert_eq!(none.code(), 2);
    assert_eq!(none.err(), "the program has no command `migrate`\n");
    let kept = Migrating::default();
    let matches = Command::new("migrate")
        .subcommand(Command::new("repair"))
        .subcommand(Command::new("vacuum"))
        .try_get_matches_from(["migrate", "repair"])
        .unwrap();
    let unlisted = answered(chosen(Some(&kept), matches, None)).unwrap();
    assert_eq!(unlisted.code(), 2);
    assert_eq!(
        unlisted.err(),
        "the program has no command `migrate repair`\n"
    );
    let matches = Command::new("migrate")
        .subcommand(Command::new("vacuum"))
        .try_get_matches_from(["migrate", "vacuum"])
        .unwrap();
    let vacuumed = answered(chosen(Some(&kept), matches, None)).unwrap();
    assert_eq!(
        vacuumed.err(),
        "the program has no command `migrate vacuum`\n"
    );
}
