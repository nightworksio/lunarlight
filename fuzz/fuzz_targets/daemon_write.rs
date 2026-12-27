//! Any program's definition written for each manager never stops the
//! process, and what it was made from is all it says.
//!
//! A unit's command line, read as systemd reads one, is the program and its
//! arguments again, and no value begins a line of its own: a unit has as
//! many lines as what was asked for has. A property list and a task are
//! read as XML and carry the owner's mark. A unit written twice is the same
//! bytes.
//!
//! Any bytes read as what a manager said never stop it either.

#![no_main]

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_daemon::{Daemon, Name, Restart, Scope, launchd, systemd, task};
use lunarlight_xml::{Options, parse};

#[derive(Debug, Arbitrary)]
struct Input {
    program: String,
    description: Option<String>,
    arguments: Vec<String>,
    value: Option<String>,
    directory: Option<String>,
    account: Option<String>,
    output: Option<String>,
    person: String,
    restart: u8,
    machine: bool,
    said: Vec<u8>,
}

impl Input {
    /// The program below `root`, so that most are absolute.
    fn daemon(&self, root: &str) -> Daemon {
        let restart = [Restart::OnFailure, Restart::Always, Restart::Never];
        let mut daemon = Daemon::new(
            Name::new("acme").unwrap(),
            format!("{root}{}", self.program),
        )
        .arguments(&self.arguments)
        .restart(restart[usize::from(self.restart) % restart.len()]);
        if let Some(description) = &self.description {
            daemon = daemon.described(description);
        }
        if let Some(value) = &self.value {
            daemon = daemon.variable("VALUE", value);
        }
        if let Some(directory) = &self.directory {
            daemon = daemon.directory(format!("{root}{directory}"));
        }
        if let Some(account) = &self.account {
            daemon = daemon.account(account);
        }
        if let Some(output) = &self.output {
            daemon = daemon.output(format!("{root}{output}"));
        }
        daemon
    }
}

/// The words of a command line, as systemd reads quoted ones: the escapes
/// first, then its specifiers, and then, in each but the first, variables.
fn words(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut characters = line.chars();
    while let Some(open) = characters.next() {
        assert_eq!(open, '"', "{line}");
        let mut word = String::new();
        loop {
            match characters.next().unwrap() {
                '"' => break,
                '\\' => match characters.next().unwrap() {
                    'x' => {
                        let digits: String = characters.by_ref().take(2).collect();
                        word.push(char::from(u8::from_str_radix(&digits, 16).unwrap()));
                    }
                    kept => word.push(kept),
                },
                other => word.push(other),
            }
        }
        let word = halved(&word, '%');
        words.push(if words.is_empty() {
            word
        } else {
            halved(&word, '$')
        });
        assert!(matches!(characters.next(), None | Some(' ')), "{line}");
    }
    words
}

/// `word` with each two `sign`s read as one, and none alone.
fn halved(word: &str, sign: char) -> String {
    let twice = String::from_iter([sign, sign]);
    assert!(!word.replace(&twice, "").contains(sign), "{word}");
    word.replace(&twice, &sign.to_string())
}

fuzz_target!(|input: Input| {
    let owner = Name::new("owner").unwrap();
    let scope = if input.machine {
        Scope::Machine
    } else {
        Scope::User
    };

    let daemon = input.daemon("/");
    let expected: Vec<String> = std::iter::once(format!("/{}", input.program))
        .chain(input.arguments.iter().cloned())
        .collect();
    let unit = systemd::unit(&daemon, &owner, scope);
    assert_eq!(unit, systemd::unit(&daemon, &owner, scope));
    if let Ok(unit) = unit {
        let command = unit
            .lines()
            .find_map(|line| line.strip_prefix("ExecStart="));
        assert_eq!(words(command.unwrap()), expected);
        let asked = usize::from(input.value.is_some())
            + usize::from(input.directory.is_some())
            + usize::from(input.account.is_some())
            + 2 * usize::from(input.output.is_some());
        assert_eq!(unit.split('\n').count(), 13 + asked, "{unit}");
    }

    if let Ok(list) = launchd::property_list(&daemon, &owner, scope) {
        assert!(list.starts_with("<!-- Written by owner; sha256 "));
        let end = list.find("\n<plist ").unwrap();
        assert!(parse(&list[end + 1..], Options::new(16)).is_ok(), "{list}");
    }

    let whom = if input.machine {
        task::For::Machine
    } else {
        task::For::Person(&input.person)
    };
    if let Ok(xml) = task::task(&input.daemon("C:\\"), &owner, whom) {
        assert!(task::owned(xml.as_bytes(), &owner).is_some_and(|digest| digest.len() == 64));
        assert_eq!(
            task::owned(xml.as_bytes(), &Name::new("other").unwrap()),
            None
        );
        assert!(parse(&xml, Options::new(16)).is_ok(), "{xml}");
    }

    let said = String::from_utf8_lossy(&input.said);
    let _ = systemd::shown(&said);
    let _ = launchd::printed(&said);
    let _ = task::queried(&input.said);
    let _ = task::owned(&input.said, &owner);
});
