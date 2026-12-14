//! A path written back from what a glob's wildcards took, some slots given
//! new values: the file found as `docs/en/a/b.md` by `docs/{locale}/**`,
//! written for another language as `docs/nl/a/b.md`.

use super::{Glob, SLASH, Token, in_word, stays_below};
use crate::{Captures, Error};

impl Glob {
    /// The path this glob matches whose wildcards take what `captures`
    /// took, each slot named in `values` taking the value given for its
    /// name instead: `docs/{locale}/**`, filled from its captures of
    /// `docs/en/a/b.md` with `locale` as `nl`, is `docs/nl/a/b.md`.
    ///
    /// The wildcard at each place takes the text of the capture at the same
    /// place, whatever wildcard took it, so captures of another glob with
    /// its wildcards in the same order write a path for this one. Where
    /// there are fewer captures than wildcards, a `*`, a deep segment or a
    /// slot left without one takes nothing; a `?`, a class or a word
    /// cannot.
    ///
    /// Each text is held to what its wildcard takes, so the path written is
    /// one the glob matches, and a confined glob writes none that leaves
    /// its root. A predicate the captures were held to is not asked again.
    ///
    /// # Errors
    ///
    /// At the first wildcard that cannot be written: [`Error::Unfilled`]
    /// for a `?`, a class or a word no capture or value gives a text,
    /// [`Error::Slash`] for a text with a `/` given a wildcard within a
    /// segment, [`Error::SlotTooLong`] for one longer than a slot takes,
    /// and [`Error::Untaken`] for any other text its wildcard does not
    /// take: a `?` or a class given other than one character it takes, a
    /// `**/` given a text that is not empty and does not end in `/`, or a
    /// word given a text that is empty, holds white space, or that the
    /// path written goes on from without white space, a `/` or its end.
    /// Where the glob is [`confined`](crate::Options::confined), the reason
    /// the path written leaves its root.
    pub fn fill(&self, captures: &Captures<'_>, values: &[(&str, &str)]) -> Result<String, Error> {
        let mut written = String::new();
        let mut kept = captures.iter().map(|capture| capture.as_str());
        // Where each word ends in the path written, which no character a
        // word takes may follow.
        let mut words = Vec::new();
        let mut at = 0;
        while let Some(token) = self.tokens.get(at) {
            let next = at.saturating_add(1);
            let (text, past) = match *token {
                Token::Char(character) => {
                    written.push(character);
                    at = next;
                    continue;
                }
                Token::Slot(slot) => {
                    let name = self.slots.get(slot).map_or("", String::as_str);
                    let given = values.iter().find(|(named, _)| *named == name);
                    let taken = kept.next();
                    let text = given.map(|(_, value)| *value).or(taken).unwrap_or_default();
                    (self.slot_takes(text)?, next)
                }
                Token::Word(slot) => {
                    let name = self.slots.get(slot).map_or("", String::as_str);
                    let given = values.iter().find(|(named, _)| *named == name);
                    let taken = kept.next();
                    let text = self.within(
                        given
                            .map(|(_, value)| *value)
                            .or(taken)
                            .ok_or(Error::Unfilled)?,
                    )?;
                    if text.is_empty() || text.contains(char::is_whitespace) {
                        return Err(Error::Untaken);
                    }
                    words.push(written.len().saturating_add(text.len()));
                    (text, next)
                }
                Token::Skip(past) => {
                    let text = kept.next().unwrap_or_default();
                    if !(text.is_empty() || text.ends_with(SLASH)) {
                        return Err(Error::Untaken);
                    }
                    (text, past)
                }
                Token::Rest => (kept.next().unwrap_or_default(), next),
                Token::Star => (self.within(kept.next().unwrap_or_default())?, next),
                Token::One | Token::Class(_) => {
                    let text = self.within(kept.next().ok_or(Error::Unfilled)?)?;
                    let mut characters = text.chars();
                    let (Some(one), None) = (characters.next(), characters.next()) else {
                        return Err(Error::Untaken);
                    };
                    if let Token::Class(class) = *token {
                        let takes = self.classes.get(class);
                        if !takes.is_some_and(|class| class.takes(one, self.segments)) {
                            return Err(Error::Untaken);
                        }
                    }
                    (text, next)
                }
            };
            written.push_str(text);
            at = past;
        }
        for end in words {
            let after = written.get(end..).unwrap_or_default().chars().next();
            if after.is_some_and(|character| in_word(character, self.segments)) {
                return Err(Error::Untaken);
            }
        }
        if self.confined {
            stays_below(&written)?;
        }
        Ok(written)
    }

    /// `text`, where a wildcard within a segment may take it: over paths,
    /// it holds no `/`.
    fn within<'t>(&self, text: &'t str) -> Result<&'t str, Error> {
        if self.segments && text.contains(SLASH) {
            return Err(Error::Slash);
        }
        Ok(text)
    }

    /// `text`, where a slot may take it: within a segment, and no longer
    /// than a slot takes.
    fn slot_takes<'t>(&self, text: &'t str) -> Result<&'t str, Error> {
        let text = self.within(text)?;
        if text.len() > self.slot {
            return Err(Error::SlotTooLong {
                length: text.len(),
                most: self.slot,
            });
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests;
