//! `lunarlight-check messages`.

use crate::project::{Answer, Project};

const SETTINGS: &str =
    "prefix = \"acme\"\n\n[[written]]\nlanguage = \"rust\"\nfile = \"src/messages.rs\"\n";
const ENGLISH: &str = "[closed]\nnote = \"On the door.\"\nmessage = \"it is closed\"\n";
const DUTCH: &str = "[closed]\nmessage = \"het is gesloten\"\nstate = \"reviewed\"\nsource = \"858ab065acb4faaf\"\n";

/// A project with one catalog, in Dutch as `dutch`, and its code written.
fn project(name: &str, dutch: &str) -> Project {
    let project = Project::new(name);
    project.write("shop/messages/catalog.toml", SETTINGS);
    project.write("shop/messages/en.toml", ENGLISH);
    project.write("shop/messages/nl.toml", dutch);
    project.write("shop/src/messages.rs", "");
    let written = project.run(&["messages", "--write"], &[]);
    assert_eq!(written.code, 0, "{}", written.out);
    project
}

/// Holds `answer` to its code, and to what it says.
fn says(answer: &Answer, code: u8, said: &[&str]) {
    assert_eq!(
        (answer.code, answer.err.as_str()),
        (code, ""),
        "{}",
        answer.out
    );
    for one in said {
        assert!(answer.out.contains(one), "{one}: {}", answer.out);
    }
}

#[test]
fn a_catalog_that_holds_is_found_and_its_code_is_written() {
    let project = project("messages-held", DUTCH);
    let code = project.read("shop/src/messages.rs");
    assert!(code.contains("pub(crate) const fn closed() -> Message<'static> {"));
    let answer = project.run(&["messages"], &[]);
    says(
        &answer,
        0,
        &["shop/messages", "every message holds in every language"],
    );
}

#[test]
fn code_that_says_something_else_fails_by_its_file() {
    let project = project("messages-code", DUTCH);
    project.write("shop/src/messages.rs", "// edited by hand\n");
    let answer = project.run(&["messages"], &[]);
    let broken = "the code beside the catalog is not what its messages are written as";
    says(&answer, 1, &[broken, "src/messages.rs"]);
    assert_eq!(project.read("shop/src/messages.rs"), "// edited by hand\n");
}

#[test]
fn a_fault_fails_and_names_each_place() {
    let fault = DUTCH.replace("gesloten", "{$when}");
    let project = Project::new("messages-fault");
    project.write("shop/messages/catalog.toml", SETTINGS);
    project.write("shop/messages/en.toml", ENGLISH);
    project.write("shop/messages/nl.toml", &fault);
    let answer = project.run(&["messages", "--write"], &[]);
    let place = "nl.toml: acme.closed: unknown argument \"when\"";
    says(
        &answer,
        1,
        &["1 place of what the catalog says is wrong", place],
    );
}

#[test]
fn several_faults_are_counted_in_the_language_asked_for() {
    let project = Project::new("messages-faults");
    project.write("shop/messages/catalog.toml", SETTINGS);
    project.write("shop/messages/en.toml", ENGLISH);
    let faults = DUTCH.replace("gesloten", "{$when} {$who}");
    project.write("shop/messages/nl.toml", &faults);
    for (language, counted) in [
        ("en", "2 places of what the catalog says is wrong"),
        ("nl", "2 plaatsen in de catalogus kloppen niet"),
    ] {
        let answer = project.run(&["messages", "--language", language], &[]);
        let places =
            ["when", "who"].map(|one| format!("nl.toml: acme.closed: unknown argument \"{one}\""));
        says(&answer, 1, &[counted, &places[0], &places[1]]);
    }
}

#[test]
fn a_message_longer_in_a_language_than_its_most_fails() {
    let english = ENGLISH.replace(
        "message = \"it is closed\"\n",
        "message = \"it is closed\"\nmost = 14\n",
    );
    let project = Project::new("messages-most");
    project.write("shop/messages/catalog.toml", SETTINGS);
    project.write("shop/messages/en.toml", &english);
    project.write("shop/messages/nl.toml", DUTCH);
    let answer = project.run(&["messages", "--write"], &[]);
    let place = "nl.toml: acme.closed: it is 15 characters at its longest, and at most 14";
    says(
        &answer,
        1,
        &["1 place of what the catalog says is wrong", place],
    );
}

#[test]
fn what_is_left_to_a_translator_warns_and_fails_where_that_is_asked() {
    let dutch = DUTCH.replace("reviewed", "draft").replace("858a", "0000");
    let project = project("messages-left", &dutch);
    let answer = project.run(&["messages"], &[]);
    let draft = "nl.toml: acme.closed: no reader of the language has approved it";
    says(&answer, 0, &["2 places left to a translator", draft]);
    let answer = project.run(&["messages", "--strict"], &[]);
    says(&answer, 1, &["2 places left to a translator", draft]);
}

