//! Reading the narrative of an entry, field 86.
//!
//! Banks that follow the German convention structure it: a three-digit
//! business transaction code, then subfields that each open with `?` and
//! two digits. `?20` to `?29` and `?60` to `?65` hold the purpose, `?31`
//! the counterparty's account and `?32`, `?33` their name. Inside the
//! purpose, SEPA details follow keywords such as `EREF+` and `SVWZ+`.
//! Other banks structure it with code words between slashes, which
//! [`coded`](super::coded) reads. A narrative that is structured in
//! neither way is free text.

use crate::text::{collapse, stated};

/// The SEPA keywords of a purpose, each followed by `+` and its value.
const KEYWORDS: [&str; 11] = [
    "EREF", "MREF", "CRED", "SVWZ", "KREF", "PURP", "IBAN", "ABWA", "MDAT", "COAM", "OAMT",
];

/// The one keyword written with a space instead of the `+`.
const BIC: &str = "BIC ";

/// What a narrative states.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Narrative {
    /// The business transaction code a structured narrative opens with.
    pub code: Option<String>,
    /// The counterparty's name.
    pub name: Option<String>,
    /// The counterparty's account.
    pub account: Option<String>,
    /// What the payment was for.
    pub description: Option<String>,
    /// Each keyword the purpose carries with a value, in the order of
    /// [`KEYWORDS`] and then `BIC`, or each code word between slashes with
    /// its value, in the order of the field.
    pub keywords: Vec<(&'static str, String)>,
    /// Whether the field is structured with code words between slashes.
    /// The banks that write it so put something else than the end-to-end
    /// reference in the entry line.
    pub coded: bool,
}

impl Narrative {
    /// The value the purpose gives `keyword`.
    pub(crate) fn keyword(&self, keyword: &str) -> Option<&str> {
        let found = self.keywords.iter().find(|(name, _)| *name == keyword);
        found.map(|(_, value)| value.as_str())
    }
}

/// The subfields of a structured body, by their two-digit code. A code
/// that comes twice is one subfield written in two parts.
fn subfields(body: &str) -> Vec<(u8, String)> {
    let joined: String = body
        .chars()
        .filter(|found| !matches!(found, '\r' | '\n'))
        .collect();
    let mut found: Vec<(u8, String)> = Vec::new();
    for part in joined.split('?').skip(1) {
        let Some((code, value)) = part.split_at_checked(2) else {
            continue;
        };
        let Some(code) = crate::date::number::<u8>(code) else {
            continue;
        };
        match found.iter_mut().find(|(known, _)| *known == code) {
            Some((_, text)) => text.push_str(value),
            None => found.push((code, value.to_owned())),
        }
    }
    found
}

/// The subfields `codes`, in that order, as one text.
fn joined(subfields: &[(u8, String)], codes: impl IntoIterator<Item = u8>) -> String {
    let texts = codes.into_iter().filter_map(|code| {
        let found = subfields.iter().find(|(known, _)| *known == code);
        found.map(|(_, text)| text.as_str())
    });
    texts.collect()
}

/// Where the value that starts at `from` ends: at the next `+KEYWORD+`, at
/// a `BIC ` that abuts it, or at the end of the purpose.
fn value_end(purpose: &str, from: usize) -> usize {
    let ahead = purpose
        .char_indices()
        .map(|(at, _)| at)
        .filter(|at| *at >= from);
    let mut boundaries = ahead.filter(|at| {
        let rest = purpose.get(*at..).unwrap_or_default();
        let keyword = rest.strip_prefix('+').and_then(|rest| rest.split_once('+'));
        rest.starts_with(BIC) || keyword.is_some_and(|(name, _)| KEYWORDS.contains(&name))
    });
    boundaries.next().unwrap_or(purpose.len())
}

