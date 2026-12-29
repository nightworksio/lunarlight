//! Any text read as a git config file never stops the process, within the
//! default limits and a small one: a refusal names a kind, and a line but
//! where the file is too large; and what is read keeps its promises.
//!
//! Each setting has a key of ASCII letters in lower case, digits and `-`,
//! and a section in lower case, on a line of the text; `get` by its name
//! reaches a setting of that name, and `all` every one in order. A config
//! with each include put in its place holds its settings and those of the
//! file it puts there. A remote's URL, and any text read as one, reads to
//! a host in lower case and a path of two names or more with no empty one;
//! and a `.git` file's directory is a part of its text.

#![no_main]

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_gitconfig::{GitConfig, Limits, Remote, git_dir};

#[derive(Debug, Arbitrary)]
struct Input {
    text: String,
    small: u8,
}

fuzz_target!(|input: Input| {
    let small = Limits::new().bytes(usize::from(input.small));
    match GitConfig::read(&input.text, small) {
        Ok(_) => assert!(input.text.len() <= small.most_bytes()),
        Err(error) => {
            assert!(!error.kind().is_empty() && !error.to_string().is_empty());
            assert!(error.at() <= input.text.len() && error.line() >= 1);
        }
    }
    let lines = input.text.split('\n').count();
    let config = match GitConfig::read(&input.text, Limits::new()) {
        Ok(config) => config,
        Err(error) => {
            assert!(error.at() < input.text.len());
            assert!(error.line() >= 1 && error.line() <= lines);
            return;
        }
    };
    for entry in config.entries() {
        let key = entry.key();
        assert!(
            key.starts_with(|first: char| first.is_ascii_lowercase()),
            "{key:?}"
        );
        assert!(
            key.bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        );
        assert!(
            !entry
                .section()
                .bytes()
                .any(|byte| byte.is_ascii_uppercase())
        );
        assert!(entry.line() >= 1 && entry.line() <= lines);
        if entry.section().is_empty() {
            continue;
        }
        let name = match entry.subsection() {
            Some(subsection) => format!("{}.{subsection}.{key}", entry.section()),
            None => format!("{}.{key}", entry.section()),
        };
        let named = config.get(&name).expect("a setting reached by its name");
        assert_eq!(
            (named.section(), named.subsection(), named.key()),
            (entry.section(), entry.subsection(), key)
        );
        assert!(config.all(&name).any(|one| one == entry));
    }
    for remote in config.subsections("remote") {
        if let Some(url) = config.remote_url(remote) {
            held(&url);
        }
    }
    let includes = config.includes();
    let count = config.entries().len();
    let spliced = config.clone().with_includes(|_| Some(config.clone()));
    assert_eq!(spliced.entries().len(), count + count * includes.len());
    let _ = config.author();
    let _ = config.committer();
    held(&input.text);
    if let Some(dir) = git_dir(&input.text) {
        assert!(!dir.is_empty() && input.text.contains(dir));
    }
});

/// Every promise what `url` points at keeps.
fn held(url: &str) {
    let Some(remote) = Remote::read(url) else {
        return;
    };
    let host = remote.host();
    assert!(!host.is_empty() && !host.bytes().any(|byte| byte.is_ascii_uppercase()));
    let path = remote.path();
    assert!(path.split('/').count() >= 2 && path.split('/').all(|name| !name.is_empty()));
    assert_eq!(remote.to_string(), format!("{host}/{path}"));
}
