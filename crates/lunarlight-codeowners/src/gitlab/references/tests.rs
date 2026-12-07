use super::*;

fn written(text: &str) -> Vec<(&'static str, String)> {
    owners(text)
        .into_iter()
        .map(|owner| (owner.kind(), owner.to_string()))
        .collect()
}

fn named(text: &str) -> Vec<String> {
    let characters: Vec<char> = text.chars().collect();
    names(&characters)
}

fn emailed(text: &str) -> Vec<String> {
    let characters: Vec<char> = text.chars().collect();
    emails(&characters)
}

fn roled(text: &str) -> Vec<String> {
    let characters: Vec<char> = text.chars().collect();
    roles(&characters)
}

#[test]
fn names_roles_then_emails_each_once() {
    assert_eq!(
        written("@b a@x.y @@developer @a/b @b me@x.y @a"),
        [
            ("name", "@b".to_owned()),
            ("group", "@a/b".to_owned()),
            ("name", "@a".to_owned()),
            ("role", "@@developer".to_owned()),
            ("email", "a@x.y".to_owned()),
            ("email", "me@x.y".to_owned()),
        ]
    );
    assert_eq!(written(""), []);
    assert_eq!(written("plain # words"), []);
}

#[test]
fn a_name_is_the_longest_path_gitlab_reads_after_an_at() {
    for (text, expected) in [
        ("@user", vec!["user"]),
        ("@user.", vec!["user"]),
        ("@user-", vec!["user-"]),
        ("@.user", vec![".user"]),
        ("@-user", vec![]),
        ("@a", vec!["a"]),
        ("@.", vec![]),
        ("@_", vec!["_"]),
        ("@a.git", vec!["a.gi"]),
        ("@a.atom", vec!["a.ato"]),
        ("@g/s/t", vec!["g/s/t"]),
        ("@g/", vec!["g"]),
        ("@g/-", vec!["g"]),
        ("@g./s", vec!["g"]),
        ("@a.git/b", vec!["a.gi"]),
        ("x@user", vec![]),
        ("@@user", vec![]),
        ("_@user", vec![]),
        ("(@user)", vec!["user"]),
        ("a,@b,@c", vec!["b", "c"]),
        ("@a@b", vec!["a"]),
        ("@é", vec![]),
        ("@aé", vec!["a"]),
    ] {
        assert_eq!(named(text), expected, "{text}");
    }
    let parts = vec!["p"; 22].join("/");
    assert_eq!(named(&format!("@{parts}")), [vec!["p"; 21].join("/")]);
    let long = "a".repeat(300);
    assert_eq!(named(&format!("@{long}")), ["a".repeat(256)]);
    assert_eq!(named(&format!("@{long}/b")), ["a".repeat(256)]);
}

#[test]
fn a_role_is_developer_maintainer_or_owner_in_any_case_and_ends_at_a_space() {
    for (text, expected) in [
        ("@@developer", vec!["developer"]),
        ("@@Maintainers", vec!["Maintainers"]),
        ("@@OWNER @@owners", vec!["OWNER", "owners"]),
        ("@@developerss", vec![]),
        ("@@developerx", vec![]),
        ("@@reporter", vec![]),
        ("x@@owner", vec![]),
        ("@@@owner", vec![]),
        ("@@owner\t@@developer", vec!["owner", "developer"]),
        ("@@owne", vec![]),
    ] {
        assert_eq!(roled(text), expected, "{text}");
    }
}

#[test]
fn an_email_is_found_anywhere_as_gitlab_finds_one() {
    for (text, expected) in [
        ("a@b.c", vec!["a@b.c"]),
        ("a@b.c.", vec!["a@b.c"]),
        ("<a@b.c>", vec!["<a@b.c"]),
        ("x,@y", vec!["x,@y"]),
        ("a@b@c", vec!["a@b"]),
        ("@a", vec![]),
        ("a@", vec![]),
        ("a@.", vec![]),
        ("a@b c@d", vec!["a@b", "c@d"]),
    ] {
        assert_eq!(emailed(text), expected, "{text}");
    }
    let local = "x".repeat(150);
    assert_eq!(
        emailed(&format!("{local}@d")),
        [format!("{}@d", "x".repeat(100))]
    );
    let domain = "d".repeat(300);
    assert_eq!(
        emailed(&format!("a@{domain}")),
        [format!("a@{}", "d".repeat(255))]
    );
}
