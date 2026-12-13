use super::*;

fn read(url: &str) -> Option<(String, String)> {
    Remote::read(url).map(|remote| (remote.host().to_owned(), remote.path().to_owned()))
}

fn at(host: &str, path: &str) -> (String, String) {
    (host.to_owned(), path.to_owned())
}

#[test]
fn every_url_shape_git_takes_names_its_host_and_path() {
    for url in [
        "https://github.com/owner/app.git",
        "https://user@GitHub.com:443/owner/app/",
        "https://user:token@github.com/owner/app",
        "ssh://git@github.com:22/owner/app.git",
        "git@github.com:owner/app.git",
        "github.com:owner/app",
        "git://github.com/owner/app",
    ] {
        assert_eq!(read(url), Some(at("github.com", "owner/app")), "{url}");
    }
    assert_eq!(
        read("https://gitlab.example/group/sub/app.git"),
        Some(at("gitlab.example", "group/sub/app"))
    );
    assert_eq!(
        read("ssh://git@[::1]:22/owner/app"),
        Some(at("[::1]", "owner/app"))
    );
    assert_eq!(
        read("https://[2001:DB8::1]/owner/app"),
        Some(at("[2001:db8::1]", "owner/app"))
    );
}

#[test]
fn a_url_naming_no_repository_is_not_read() {
    for url in [
        "https://github.com/owner",
        "https://github.com//app",
        "https://github.com/owner//app",
        "https://github.com",
        "/srv/git/app.git",
        "../app",
        "file:///srv/git/app.git",
        "https://@/owner/app",
        "https://:443/owner/app",
        "ssh://[::1/owner/app",
        "./dir:owner/app",
        "",
    ] {
        assert_eq!(read(url), None, "{url}");
    }
}

#[test]
fn a_remote_shows_its_host_and_path_and_no_credential() {
    let remote = Remote::read("https://user:hunter2@github.com/owner/app.git").unwrap();
    assert_eq!(remote.to_string(), "github.com/owner/app");
    let printed = format!("{remote:?}");
    assert!(
        !printed.contains("hunter2") && !printed.contains("user"),
        "{printed}"
    );
}

#[test]
fn a_git_file_names_the_directory_it_stands_for() {
    assert_eq!(
        git_dir("gitdir: ../.git/worktrees/x\n"),
        Some("../.git/worktrees/x")
    );
    assert_eq!(git_dir("gitdir: /a b\r\n\n"), Some("/a b"));
    assert_eq!(git_dir("gitdir: x"), Some("x"));
    assert_eq!(git_dir("gitdir: \n"), None);
    assert_eq!(git_dir("gitdir:x\n"), None);
    assert_eq!(git_dir("GITDIR: x\n"), None);
    assert_eq!(git_dir(" gitdir: x\n"), None);
}
