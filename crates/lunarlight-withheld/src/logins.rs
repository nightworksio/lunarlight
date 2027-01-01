//! The logins of a text of many addresses, read once.
//!
//! What follows an address's `://` is looked through for the end of its host, a
//! `:`, an `@` and white space, each of which may stand far behind it. A text
//! is a stranger's, so where each stands is kept from one address to the next,
//! and no character is looked at once for every address in front of it.

use lunarlight_unicode::is_white_space;

/// Where the first `://` of `text` is.
pub(super) fn address(text: &str) -> Option<usize> {
    text.match_indices(':')
        .map(|(at, _)| at)
        .find(|&at| text.get(at..).is_some_and(|from| from.starts_with("://")))
}

/// Where in a text the next of what is looked for is, asked for places that
/// only grow.
struct Ahead<'t> {
    text: &'t str,
    /// Where the first of it is in a text, if it is there.
    find: fn(&str) -> Option<usize>,
    at: Option<usize>,
    /// How many bytes were looked at.
    #[cfg(test)]
    looked: usize,
}

impl<'t> Ahead<'t> {
    const fn new(text: &'t str, find: fn(&str) -> Option<usize>) -> Self {
        Self {
            text,
            find,
            at: None,
            #[cfg(test)]
            looked: 0,
        }
    }

    /// Where the first from `start` on is, or the length of the text.
    fn first(&mut self, start: usize) -> usize {
        if let Some(at) = self.at.filter(|&at| at >= start) {
            return at;
        }
        let found = self.text.get(start..).and_then(self.find);
        let at = found.map_or(self.text.len(), |found| start.saturating_add(found));
        #[cfg(test)]
        {
            let looked = at.saturating_sub(start).saturating_add(1);
            self.looked = self.looked.saturating_add(looked);
        }
        self.at = Some(at);
        at
    }
}

/// Where the last `@` in front of an end is, looked for once for each end.
#[derive(Default)]
struct LastAt {
    ends: Option<usize>,
    at: Option<usize>,
    /// How many bytes were looked at.
    #[cfg(test)]
    looked: usize,
}

impl LastAt {
    /// The last `@` of `text` from `start` to `ends`.
    fn within(&mut self, text: &str, start: usize, ends: usize) -> Option<usize> {
        if self.ends != Some(ends) {
            let found = text.get(start..ends).and_then(|within| within.rfind('@'));
            self.ends = Some(ends);
            self.at = found.map(|found| start.saturating_add(found));
            #[cfg(test)]
            {
                self.looked = self.looked.saturating_add(ends.saturating_sub(start));
            }
        }
        self.at.filter(|&at| at >= start)
    }
}

/// The logins in a text, each asked for by where an address's `://` ends, for
/// places that only grow.
///
/// Where a segment ends is asked ahead of them. After an escaped `@` that
/// closes no login, since it stands in what a segment is given, an address that
/// opens in front of it is read on from there, so it may lose more than its
/// login, and never less.
pub(super) struct Logins<'t> {
    text: &'t str,
    paths: Ahead<'t>,
    colons: Ahead<'t>,
    no_digits: Ahead<'t>,
    closes: Ahead<'t>,
    addresses: Ahead<'t>,
    whites: Ahead<'t>,
    host_ends: Ahead<'t>,
    authority: LastAt,
    host: LastAt,
}

impl<'t> Logins<'t> {
    /// Those of `text`.
    pub(super) fn new(text: &'t str) -> Self {
        Self {
            text,
            paths: Ahead::new(text, |rest| rest.find(['/', '?', '#'])),
            colons: Ahead::new(text, |rest| rest.find(':')),
            no_digits: Ahead::new(text, |rest| {
                rest.find(|character: char| !character.is_ascii_digit())
            }),
            closes: Ahead::new(text, |rest| rest.find('@')),
            addresses: Ahead::new(text, address),
            whites: Ahead::new(text, |rest| rest.find(is_white_space)),
            host_ends: Ahead::new(text, |rest| {
                rest.find(|character| {
                    matches!(character, '/' | '?' | '#') || is_white_space(character)
                })
            }),
            authority: LastAt::default(),
            host: LastAt::default(),
        }
    }

    /// Where the path, the query or the fragment opens, from `start` on.
    pub(super) fn path(&mut self, start: usize) -> usize {
        self.paths.first(start)
    }

    /// Where the login ends in what follows an address's `://`, from `start`
    /// on: at the `@` that closes it, or nothing where the address carries
    /// none.
    ///
    /// Where the authority holds no `@`, the login may still run past it: an
    /// authority of `<name>:<password>` followed, in the same word, by an `@`
    /// and a host is a password cut short by a character it should have
    /// encoded.
    ///
    /// What tells it from a path that holds an `@` is the colon. An authority
    /// without one is a host, and `https://social.example/@ana` names an
    /// account by its route.
    ///
    /// An authority whose colon is followed only by digits is a host and its
    /// port, and `http://localhost:3000/@vite/client` is a development server's
    /// path, which a log line quotes far more often than anyone writes a
    /// password of digits and a slash. An authority that opens on `[` is an
    /// IPv6 address, whose colons are its own.
    pub(super) fn ends(&mut self, start: usize) -> Option<usize> {
        let ends = self.path(start);
        if let Some(at) = self.authority.within(self.text, start, ends) {
            return Some(at);
        }
        let colon = self.colons.first(start);
        // A colon in front of the end is one byte long, so the sum is within
        // the text.
        if colon >= ends
            || self.text.get(start..)?.starts_with('[')
            || self.no_digits.first(colon.saturating_add(1)) >= ends
        {
            return None;
        }
        // The `@` has to stand in the same word and in front of any other
        // address. Where the text holds none of the three, each is at its end.
        let at = self.closes.first(ends);
        if at >= self.whites.first(ends).min(self.addresses.first(ends)) {
            return None;
        }
        // From there the host is read as an authority is, within the word: the
        // last `@` in front of it is the one that closes the login.
        let host = at.saturating_add(1);
        let host_ends = self.host_ends.first(host);
        self.host.within(self.text, host, host_ends).or(Some(at))
    }

    /// How many bytes were looked at.
    #[cfg(test)]
    fn looked(&self) -> usize {
        let ahead = [
            &self.paths,
            &self.colons,
            &self.no_digits,
            &self.closes,
            &self.addresses,
            &self.whites,
            &self.host_ends,
        ];
        let last = [&self.authority, &self.host];
        let ahead = ahead.iter().map(|one| one.looked);
        ahead.chain(last.iter().map(|one| one.looked)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::Logins;

    /// The most that is looked at for each byte: once by each of the nine that
    /// look, and once more where one ends.
    const MOST: usize = 18;

    #[test]
    fn a_text_of_many_addresses_is_looked_at_once() {
        for piece in [
            "://",
            "a:b",
            "@",
            "1:1",
            "a:b/@",
            "%3A%2F%2Fa:1",
            " ",
            "[",
            "?",
        ] {
            let text = piece.repeat(65_536 / piece.len());
            let mut logins = Logins::new(&text);
            for start in 0..text.len() {
                logins.ends(start);
            }
            assert!(logins.looked() <= MOST * text.len(), "{piece}");
        }
    }
}
