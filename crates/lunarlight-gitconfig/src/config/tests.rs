use super::*;

fn config(text: &str) -> GitConfig {
    GitConfig::read(text, Limits::new()).unwrap()
}

const CHECKOUT: &str = "# kept by hand\n\n[core]\n\tbare = false\n[remote \"upstream\"]\n\turl = https://github.com/up/app\n[branch \"main\"]\n\tremote = origin\n\turl = x\n[remote \"origin\"]\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n\turl = git@codeberg.org:me/app.git\n\turl = https://github.com/me/app\n\tfetch = +refs/tags/*:refs/tags/*\n";

#[test]
fn a_setting_is_reached_by_the_name_git_writes() {
    let config = config(CHECKOUT);
    let value = |name: &str| config.get(name).and_then(Entry::value);
    assert_eq!(value("core.bare"), Some("false"));
    assert_eq!(value("CORE.Bare"), Some("false"));
    assert_eq!(
        value("remote.upstream.url"),
        Some("https://github.com/up/app")
    );
    assert_eq!(
        value("remote.Upstream.url"),
        None,
        "a subsection is read in its case"
    );
    assert_eq!(
        value("remote.origin.url"),
        Some("https://github.com/me/app"),
        "the last is read"
    );
    assert_eq!(value("core"), None);
    assert_eq!(value("core.bare.x"), None);
    let fetches: Vec<Option<&str>> = config
        .all("remote.origin.fetch")
        .map(Entry::value)
        .collect();
    assert_eq!(
        fetches,
        [
            Some("+refs/heads/*:refs/remotes/origin/*"),
            Some("+refs/tags/*:refs/tags/*")
        ]
    );
    assert_eq!(config.all("nothing").count(), 0);
    let dotted = self::config("[a \"b.c\"]\nk = v\n");
    assert_eq!(dotted.get("a.b.c.k").and_then(Entry::value), Some("v"));
    assert_eq!(dotted.get("a.b.k"), None);
}

#[test]
fn an_entry_says_where_it_is_and_what_it_holds() {
    let config = config(CHECKOUT);
    let entry = config.get("remote.origin.url").unwrap();
    assert_eq!(
        (
            entry.section(),
            entry.subsection(),
            entry.key(),
            entry.line()
        ),
        ("remote", Some("origin"), "url", 13)
    );
    let bare = self::config("[s]\nflag\n");
    let flag = bare.get("s.flag").unwrap();
    assert_eq!((flag.value(), flag.subsection()), (None, None));
    assert_eq!(config.entries().len(), 8);
}

#[test]
fn nothing_prints_a_value() {
    let config = config("[remote \"origin\"]\n\turl = https://me:hunter2@host/a/b\n");
    let printed = format!("{config:?} {:?}", config.entries());
    assert!(!printed.contains("hunter2"), "{printed}");
    assert_eq!(format!("{config:?}"), "GitConfig { settings: 1, .. }");
    assert_eq!(
        format!("{:?}", config.entries()[0]),
        "Entry { section: \"remote\", subsection_bytes: Some(6), key: \"url\", value_bytes: Some(27), line: 2 }"
    );
    let bare = self::config("[s]\nk\n");
    let printed = format!("{:?}", bare.entries()[0]);
    assert!(printed.contains("subsection_bytes: None"), "{printed}");
    assert!(printed.contains("value_bytes: None"), "{printed}");
}

#[test]
fn nothing_prints_a_subsection_which_may_be_a_url_with_a_token() {
    let config = config("[url \"https://u:tok@h/\"]\n\tinsteadOf = https://h/\n");
    let entry = config.get("url.https://u:tok@h/.insteadof").unwrap();
    let printed = format!("{entry:?}");
    assert!(!printed.contains("tok"), "{printed}");
    assert!(printed.contains("subsection_bytes: Some(16)"), "{printed}");
}

#[test]
fn the_subsections_of_a_section_are_named_once_in_order() {
    let config = config(CHECKOUT);
    assert_eq!(config.subsections("remote"), ["upstream", "origin"]);
    assert_eq!(config.subsections("REMOTE"), ["upstream", "origin"]);
    assert_eq!(config.subsections("branch"), ["main"]);
    assert_eq!(config.subsections("core"), Vec::<&str>::new());
}