/// Each keyword of `purpose` with the value after it.
///
/// A value runs to the next keyword that follows a `+`. A keyword after a
/// space is part of the value before it, which is how the banks that pad
/// their subfields write a purpose and how it is read back here.
fn keywords(purpose: &str) -> Vec<(&'static str, String)> {
    let mut found: Vec<(&'static str, String)> = Vec::new();
    let mut at = 0;
    while let Some((start, keyword)) = next_keyword(purpose, at) {
        // The keyword and its `+` are in the text from `start`, so every
        // offset below is in the text or just past it.
        let from = start.saturating_add(keyword.len()).saturating_add(1);
        let end = value_end(purpose, from);
        let value = purpose.get(from..end).unwrap_or_default();
        found.retain(|(known, _)| *known != keyword);
        if !value.is_empty() {
            found.push((keyword, value.to_owned()));
        }
        at = end;
    }
    // Only the first `BIC ` that has anything after it is read, and a value
    // of nothing but spaces is no value.
    let starts = purpose
        .match_indices(BIC)
        .map(|(start, _)| start.saturating_add(BIC.len()));
    let bic = starts
        .into_iter()
        .find(|from| *from < purpose.len())
        .and_then(|from| {
            let first = purpose.get(from..)?.chars().next()?.len_utf8();
            stated(purpose.get(from..value_end(purpose, from.saturating_add(first)))?)
        });
    found.sort_by_key(|(keyword, _)| KEYWORDS.iter().position(|known| known == keyword));
    found.extend(bic.map(|value| ("BIC", value)));
    found
}

/// The first `KEYWORD+` at or after `at`, and where it starts.
fn next_keyword(purpose: &str, at: usize) -> Option<(usize, &'static str)> {
    let rest = purpose.get(at..)?;
    let starts = rest.char_indices().map(|(offset, _)| offset);
    starts.into_iter().find_map(|offset| {
        let here = rest.get(offset..)?;
        let keyword = KEYWORDS.into_iter().find(|keyword| {
            here.strip_prefix(keyword)
                .is_some_and(|after| after.starts_with('+'))
        })?;
        Some((at.saturating_add(offset), keyword))
    })
}

/// `purpose` without its keywords and their values, for a narrative that
/// names no purpose text with `SVWZ+`.
fn unmarked(purpose: &str) -> String {
    let mut kept = String::new();
    let mut rest = purpose;
    while let Some((start, keyword)) = next_keyword(rest, 0) {
        let (before, marked) = rest.split_at_checked(start).unwrap_or((rest, ""));
        kept.push_str(before);
        let value = marked
            .get(keyword.len().saturating_add(1)..)
            .unwrap_or_default();
        rest = value
            .find('+')
            .and_then(|end| value.get(end..))
            .unwrap_or_default();
    }
    kept.push_str(rest);
    let mut without_bic = String::new();
    let mut rest = kept.as_str();
    while let Some((before, after)) = rest.split_once(BIC) {
        let end = after.find('+').unwrap_or(after.len());
        if end == 0 {
            without_bic.push_str(before);
            without_bic.push_str(BIC);
            rest = after;
            continue;
        }
        without_bic.push_str(before);
        rest = after.get(end..).unwrap_or_default();
    }
    without_bic.push_str(rest);
    collapse(&without_bic)
}

/// Reads the content of a field 86.
pub(crate) fn parse(content: &str) -> Narrative {
    if let Some(coded) = super::coded::parse(content) {
        return coded;
    }
    let trimmed = content.trim();
    let structured = trimmed.split_at_checked(3).filter(|(code, body)| {
        code.bytes().all(|byte| byte.is_ascii_digit()) && body.contains('?')
    });
    let Some((code, body)) = structured else {
        return Narrative {
            description: stated(trimmed),
            ..Narrative::default()
        };
    };
    let subfields = subfields(body);
    let purpose = joined(&subfields, (20..=29).chain(60..=65));
    let mut narrative = Narrative {
        code: Some(code.to_owned()),
        name: stated(&joined(&subfields, [32, 33])),
        account: stated(&joined(&subfields, [31])),
        description: None,
        keywords: keywords(&purpose),
        coded: false,
    };
    if narrative.account.is_none() {
        narrative.account = narrative.keyword("IBAN").map(str::to_owned);
    }
    let named = narrative.keyword("SVWZ").and_then(stated);
    narrative.description = named.or_else(|| stated(&unmarked(&purpose)));
    narrative
}

#[cfg(test)]
mod tests;