#[test]
fn a_directory_that_is_named_is_the_one_checked() {
    let project = project("messages-named", DUTCH);
    project.write("other/words/en.toml", ENGLISH);
    let answer = project.run(&["messages", "--", "other/words/"], &[]);
    let lacking = "catalog.toml: the catalog has no such file";
    says(
        &answer,
        1,
        &["other/words", "the catalog cannot be read", lacking],
    );
    assert!(!answer.out.contains("shop/messages"), "{}", answer.out);
}

#[test]
fn a_file_that_cannot_be_read_fails_its_catalog() {
    let project = project("messages-gone", DUTCH);
    project.commit("a catalog");
    std::fs::remove_file(project.root.join("shop/messages/nl.toml")).unwrap();
    let answer = project.run(&["messages"], &[]);
    says(&answer, 1, &["the catalog cannot be read", "nl.toml: "]);
}

/// The check shows a project its own catalog, so the key that is wrong is
/// named.
#[test]
fn a_catalog_that_cannot_be_read_names_the_key() {
    let project = project("messages-key", DUTCH);
    project.write("shop/messages/nl.toml", &format!("{DUTCH}stat = 1\n"));
    let answer = project.run(&["messages"], &[]);
    says(
        &answer,
        1,
        &[
            "the catalog cannot be read",
            "nl.toml:5: closed.stat: nothing reads this key here",
        ],
    );
}

#[test]
fn code_that_cannot_be_written_fails() {
    let project = Project::new("messages-unwritten");
    let settings = SETTINGS.replace("src/messages.rs", "gone/messages.rs");
    project.write("shop/messages/catalog.toml", &settings);
    project.write("shop/messages/en.toml", ENGLISH);
    let answer = project.run(&["messages", "--write"], &[]);
    let broken = "the code of the messages cannot be written";
    says(&answer, 1, &[broken, "gone/messages.rs: "]);
}

#[test]
fn a_project_with_no_catalog_has_nothing_to_check() {
    let project = Project::new("messages-none");
    // A table of another tool's, beside no catalog.toml.
    project.write("web/messages/en.toml", ENGLISH);
    let answer = project.run(&["messages"], &[]);
    says(
        &answer,
        0,
        &["git knows no messages/catalog.toml in the project"],
    );
}

#[test]
fn without_git_no_catalog_is_known() {
    let project = Project::new("messages-no-git");
    let bin = project.root.join(".bin").display().to_string();
    let answer = project.run_on(&bin, &["messages"], &[]);
    says(&answer, 1, &["git is on no directory of the PATH"]);
    project.tool("git", "echo 'not a repository' >&2; exit 128");
    let answer = project.run(&["messages"], &[]);
    let unlisted = "git cannot list the project's catalogs";
    says(&answer, 1, &[unlisted, "not a repository"]);
}

/// The project is where the check is run, where git does not say its top.
#[test]
fn a_project_git_names_no_top_of_is_the_directory_the_check_runs_in() {
    let project = project("messages-no-top", DUTCH);
    let files = "shop/messages/catalog.toml\\0shop/messages/en.toml\\0shop/messages/nl.toml\\0";
    let known = format!("[ \"$1\" = ls-files ] || exit 128; printf '{files}'");
    project.tool("git", &known);
    let answer = project.run(&["messages"], &[]);
    let held = "every message holds in every language";
    says(&answer, 0, &["shop/messages", held]);
}

/// A project whose catalog has its code written to `file`.
fn aimed(name: &str, file: &str) -> Project {
    let project = Project::new(name);
    let settings = SETTINGS.replace("src/messages.rs", file);
    project.write("shop/messages/catalog.toml", &settings);
    project.write("shop/messages/en.toml", ENGLISH);
    project
}

const OUTSIDE: &str = "the catalog names a file of code that is not the project's";

#[test]
fn no_file_outside_the_project_is_written() {
    let project = aimed("messages-outside", "../../messages-outside.rs");
    let beside = project.root.with_file_name("messages-outside.rs");
    let _ = std::fs::remove_file(&beside);
    let answer = project.run(&["messages", "--write"], &[]);
    says(&answer, 1, &[OUTSIDE, "../../messages-outside.rs"]);
    assert!(!beside.exists());
    // An absolute path is one from nowhere in the project.
    let project = aimed("messages-absolute", &beside.display().to_string());
    says(&project.run(&["messages", "--write"], &[]), 1, &[OUTSIDE]);
    assert!(!beside.exists());
    let project = aimed("messages-root", "/");
    says(&project.run(&["messages", "--write"], &[]), 1, &[OUTSIDE]);
}

