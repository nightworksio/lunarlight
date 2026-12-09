//! Whether a document type puts a browser in quirks mode.
//!
//! Of all a browser does differently in quirks mode, one thing changes
//! where an element ends: in quirks mode a `<table>` does not end an open
//! `p`. A document with no document type is read in quirks mode, as is one
//! whose document type names an old version of HTML. The lists are
//! WHATWG's, from "The initial insertion mode" of the HTML Living
//! Standard, under CC BY 4.0.

use crate::html::lex::is_space;

/// The public identifiers that start a document type in quirks mode,
/// whatever their case.
const PREFIXES: &[&str] = &[
    "+//silmaril//dtd html pro v0r11 19970101//",
    "-//as//dtd html 3.0 aswedit + extensions//",
    "-//advasoft ltd//dtd html 3.0 aswedit + extensions//",
    "-//ietf//dtd html 2.0 level 1//",
    "-//ietf//dtd html 2.0 level 2//",
    "-//ietf//dtd html 2.0 strict level 1//",
    "-//ietf//dtd html 2.0 strict level 2//",
    "-//ietf//dtd html 2.0 strict//",
    "-//ietf//dtd html 2.0//",
    "-//ietf//dtd html 2.1e//",
    "-//ietf//dtd html 3.0//",
    "-//ietf//dtd html 3.2 final//",
    "-//ietf//dtd html 3.2//",
    "-//ietf//dtd html 3//",
    "-//ietf//dtd html level 0//",
    "-//ietf//dtd html level 1//",
    "-//ietf//dtd html level 2//",
    "-//ietf//dtd html level 3//",
    "-//ietf//dtd html strict level 0//",
    "-//ietf//dtd html strict level 1//",
    "-//ietf//dtd html strict level 2//",
    "-//ietf//dtd html strict level 3//",
    "-//ietf//dtd html strict//",
    "-//ietf//dtd html//",
    "-//metrius//dtd metrius presentational//",
    "-//microsoft//dtd internet explorer 2.0 html strict//",
    "-//microsoft//dtd internet explorer 2.0 html//",
    "-//microsoft//dtd internet explorer 2.0 tables//",
    "-//microsoft//dtd internet explorer 3.0 html strict//",
    "-//microsoft//dtd internet explorer 3.0 html//",
    "-//microsoft//dtd internet explorer 3.0 tables//",
    "-//netscape comm. corp.//dtd html//",
    "-//netscape comm. corp.//dtd strict html//",
    "-//o'reilly and associates//dtd html 2.0//",
    "-//o'reilly and associates//dtd html extended 1.0//",
    "-//o'reilly and associates//dtd html extended relaxed 1.0//",
    "-//sq//dtd html 2.0 hotmetal + extensions//",
    "-//softquad software//dtd hotmetal pro 6.0::19990601::extensions to html 4.0//",
    "-//softquad//dtd hotmetal pro 4.0::19970916::extensions to html 4.0//",
    "-//spyglass//dtd html 2.0 extended//",
    "-//sun microsystems corp.//dtd hotjava html//",
    "-//sun microsystems corp.//dtd hotjava strict html//",
    "-//w3c//dtd html 3 1995-03-24//",
    "-//w3c//dtd html 3.2 draft//",
    "-//w3c//dtd html 3.2 final//",
    "-//w3c//dtd html 3.2//",
    "-//w3c//dtd html 3.2s draft//",
    "-//w3c//dtd html 4.0 frameset//",
    "-//w3c//dtd html 4.0 transitional//",
    "-//w3c//dtd html experimental 19960712//",
    "-//w3c//dtd html experimental 970421//",
    "-//w3c//dtd w3 html//",
    "-//w3o//dtd w3 html 3.0//",
    "-//webtechs//dtd mozilla html 2.0//",
    "-//webtechs//dtd mozilla html//",
];

/// The public identifiers that are in quirks mode as they are.
const WHOLE: &[&str] = &[
    "-//w3o//dtd w3 html strict 3.0//en//",
    "-/w3c/dtd html 4.0 transitional/en",
    "html",
];

/// The system identifier that is in quirks mode as it is.
const SYSTEM: &str = "http://www.ibm.com/data/dtd/v11/ibmxhtml1-transitional.dtd";

/// The public identifiers that are in quirks mode when no system
/// identifier follows them.
const WITHOUT_SYSTEM: &[&str] = &[
    "-//w3c//dtd html 4.01 frameset//",
    "-//w3c//dtd html 4.01 transitional//",
];

/// What a document type says, as its tokenizer reads it.
#[derive(Debug, Default, PartialEq, Eq)]
struct Declared<'t> {
    name: &'t str,
    public: Option<&'t str>,
    system: Option<&'t str>,
    /// Whether it is written so that a browser reads it in quirks mode
    /// whatever it says: with an identifier not written as one. No name is
    /// a name other than `html`, which is quirks mode by itself.
    forced: bool,
}

/// Whether a document type that holds `inner`, after `<!DOCTYPE` and its
/// space, puts a browser in quirks mode.
pub(super) fn quirky(inner: &str) -> bool {
    let declared = declared(inner);
    let public = declared.public.map(str::to_ascii_lowercase);
    let public = public.as_deref();
    let starts =
        |prefixes: &[&str]| public.is_some_and(|id| prefixes.iter().any(|p| id.starts_with(p)));
    declared.forced
        || !declared.name.eq_ignore_ascii_case("html")
        || public.is_some_and(|id| WHOLE.contains(&id))
        || declared
            .system
            .is_some_and(|id| id.eq_ignore_ascii_case(SYSTEM))
        || starts(PREFIXES)
        || (declared.system.is_none() && starts(WITHOUT_SYSTEM))
}

/// What `inner` declares: a name, then `PUBLIC` and a quoted identifier
/// with perhaps a second, or `SYSTEM` and one.
fn declared(inner: &str) -> Declared<'_> {
    let name_end = inner
        .find(|char: char| is_space_char(char))
        .unwrap_or(inner.len());
    let name = inner.get(..name_end).unwrap_or_default();
    let rest = inner
        .get(name_end..)
        .unwrap_or_default()
        .trim_start_matches(is_space_char);
    let mut declared = Declared {
        name,
        ..Declared::default()
    };
    if rest.is_empty() {
        return declared;
    }
    let keyword = rest.get(..6).unwrap_or_default();
    let after = rest
        .get(6..)
        .unwrap_or_default()
        .trim_start_matches(is_space_char);
    if keyword.eq_ignore_ascii_case("public") {
        let Some((public, after)) = quoted(after) else {
            declared.forced = true;
            return declared;
        };
        declared.public = Some(public);
        let after = after.trim_start_matches(is_space_char);
        if !after.is_empty() {
            declared.system = quoted(after).map(|(system, _)| system);
            declared.forced = declared.system.is_none();
        }
    } else if keyword.eq_ignore_ascii_case("system") {
        declared.system = quoted(after).map(|(system, _)| system);
        declared.forced = declared.system.is_none();
    } else {
        declared.forced = true;
    }
    declared
}

/// The identifier `text` starts with between quotes, and what follows it.
/// One the document type ends inside is read up to its end, and forces
/// quirks mode as having no quotes does.
fn quoted(text: &str) -> Option<(&str, &str)> {
    let quote = text
        .chars()
        .next()
        .filter(|char| matches!(char, '"' | '\''))?;
    let rest = text.get(1..)?;
    let (id, after) = rest.split_once(quote)?;
    Some((id, after))
}

fn is_space_char(char: char) -> bool {
    u8::try_from(char).is_ok_and(is_space)
}

#[cfg(test)]
mod tests;
