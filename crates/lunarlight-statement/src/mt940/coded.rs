//! Reading a field 86 that is structured with code words between slashes.
//!
//! Two layouts are read, each as the bank that writes it describes it.
//!
//! # Code words closed by a slash
//!
//! ING, "Format Description Structured MT940 & MT942"
//! (<https://assets.ing.com/m/4dac40a51dd3ec00/original/ING-Format-Description-Structured-MT940-MT942-1.pdf>),
//! with its sample files
//! (<https://assets.ing.com/m/33b5fb41d9d72026/original/Sample-Files-MT940.pdf>):
//!
//! ```text
//! /EREF/E2E-1//CNTP/<account>/<BIC>/<name>/<city>//REMI/USTD//Invoice 12/
//! ```
//!
//! - The field opens with a code word, and the code words always come in
//!   one order: `RTRN`, `CREF`, `EREF`, `PREF`, `IREF`, `MARF`, `CSID`,
//!   `CNTP`, `REMI`, `PURP`, `ULTC`, `ULTD`, `EXCH`, `CHGS`.
//! - A code word has one or more subfields with a slash between them, and
//!   a slash closes the last. An empty subfield leaves its slash.
//! - A subfield may hold slashes of its own, except in `CNTP`. So a code
//!   word ends where the closing slash is followed by a code word that
//!   comes later in the order, and nowhere else.
//! - `CNTP` is the counterparty: account, BIC, name and city.
//! - `REMI` is a code, an issuer and the remittance information:
//!   `USTD//<text>` for free text, `STRD/CUR/<reference>` and
//!   `STRD/ISO/<reference>` for a structured reference.
//! - A line is cut at its width wherever that falls, inside a word or a
//!   code word, so the lines are joined with nothing between them. A field
//!   that was too long for its six lines is cut at the end, so the last
//!   closing slash may be missing.
//!
//! # Code words in running text
//!
//! `RegioBank`, "Informatiewijzer MT940 rapportage", whose examples are of
//! accounts at SNS
//! (<https://www.regiobank.nl/downloads/informatiewijzer-mt940-rapportage.html>):
//!
//! ```text
//! NL18LUNA0000000002 drukkerij inktvlek
//! dorpsstraat 1 1234 ab ons dorp
//! /trtp/europese incasso/iban/nl18luna0000000002/bic/lunanl2a/name/
//! drukkerij inktvlek/remi/factuur 12/eref/e2e-1
//! ```
//!
//! - The first line is the counterparty's account, a space and their name,
//!   or the word `BATCH`. The second may be their address. The code words
//!   start on a line of their own, with `/trtp/` or `/rtyp/`, in small
//!   letters.
//! - A value runs to the next code word. Their order differs by the kind
//!   of transaction, and a value may hold slashes of its own, as in
//!   `/remi//inv/ 8/29/2011/eref/`.
//! - `ULTD`, `ORDP` and `BENM` are followed by a second word that says
//!   which of the party's details comes: `/ultd//name/`, `/ordp//id/`,
//!   `/benm//id/`.
//! - A line is cut at its width wherever that falls, as above.
//!
//! BNG Bank lists more code words of this layout in "Betalingsverkeer
//! Exportformaten"
//! (<https://eu-assets.contentstack.com/v3/assets/bltd8a6f23fc3c861a3/bltdc40acef374a52ab/6984a9a98e3cba6f87a42710/BNG_Betalingsverkeer_Exportformaten.pdf>):
//! `ADDR`, `BBAN`, `IREF`, `ISDT`, `SVCL`, `SWOC`, `SWOD` and `SHA1`.
//!
//! # The reference in field 61
//!
//! Both documents say what the customer's reference of the entry line
//! holds beside such a field 86, and it is not the end-to-end reference:
//! ING writes the name of the code word that carries the reference
//! (`EREF`, `CREF`, `PREF`, `IREF`), and `RegioBank` writes the
//! counterparty's account or the word `BATCH`. So an entry with code
//! words has an end-to-end reference only from `EREF`.
//!
//! A text between slashes that is none of these code words is part of the
//! value it stands in. A value that itself holds one of them between
//! slashes cannot be told from the code word, and is cut there.

use super::narrative::Narrative;
use crate::text::stated;

/// The code words of the first layout, in the one order they come in.
const ORDERED: [&str; 14] = [
    "RTRN", "CREF", "EREF", "PREF", "IREF", "MARF", "CSID", "CNTP", "REMI", "PURP", "ULTC", "ULTD",
    "EXCH", "CHGS",
];

/// The code words of the second layout as they stand in the text, in
/// small letters, each with the name its value is kept under. A word of
/// two parts stands before any word it could be taken for.
const RUNNING: [(&str, &str); 24] = [
    ("/ultd//name/", "ULTD"),
    ("/ordp//id/", "ORDP"),
    ("/benm//id/", "BENM"),
    ("/trtp/", "TRTP"),
    ("/rtyp/", "RTYP"),
    ("/csid/", "CSID"),
    ("/name/", "NAME"),
    ("/marf/", "MARF"),
    ("/remi/", "REMI"),
    ("/iban/", "IBAN"),
    ("/bic/", "BIC"),
    ("/eref/", "EREF"),
    ("/rtrn/", "RTRN"),
    ("/pref/", "PREF"),
    ("/nrtx/", "NRTX"),
    ("/pind/", "PIND"),
    ("/addr/", "ADDR"),
    ("/bban/", "BBAN"),
    ("/iref/", "IREF"),
    ("/isdt/", "ISDT"),
    ("/svcl/", "SVCL"),
    ("/swoc/", "SWOC"),
    ("/swod/", "SWOD"),
    ("/sha1/", "SHA1"),
];