/// Code goes to another package of the same repository.
#[test]
fn a_file_beside_the_crate_is_the_project_s() {
    let project = aimed("messages-beside", "../web/messages.rs");
    project.write("web/messages.rs", "");
    says(&project.run(&["messages", "--write"], &[]), 0, &[]);
    assert!(project.read("web/messages.rs").contains("fn closed()"));
}

#[test]
fn nothing_is_written_through_a_link() {
    let project = aimed("messages-link", "src/messages.rs");
    let beside = project.root.with_file_name("messages-linked");
    let _ = std::fs::remove_dir_all(&beside);
    std::fs::create_dir_all(&beside).unwrap();
    std::os::unix::fs::symlink(&beside, project.root.join("shop/src")).unwrap();
    says(&project.run(&["messages", "--write"], &[]), 1, &[OUTSIDE]);
    assert!(!beside.join("messages.rs").exists());
    std::fs::remove_file(project.root.join("shop/src")).unwrap();
    project.write("shop/src/other.rs", "");
    let link = project.root.join("shop/src/messages.rs");
    std::os::unix::fs::symlink(beside.join("messages.rs"), link).unwrap();
    says(&project.run(&["messages", "--write"], &[]), 1, &[OUTSIDE]);
    assert!(!beside.join("messages.rs").exists());
}

#[test]
fn a_file_somebody_wrote_is_not_written_over() {
    let project = aimed("messages-theirs", "src/lib.rs");
    project.write("shop/src/lib.rs", "// mine\n");
    let answer = project.run(&["messages", "--write"], &[]);
    let theirs = "a file the code of the messages goes to was not written from a catalog";
    says(&answer, 1, &[theirs, "src/lib.rs"]);
    assert_eq!(project.read("shop/src/lib.rs"), "// mine\n");
}

/// One that was written, and edited since, is written again.
#[test]
fn code_that_was_edited_is_written_again() {
    let project = project("messages-again", DUTCH);
    let code = project.read("shop/src/messages.rs");
    project.write("shop/src/messages.rs", &code.replace("closed", "open"));
    says(&project.run(&["messages", "--write"], &[]), 0, &[]);
    assert_eq!(project.read("shop/src/messages.rs"), code);
}

#[test]
fn a_directory_is_the_same_named_from_here() {
    let project = project("messages-here", DUTCH);
    let answer = project.run(&["messages", "--", "./shop/messages/"], &[]);
    says(&answer, 0, &["every message holds in every language"]);
}

#[test]
fn an_id_that_is_dropped_since_a_commit_fails_and_one_retired_does_not() {
    let project = project("messages-since", DUTCH);
    let first = project.commit("a catalog");
    let empty = project.git(&["rev-parse", "HEAD~1"]);
    let other = ENGLISH.replace("[closed]", "[shut]");
    project.write("shop/messages/en.toml", &other);
    project.write("shop/messages/nl.toml", "");
    project.run(&["messages", "--write"], &[]);
    let since = |commit: &str| project.run(&["messages", "--since", commit.trim()], &[]);
    let gone = "acme.closed: it was said before, and is neither a message nor retired";
    says(&since(&first), 1, &["an id the catalog had at", gone]);
    // The catalog was not there yet.
    says(&since(&empty), 0, &["shop/messages"]);
    let retired = "[retired.closed]\nsince = \"1\"\nsuccessor = \"shut\"\n";
    project.write(
        "shop/messages/catalog.toml",
        &format!("{SETTINGS}{retired}"),
    );
    says(&since(&first), 0, &["shop/messages"]);
}

#[test]
fn a_catalog_that_cannot_be_read_as_it_was_fails() {
    let project = project("messages-since-unread", DUTCH);
    project.write("shop/messages/en.toml", "[closed");
    let broken = project.commit("a broken catalog");
    project.write("shop/messages/en.toml", ENGLISH);
    let answer = project.run(&["messages", "--since", broken.trim()], &[]);
    says(
        &answer,
        1,
        &["the catalog cannot be read as it was at", "en.toml:1"],
    );
    project.write("shop/messages/en.toml", &format!("{ENGLISH}stat = 1\n"));
    let keyed = project.commit("a key nothing reads");
    project.write("shop/messages/en.toml", ENGLISH);
    let answer = project.run(&["messages", "--since", keyed.trim()], &[]);
    let named = "en.toml:4: closed.stat: nothing reads this key here";
    says(
        &answer,
        1,
        &["the catalog cannot be read as it was at", named],
    );
    let answer = project.run(&["messages", "--since", "no-such-tag"], &[]);
    let unanswered = "git cannot read the catalog as it was";
    says(&answer, 1, &[unanswered, "no-such-tag"]);
}

/// `ENGLISH` as long as `bytes`, the most a file of a catalog holds being a
/// mebibyte.
fn padded(bytes: usize) -> String {
    let mut text = format!("{ENGLISH}#");
    text.extend(std::iter::repeat_n('a', bytes.saturating_sub(text.len())));
    text
}