#[test]
fn includes_are_named_and_left_to_the_caller() {
    let config = config(
        "[include]\n\tpath = one\n\tpath\n[includeIf \"gitdir:~/work/\"]\n\tpath = two\n[includeif]\n\tpath = no\n[include \"x\"]\n\tpath = no\n[include]\n\tother = no\n",
    );
    assert_eq!(
        config.includes(),
        [
            Include {
                path: "one".to_owned(),
                condition: None
            },
            Include {
                path: "two".to_owned(),
                condition: Some("gitdir:~/work/".to_owned())
            },
        ]
    );
}

#[test]
fn an_included_file_stands_where_it_is_named() {
    let main = config(
        "[user]\n\tname = before\n[include]\n\tpath = one\n[user]\n\temail = after@x\n[include]\n\tpath = missing\n",
    );
    let mut asked = Vec::new();
    let read = main.with_includes(|include| {
        asked.push(include.path.clone());
        (include.path == "one").then(|| config("[user]\n\tname = included\n\temail = included@x\n"))
    });
    assert_eq!(asked, ["one", "missing"]);
    let author = read.author();
    assert_eq!(author.name.as_deref(), Some("included"));
    assert_eq!(author.email.as_deref(), Some("after@x"));
    let keys: Vec<(&str, usize)> = read
        .entries()
        .iter()
        .map(|entry| (entry.key(), entry.line()))
        .collect();
    assert_eq!(
        keys,
        [
            ("name", 2),
            ("path", 4),
            ("name", 2),
            ("email", 3),
            ("email", 6),
            ("path", 8)
        ]
    );
}

#[test]
fn a_remote_s_url_is_its_first_rewritten_by_the_longest_instead_of() {
    let config = config(CHECKOUT);
    assert_eq!(
        config.remote_url("origin").as_deref(),
        Some("git@codeberg.org:me/app.git")
    );
    assert_eq!(config.remote_url("Origin"), None);
    assert_eq!(config.remote_url("main"), None);
    let rewritten = self::config(
        "[url \"https://github.com/\"]\n\tinsteadOf = gh:\n[url \"ssh://git@github.com/mine/\"]\n\tinsteadOf = gh:me/\n[url \"x\"]\n\tinsteadOf = gh:\n\tinsteadOf\n[remote \"origin\"]\n\turl = gh:me/app\n[remote \"up\"]\n\turl = gh:up/app\n[remote \"none\"]\n\turl\n[remote \"far\"]\n\turl = https://far/a/b\n",
    );
    assert_eq!(
        rewritten.remote_url("origin").as_deref(),
        Some("ssh://git@github.com/mine/app")
    );
    assert_eq!(
        rewritten.remote_url("up").as_deref(),
        Some("https://github.com/up/app")
    );
    assert_eq!(rewritten.remote_url("none"), None);
    assert_eq!(
        rewritten.remote_url("far").as_deref(),
        Some("https://far/a/b")
    );
    let origin = rewritten.remote("origin").unwrap();
    assert_eq!((origin.host(), origin.path()), ("github.com", "mine/app"));
    assert_eq!(
        rewritten
            .remote("up")
            .map(|remote| remote.to_string())
            .as_deref(),
        Some("github.com/up/app")
    );
    assert_eq!(rewritten.remote("nothing"), None);
}

#[test]
fn who_commits_is_the_role_s_own_else_the_user_s() {
    let config = config(
        "[user]\n\tname = User\n\temail = user@x\n\temail\n[author]\n\tname = Author\n[committer]\n\temail = committer@x\n[user \"sub\"]\n\tname = no\n",
    );
    assert_eq!(
        config.author(),
        Identity {
            name: Some("Author".to_owned()),
            email: Some("user@x".to_owned())
        }
    );
    assert_eq!(
        config.committer(),
        Identity {
            name: Some("User".to_owned()),
            email: Some("committer@x".to_owned())
        }
    );
    assert_eq!(self::config("").author(), Identity::default());
    let later = self::config("[user]\nname = a\n[user]\nname = b\n");
    assert_eq!(later.committer().name.as_deref(), Some("b"));
}
