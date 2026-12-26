//! `lunarlight_crypto::x509` reads the names of any certificate and the
//! name constraints of any authority, or refuses each by its kind, and
//! holds the first to the second, and never stops the process: a chain is
//! handed in by whoever connects, its authorities with it.
//!
//! The two are read as they are, or as the content of the `SEQUENCE` each
//! is. What is read holds to what its kind promises, and a certificate of
//! several names is let through only where one of each name alone is.

#![no_main]

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_crypto::der::{self, Tag};
use lunarlight_crypto::x509::{
    AlternativeName, ChainError, MOST_NAMES, NameConstraints, X509Error,
};

#[derive(Debug, Arbitrary)]
struct Case {
    names: Vec<u8>,
    constraints: Vec<u8>,
    /// Whether the two are written without their outermost tag and length,
    /// which the target then writes.
    wrapped: bool,
}

fuzz_target!(|case: Case| {
    let written = |bytes: &[u8]| {
        if case.wrapped {
            der::write(Tag::SEQUENCE, &[bytes])
        } else {
            bytes.to_vec()
        }
    };
    let names = match AlternativeName::list(&written(&case.names)) {
        Ok(names) => names,
        Err(error) => return drop((error.kind(), error.to_string())),
    };
    assert!(!names.is_empty() && names.len() <= MOST_NAMES);
    for name in &names {
        assert_ne!(name.kind(), "");
        if let AlternativeName::Dns(text)
        | AlternativeName::Email(text)
        | AlternativeName::Uri(text) = name
        {
            assert!(!text.is_empty() && text.bytes().all(|byte| byte.is_ascii_graphic()));
        }
    }
    let constraints = match NameConstraints::read(&written(&case.constraints)) {
        Ok(constraints) => constraints,
        Err(error) => return assert_eq!(error, X509Error::UnreadableConstraints),
    };
    let empty = der::write(Tag::explicit(4), &[&der::write(Tag::SEQUENCE, &[])]);
    let nobody = AlternativeName::list(&der::write(Tag::SEQUENCE, &[&empty])).unwrap();
    let Some(AlternativeName::Directory(nobody)) = nobody.first() else {
        unreachable!("the name written is one of attributes");
    };
    let alone = |name: &AlternativeName| constraints.permits(nobody, std::slice::from_ref(name));
    let first = names.iter().find_map(|name| alone(name).err());
    let whole = constraints.permits(nobody, &names);
    assert_eq!(whole, first.map_or(Ok(()), Err));
    if let Err(refused) = whole {
        assert!(matches!(
            refused,
            ChainError::UncomparedName | ChainError::OutsideConstraints
        ));
    }
    // A name of attributes is held as a subject as it is as another name.
    for name in &names {
        if let AlternativeName::Directory(subject) = name
            && !subject.is_empty()
            && constraints.permits(subject, &[]).is_ok()
        {
            assert_eq!(alone(name), Ok(()));
        }
    }
});