const LONGER: &str = "longer than 1048576 bytes";

#[test]
fn a_file_is_held_to_its_bound_before_it_is_read() {
    let project = project("messages-long", DUTCH);
    project.write("shop/messages/en.toml", &padded(1_048_576));
    says(&project.run(&["messages"], &[]), 0, &["shop/messages"]);
    // A character that ends past the bound is no fault of its own.
    project.write(
        "shop/messages/en.toml",
        &format!("{}\u{e9}", padded(1_048_576)),
    );
    let long = project.commit("a long catalog");
    let answer = project.run(&["messages"], &[]);
    says(
        &answer,
        1,
        &["the catalog cannot be read", "en.toml: ", LONGER],
    );
    project.write("shop/messages/en.toml", ENGLISH);
    let answer = project.run(&["messages", "--since", long.trim()], &[]);
    says(
        &answer,
        1,
        &["the catalog cannot be read as it was at", LONGER],
    );
}

#[test]
fn a_file_that_is_no_text_is_not_read() {
    let project = project("messages-bytes", DUTCH);
    std::fs::write(project.root.join("shop/messages/en.toml"), b"[a]\xff").unwrap();
    let answer = project.run(&["messages"], &[]);
    says(
        &answer,
        1,
        &["the catalog cannot be read", "en.toml: invalid utf-8"],
    );
}

/// `project` with a second catalog, of the door, whose settings end in
/// `apart` and which says the shop's English in Dutch as `dutch`.
fn door(project: &Project, apart: &str, dutch: &str) {
    beside(project, "door", apart, dutch);
}

/// `project` with one more catalog, in a directory and under a prefix of
/// `name`, whose settings end in `apart` and which says the shop's English in
/// Dutch as `dutch`.
fn beside(project: &Project, name: &str, apart: &str, dutch: &str) {
    let settings = SETTINGS.replace("acme", name);
    let messages = format!("{name}/messages");
    project.write(
        &format!("{messages}/catalog.toml"),
        &format!("{settings}{apart}"),
    );
    project.write(&format!("{messages}/en.toml"), ENGLISH);
    let translated = DUTCH.replace("het is gesloten", dutch);
    project.write(&format!("{messages}/nl.toml"), &translated);
    project.write(&format!("{name}/src/messages.rs"), "");
    let written = project.run(&["messages", "--write"], &[]);
    assert!(written.out.contains(&messages), "{}", written.out);
}

const TOGETHER: &str = "The catalogs together";

#[test]
fn one_english_said_two_ways_fails_by_each_place() {
    let project = project("messages-differ", DUTCH);
    door(&project, "", "het is dicht");
    let answer = project.run(&["messages"], &[]);
    let place = "nl.toml: acme.closed: door.closed says the same English";
    says(
        &answer,
        1,
        &[TOGETHER, "1 place of one English said two ways", place],
    );
    door(&project, "", "het is gesloten");
    let answer = project.run(&["messages"], &[]);
    let held = "each English text is said one way in each language";
    says(&answer, 0, &[TOGETHER, held]);
}

#[test]
fn several_places_said_otherwise_are_counted_in_the_language_asked_for() {
    let project = project("messages-differ-twice", DUTCH);
    door(&project, "", "het is dicht");
    beside(&project, "gate", "", "het is op slot");
    for (language, counted) in [
        ("en", "2 places of one English said two ways"),
        (
            "nl",
            "2 plaatsen waar hetzelfde Engels op twee manieren wordt gezegd",
        ),
    ] {
        let answer = project.run(&["messages", "--language", language], &[]);
        let places = ["acme", "gate"]
            .map(|one| format!("nl.toml: {one}.closed: door.closed says the same English"));
        says(&answer, 1, &[counted, &places[0], &places[1]]);
    }
}

#[test]
fn a_pair_kept_apart_holds_and_one_kept_apart_for_nothing_fails() {
    let project = project("messages-apart", DUTCH);
    let apart = "\n[apart.closed]\nfrom = \"acme.closed\"\nbecause = \"A door is shut.\"\n";
    door(&project, apart, "het is dicht");
    says(&project.run(&["messages"], &[]), 0, &[TOGETHER]);
    door(&project, apart, "het is gesloten");
    let answer = project.run(&["messages"], &[]);
    let needless =
        "catalog.toml: door.closed: acme.closed is said as this message is in every language";
    says(&answer, 1, &[TOGETHER, needless]);
}

#[test]
fn one_catalog_is_held_to_no_other() {
    let project = project("messages-alone", DUTCH);
    let answer = project.run(&["messages"], &[]);
    assert!(!answer.out.contains(TOGETHER), "{}", answer.out);
}
