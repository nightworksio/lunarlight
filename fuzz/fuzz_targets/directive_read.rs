//! Any text read as a directive for any tool never stops the process, and
//! any comments resolved keep their promises: a directive's form is named
//! in its text after the tool, its rules and its reason have no blank at
//! either end, each reach is of a comment that holds a directive, in
//! order, and covers lines within the file, each rule it tells within its
//! span, and each rule of a region is ended by at most one enable, which
//! comes after it, as is a region of every rule, which alone is narrowed.

#![no_main]

use std::collections::BTreeSet;

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_directive::{Comment, Covers, Form, read, resolve};

#[derive(Debug, Arbitrary)]
struct Input {
    tool: String,
    comments: Vec<(String, u8, u8, bool)>,
    lines: u8,
}

fuzz_target!(|input: Input| {
    let lines = usize::from(input.lines);
    for (text, ..) in &input.comments {
        if let Some(directive) = read(text, &input.tool) {
            assert!(!input.tool.is_empty() && text.contains(input.tool.as_str()));
            for rule in &directive.rules {
                assert!(!rule.is_empty() && !rule.contains(',') && rule.trim() == rule);
            }
            if let Some(reason) = &directive.reason {
                assert!(!reason.is_empty() && reason.trim() == reason);
            }
        }
    }
    // The comments of a file come in the order of their lines.
    let mut line = 1;
    let mut comments = Vec::new();
    for (text, apart, more, trailing) in &input.comments {
        let first = line + usize::from(*apart % 3);
        line = first + usize::from(*more % 3);
        comments.push(Comment {
            text,
            first,
            last: line,
            trailing: *trailing,
        });
    }
    let reaches = resolve(&input.tool, comments, lines);
    let mut ended = BTreeSet::new();
    let mut last = None;
    for (index, reach) in reaches.iter().enumerate() {
        assert!(last < Some(reach.comment));
        last = Some(reach.comment);
        let (text, ..) = &input.comments[reach.comment];
        assert_eq!(read(text, &input.tool).as_ref(), Some(&reach.directive));
        match &reach.covers {
            Covers::Lines { first, last, rules } => {
                assert!(1 <= *first && first <= last);
                assert!(*last <= lines || reach.directive.form != Form::IgnoreNextLine);
                for (_, own) in rules {
                    assert!(first <= own && own <= last);
                }
            }
            Covers::Unclosed { first, rules } => {
                for (_, own) in rules {
                    assert!(own.is_none_or(|own| *first <= own));
                }
            }
            Covers::Ends(rules) => {
                for (region, rule) in rules {
                    assert!(*region < index && ended.insert((*region, rule.clone())));
                    let named = &reaches[*region].directive.rules;
                    assert_eq!(rule.is_none(), named.is_empty());
                }
            }
            Covers::Narrows(regions) => {
                for region in regions {
                    assert!(*region < index && reaches[*region].directive.rules.is_empty());
                }
            }
            _ => {}
        }
    }
});
