//! Whatever a CODEOWNERS file holds and whatever paths are asked about,
//! each forge's reading of it ends without stopping the process, within its
//! limits and within tight ones. A file is refused only for a bound it is
//! past; the lines it reads and the lines it skips are lines the file has,
//! in order, and never the same line; no rule names more owners than the
//! limit; only GitLab has sections, and the first is the one before any
//! heading; Forgejo reads nothing after the line that ends its reading; and
//! a path's owners are decided by rules the file has, in order, by one at
//! most on GitHub, while a path past its limit is refused.
//!
//! The file is the text before the first blank pair of lines, `\n\n\n`, and
//! each line after it a path.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_codeowners::{Codeowners, Error, Forge, Limits, Reason};

/// Limits small enough that a short input reaches each of them.
const TIGHT: Limits = Limits::new()
    .bytes(2048)
    .lines(24)
    .line_bytes(64)
    .owners(3)
    .path_bytes(32)
    .compiled_line(16 * 1024)
    .compiled(64 * 1024);

fuzz_target!(|text: &str| {
    let (file, paths) = text.split_once("\n\n\n").unwrap_or((text, ""));
    let lines = file.lines().count();
    for forge in Forge::ALL {
        assert_eq!(Forge::named(forge.name()), Some(forge));
        for limits in [Limits::new(), TIGHT] {
            let read = match Codeowners::with(forge, file, limits) {
                Ok(read) => read,
                Err(Error::TooLong { bytes, most }) => {
                    assert!(bytes > most && most == limits.most_bytes());
                    continue;
                }
                Err(Error::TooManyLines {
                    lines: counted,
                    most,
                }) => {
                    assert!(counted == lines && counted > most);
                    continue;
                }
                Err(Error::Compiled { most }) => {
                    assert_eq!(forge, Forge::Forgejo);
                    assert_eq!(most, limits.most_compiled());
                    continue;
                }
                Err(error) => panic!("a file is refused as {error}"),
            };
            assert_eq!(read.forge(), forge);
            let skipped = read.skipped();
            let rules = read.rules();
            assert!(
                skipped
                    .iter()
                    .all(|skipped| (1..=lines).contains(&skipped.line()))
            );
            assert!(
                skipped
                    .windows(2)
                    .all(|pair| pair[0].line() < pair[1].line())
            );
            assert!(rules.iter().all(|rule| (1..=lines).contains(&rule.line())));
            assert!(rules.windows(2).all(|pair| pair[0].line() < pair[1].line()));
            assert!(
                rules
                    .iter()
                    .all(|rule| skipped.iter().all(|skipped| skipped.line() != rule.line()))
            );
            assert!(
                rules
                    .iter()
                    .all(|rule| rule.owners().len() <= limits.most_owners())
            );
            if forge == Forge::GitLab {
                let sections = read.sections();
                assert_eq!(
                    sections.first().map(|section| section.name()),
                    Some("codeowners")
                );
                assert!(
                    rules
                        .iter()
                        .all(|rule| rule.section().is_some_and(|at| at < sections.len()))
                );
            } else {
                assert!(read.sections().is_empty());
                assert!(rules.iter().all(|rule| rule.section().is_none()));
            }
            if let Some(ended) = skipped
                .iter()
                .find(|skipped| matches!(skipped.reason(), Reason::EndsReading))
            {
                assert_eq!(forge, Forge::Forgejo);
                assert!(rules.iter().all(|rule| rule.line() < ended.line()));
                assert_eq!(
                    skipped.last().map(|skipped| skipped.line()),
                    Some(ended.line())
                );
            }
            for path in paths.lines() {
                match read.owners(path) {
                    Ok(ownership) => {
                        assert!(path.len() <= limits.most_path_bytes());
                        let deciding = ownership.rules();
                        assert!(
                            deciding
                                .iter()
                                .all(|rule| rules.iter().any(|read| std::ptr::eq(read, *rule)))
                        );
                        assert!(
                            deciding
                                .windows(2)
                                .all(|pair| pair[0].line() < pair[1].line())
                        );
                        if forge == Forge::GitHub {
                            assert!(deciding.len() <= 1);
                        }
                        let owners = ownership.owners();
                        assert!(owners.iter().all(|owner| {
                            deciding.iter().any(|rule| rule.owners().contains(owner))
                        }));
                    }
                    Err(Error::PathTooLong { bytes, most }) => {
                        assert!(
                            bytes == path.len() && bytes > most && most == limits.most_path_bytes()
                        );
                    }
                    Err(error) => panic!("a path is refused as {error}"),
                }
            }
        }
    }
});
