//! `lunarlight_catalog` reads any files as a catalog and checks what their
//! messages say, without stopping the process.
//!
//! The first byte chooses which file of a small catalog the rest takes the
//! place of: the settings, the English, the Dutch, or all three, parted by a
//! line `%%`. The second byte sets small limits.
//!
//! A refusal names one of the files and a line of it, and says what is wrong,
//! the file and the line alone: no key of the text is in its message or its
//! `Debug`, as a translation is a stranger's text. Each finding is of one of
//! the files. A catalog is no different from itself: no id is dropped. It is
//! put into a language exactly where nothing of it is a fault, and written as
//! code only there, each file of the code once and marked as written.

#![no_main]

use std::collections::BTreeSet;
use std::sync::LazyLock;

use libfuzzer_sys::fuzz_target;
use lunarlight_catalog::{
    Catalog, Catalogs, Code, Error, Limits, SETTINGS, SOURCE, agreed, check, dropped,
};

/// The name of the one translation.
const DUTCH: &str = "nl.toml";

/// A catalog with nothing wrong, for each file the input is not.
const FILES: [&str; 3] = [
    "prefix = \"acme\"\nsentences = [\"door\"]\n\n[[written]]\nlanguage = \"rust\"\nfile = \"src/messages.rs\"\n",
    "[door.asked]\nnote = \"On the door.\"\nmessage = \"{$who} is at the door\"\n\
     arguments.who = { kind = \"text\", holds = \"name\", shown = \"public\" }\n",
    "[door.asked]\nmessage = \"{$who} staat voor de deur\"\nstate = \"draft\"\nsource = \"0\"\n",
];

/// No catalog but the crate's own, which is read once.
static EMPTY: LazyLock<Catalogs> = LazyLock::new(Catalogs::new);

/// A refusal of `files` that says nothing of what they hold.
fn refused(error: &Error, files: [(&str, &str); 3]) {
    let (name, text) = files
        .into_iter()
        .find(|(name, _)| *name == error.file())
        .expect("it is about one of the files");
    let lines = text.split('\n').count();
    assert!(error.line().is_none_or(|line| (1..=lines).contains(&line)));
    let (reason, steps) = (error.reason(), error.path().len());
    let said = match error.line() {
        Some(line) => format!("{name}:{line}: {reason}"),
        None => format!("{name}: {reason}"),
    };
    assert_eq!(error.to_string(), said);
    assert_eq!(
        format!("{error:?}"),
        format!(
            "Error {{ kind: {reason:?}, file: {name:?}, line: {:?}, steps: {steps} }}",
            error.line()
        )
    );
    assert!(error.with_path().to_string().ends_with(&reason.to_string()));
    assert_eq!(error.kind(), reason.name());
}

fuzz_target!(|data: &[u8]| {
    let Some((&[which, small], rest)) = data.split_first_chunk::<2>() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let mut texts: [&str; 3] = FILES;
    if let Some(own) = texts.get_mut(usize::from(which % 4)) {
        *own = text;
    } else {
        for (own, part) in texts.iter_mut().zip(text.split("\n%%\n")) {
            *own = part;
        }
    }
    let files = [(SETTINGS, texts[0]), (SOURCE, texts[1]), (DUTCH, texts[2])];

    let few = Limits::new()
        .bytes(usize::from(small))
        .messages(usize::from(small % 4));
    if let Err(error) = Catalog::read(files, few) {
        refused(&error, files);
    } else {
        assert!(texts.iter().all(|text| text.len() <= few.most_bytes()));
    }
    let catalog = match Catalog::read(files, Limits::new()) {
        Ok(catalog) => catalog,
        Err(error) => return refused(&error, files),
    };

    let found = check(&catalog);
    for finding in &found {
        assert!(files.iter().any(|(name, _)| *name == finding.file()));
        assert!(!finding.what().is_empty() && !finding.kind().name().is_empty());
    }
    assert!(dropped(&catalog, &catalog).is_empty());
    let _ = agreed(&[&catalog]);

    let sound = found.iter().all(|finding| !finding.kind().is_fault());
    match EMPTY.clone().drafts().with(&catalog) {
        Ok(catalogs) => {
            assert!(sound);
            assert_eq!(
                catalogs.languages().is_empty(),
                catalog.messages().is_empty()
            );
        }
        Err(faults) => {
            assert!(!sound && faults.iter().all(|fault| fault.kind().is_fault()));
        }
    }
    match catalog.code() {
        Ok(code) => {
            assert!(sound);
            let written = catalog.settings().written();
            assert_eq!(code.len(), written.len());
            assert!(code.iter().all(|file| Code::is_written(file.text())));
            let names: BTreeSet<&str> = code.iter().map(Code::file).collect();
            assert_eq!(names.len(), code.len());
        }
        Err(faults) => {
            assert!(!faults.is_empty() && faults.iter().all(|fault| fault.kind().is_fault()));
        }
    }
});