/// The two code words a field of the second layout starts its code words
/// with.
const OPENING: [&str; 2] = ["/trtp/", "/rtyp/"];

/// What each code word of a field says, in the order they were found.
type Words = Vec<(&'static str, String)>;

/// The value `words` gives `name`.
fn word<'a>(words: &'a Words, name: &str) -> Option<&'a str> {
    let found = words.iter().find(|(known, _)| *known == name);
    found.map(|(_, value)| value.as_str())
}

/// The code word of [`ORDERED`] that `text` opens with, from the place
/// `from` in the order on: where it stands in the order, and what follows
/// it.
fn opening(text: &str, from: usize) -> Option<(usize, &str)> {
    let words = ORDERED.iter().enumerate().skip(from);
    words.into_iter().find_map(|(index, word)| {
        let body = text.strip_prefix('/')?.strip_prefix(word)?;
        Some((index, body.strip_prefix('/')?))
    })
}

/// The code words of a field in the first layout, or `None` when it does
/// not open with one.
fn closed(text: &str) -> Option<Words> {
    let mut found = Words::new();
    let mut next = opening(text, 0);
    while let Some((index, body)) = next {
        // An index into a short list of code words, so one more fits.
        let later = ORDERED.iter().skip(index.saturating_add(1));
        let cut = later
            .filter_map(|word| body.find(&format!("//{word}/")))
            .min();
        let (value, rest) = match cut.and_then(|at| body.split_at_checked(at)) {
            // The first of the two slashes closes this code word.
            Some((value, rest)) => (value, rest.get(1..).unwrap_or_default()),
            None => (body.strip_suffix('/').unwrap_or(body), ""),
        };
        found.extend(ORDERED.get(index).map(|name| (*name, value.to_owned())));
        next = opening(rest, index.saturating_add(1));
    }
    (!found.is_empty()).then_some(found)
}

/// The narrative of a field in the first layout.
fn of_closed(words: Words) -> Narrative {
    let mut party = word(&words, "CNTP").unwrap_or_default().split('/');
    let mut subfield = || party.next().and_then(stated);
    let (account, bic, name) = (subfield(), subfield(), subfield());
    let remittance = word(&words, "REMI").unwrap_or_default();
    let description = remittance.splitn(3, '/').nth(2).and_then(stated);
    let mut keywords = words;
    keywords.extend(bic.map(|bic| ("BIC", bic)));
    Narrative {
        code: None,
        name,
        account,
        description,
        keywords,
        coded: true,
    }
}

/// The code words of running text in the second layout. The first value
/// of a code word is the one that is kept.
fn running(text: &str) -> Words {
    // The code words are in ASCII, so the text in small letters has every
    // one of them at the place it has in the text itself.
    let lower = text.to_ascii_lowercase();
    let mut marks: Vec<(usize, usize, &'static str)> = Vec::new();
    for (at, _) in lower.match_indices('/') {
        let here = lower.get(at..).unwrap_or_default();
        let free = marks.last().is_none_or(|(_, end, _)| at >= *end);
        let marker = RUNNING.iter().find(|(marker, _)| here.starts_with(marker));
        if let Some((marker, name)) = marker.filter(|_| free) {
            // The marker is in the text from `at`, so its end is too.
            marks.push((at, at.saturating_add(marker.len()), name));
        }
    }
    let mut found = Words::new();
    let ends = marks.iter().skip(1).map(|(start, _, _)| *start);
    for ((_, from, name), end) in marks.iter().zip(ends.chain([text.len()])) {
        let value = text.get(*from..end).unwrap_or_default().trim();
        if word(&found, name).is_none() {
            found.push((name, value.to_owned()));
        }
    }
    found
}

/// The narrative of a field in the second layout, or `None` when no line
/// of it starts the code words.
fn of_running(content: &str) -> Option<Narrative> {
    let lines: Vec<&str> = content.lines().collect();
    let starts = |line: &&str| {
        let lower = line.trim_start().to_ascii_lowercase();
        OPENING.iter().any(|word| lower.starts_with(word))
    };
    let at = lines.iter().position(starts)?;
    let (before, coded) = lines.split_at_checked(at)?;
    let keywords = running(coded.concat().trim());
    // The line above the code words names the counterparty, and the code
    // words say it again where the bank knows more.
    let first = before.first().map(|line| line.trim()).unwrap_or_default();
    let (number, holder) = first.split_once(' ').unwrap_or_default();
    let told = |name: &str| word(&keywords, name).and_then(stated);
    Some(Narrative {
        code: None,
        name: told("NAME").or_else(|| stated(holder)),
        account: told("IBAN")
            .or_else(|| told("BBAN"))
            .or_else(|| stated(number)),
        description: told("REMI"),
        keywords,
        coded: true,
    })
}

/// Reads a field 86 that is structured with code words, or `None` when it
/// is in neither layout.
pub(super) fn parse(content: &str) -> Option<Narrative> {
    let joined: String = content.lines().collect();
    closed(joined.trim())
        .map(of_closed)
        .or_else(|| of_running(content))
}

#[cfg(test)]
mod tests;
