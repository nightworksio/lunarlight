//! A line of prose read word by word, for the credentials a service wrote
//! into the middle of a sentence.

use lunarlight_unicode::is_white_space;

use super::{Withholder, address, escaped, is_secret, key, logins, names};

impl Withholder<'_> {
    /// The words of `line`, where the marker is part of one word, white space
    /// and all.
    ///
    /// Read word by word, a marker of several words is withheld in half, and
    /// `api_key: (set, not shown)` comes back as
    /// `api_key: (set, not shown) not shown)` on every pass after the first.
    pub(super) fn words<'l>(&self, line: &'l str) -> Vec<&'l str> {
        let marker = names::trimmed(self.marker);
        let mut words = Vec::new();
        let (mut start, mut at) = (0_usize, 0_usize);
        while let Some(rest) = line.get(at..)
            && let Some(character) = rest.chars().next()
        {
            if rest.starts_with(marker) {
                at = at.saturating_add(marker.len());
                continue;
            }
            let end = at;
            at = at.saturating_add(character.len_utf8());
            if is_white_space(character) {
                words.extend(line.get(start..end));
                start = at;
            }
        }
        words.extend(line.get(start..));
        words.retain(|word| !word.is_empty());
        words
    }

    /// A line of prose, with any credential embedded in it withheld.
    ///
    /// Scans for the shapes a credential takes when a service quotes one back
    /// (a query string, `api_key=abc123`, `api_key:abc123`, `api_key: abc123`)
    /// rather than treating the whole line as one setting.
    ///
    /// A query string is taken wholesale, because that is where the key nobody
    /// spotted actually lives, riding inside something that reads as an
    /// address, and so is a fragment of parameters in an address, where a
    /// sign-in hands a token back to a page. A query or a fragment written as a
    /// path loses its keys as a path does.
    ///
    /// The query of a path without its address, as a log writes a request, is
    /// taken where it is a key or holds a parameter whose name is secret.
    ///
    /// Every address in a word also loses the login in front of its host and
    /// the keys in its path, whether or not it carries a query.
    /// `http://host:8080/path`, which has neither, is left alone.
    ///
    /// The rules for one word are applied in turn, each to what the one before
    /// it left, rather than the first that matches answering alone.
    ///
    /// Each rule withholds one place and shows the rest of the word as it was
    /// written, and the rest can hold what another rule is for: in
    /// `https://ana:<password>@host/v1?apikey=<key>` the setting rule finds a
    /// name ending in `apikey` and shows everything in front of its equals
    /// sign, the password among it.
    ///
    /// So the address rules go first, since the login and the path stand in
    /// front of every other separator in the word, and what the setting rule
    /// then shows as a name has nothing left in it to withhold. Then the pairs
    /// of the word, each asked as a setting of its own, since the setting rule
    /// reads only the first name in a word.
    ///
    /// The query and the fragment rules go last, so that neither keeps anything
    /// a setting left in it, and a second pass over the line finds nothing more
    /// to take.
    ///
    /// A header whose value is a credential takes the rest of the line with it,
    /// since its scheme and its pairs are words a setting rule cannot read. The
    /// rest are a *field* written out mid-sentence, and that is what those
    /// rules look for.
    ///
    /// The two joined shapes need nothing more: prose does not put an equals
    /// sign or an internal colon inside a word, so finding one is already
    /// finding a setting.
    ///
    /// The spaced shape does need more, because a word followed by a colon is
    /// how English introduces a clause, and the marker words are ordinary
    /// English: `key`, `password`, `auth`. So there the name has to be spelled
    /// like a field's name rather than like a word, and a clause keeps its
    /// sentence.
    ///
    /// The balance is struck the other way here than on the settings surface,
    /// and for a reason that is not a preference: there, a name is read against
    /// a list, and a value nobody has vouched for is withheld. Here there is no
    /// name and no list, only somebody else's sentence, and a rule firing on
    /// the wrong word does not cost a reader a lookup: it deletes the only
    /// account of what went wrong that the operator is ever shown.
    pub(super) fn withheld_within(&self, line: &str) -> String {
        let mut safe: Vec<String> = Vec::new();
        let mut redact_next = false;
        for token in self.words(line) {
            if redact_next {
                redact_next = false;
                safe.push(self.marked(token));
                continue;
            }
            // `Authorization: Bearer …`: the scheme is a word and the
            // credential the next one, and a cookie line is a list, so
            // everything after the header goes.
            if token.strip_suffix(':').is_some_and(names::hides_the_line) {
                safe.push(token.to_owned());
                safe.push(self.marker.to_owned());
                break;
            }
            let addressed = self.addressed(token);
            let set = self.joined(&addressed).unwrap_or(addressed);
            let paired = self.paired(&set);
            let queried = self.queried(&paired).unwrap_or(paired);
            let shown = self.without_asked(&self.without_fragment(&queried));
            if shown != token {
                safe.push(shown);
                continue;
            }
            // `api_key: abc123`: the value is the next token along, and only
            // where what stands in front of the colon is a field's name and not
            // a sentence's word.
            redact_next = token
                .strip_suffix(':')
                .is_some_and(|name| is_secret(name) && names::names_a_field(name));
            safe.push(token.to_owned());
        }
        // Rebuilt from tokens, so the original spacing is not preserved; a line
        // that needed nothing withheld is returned untouched rather than
        // reflowed.
        let rebuilt = safe.join(" ");
        if rebuilt.contains(self.marker) {
            rebuilt
        } else {
            line.to_owned()
        }
    }

    /// The value standing where one was announced, withheld, or left as it is
    /// where an earlier pass already withheld it and this one is reading the
    /// marker back.
    fn marked(&self, token: &str) -> String {
        if self.already_withheld(token) {
            token.to_owned()
        } else {
            self.marker.to_owned()
        }
    }

    /// One token that is a whole setting, `api_key=abc123` or `api_key:abc123`,
    /// with its value withheld, or nothing where the token is not one.
    ///
    /// No test of how the name is spelled on these two: a token carrying its
    /// own separator is already configuration wherever it turns up, and English
    /// does not write `key=` or `key:` into the middle of a word. The name is
    /// taken as it was written, punctuation and all, so a quoted
    /// `'api_key=abc123'` is still caught.
    ///
    /// The value starts at the first `:` or `=` whose name is secret, whichever
    /// of the two that is. Each can stand inside a value written after the
    /// other: a key in base64 ends on `=`, so splitting `api_key:<key>=` at its
    /// equals sign shows the key as part of the name.
    ///
    /// And each can stand in front of the name: the colon after an address's
    /// scheme names nothing, while the equals sign further on, in
    /// `https://host/v1?apikey=<key>`, does.
    fn joined(&self, token: &str) -> Option<String> {
        let mut separators = [token.find(':'), token.find('=')];
        separators.sort_unstable();
        let (name, rest) = separators
            .into_iter()
            .flatten()
            .filter_map(|at| token.split_at_checked(at))
            .find(|(name, _)| is_secret(name))?;
        let (separator, value) = rest.split_at_checked(1)?;
        (!self.already_withheld(value)).then(|| format!("{name}{separator}{}", self.marker))
    }

    /// A word of pairs, `a=1&token=<token>`, with the value of every pair whose
    /// name is secret withheld.
    ///
    /// The setting rule reads the first name in a word and takes everything
    /// after it, which is right where the first pair is the secret one and says
    /// nothing where it is not. Pairs are joined by `&` in a form and by `;` in
    /// a cookie or a path's parameters, so each piece between them is asked as
    /// a setting of its own.
    fn paired(&self, word: &str) -> String {
        word.split_inclusive(['&', ';'])
            .map(|piece| {
                let (pair, end) = piece.split_at(piece.trim_end_matches(['&', ';']).len());
                self.joined(pair)
                    .map_or_else(|| piece.to_owned(), |set| format!("{set}{end}"))
            })
            .collect()
    }

    /// One token carrying a query string, with the query withheld wholesale, or
    /// nothing where the token carries none.
    ///
    /// Asked after the joined shapes and answering what they cannot: a key is
    /// reached by name only where it is the first parameter, because the name
    /// read out of `https://indexer.example/api?t=search&apikey=…` is
    /// `https://indexer.example/api?t`, which holds no marker word and vouches
    /// for everything after it. A client builds that exact address to query an
    /// indexer, and the services around it log the address they failed on.
    ///
    /// Parameters and not a question mark on its own: a question mark with
    /// nothing that reads as a parameter after it is somebody asking a question
    /// in a log line.
    fn queried(&self, token: &str) -> Option<String> {
        let (_, query) = token.split_once('?')?;
        query.contains('=').then(|| self.without_query(token))
    }

    /// One token with its query shown as far as no parameter says that it is
    /// one: of an address as a fragment of it is, and of a path, as a log
    /// writes a request, whole but for a key.
    ///
    /// What stands in front of a path's query is a path alone, a host and a
    /// path, or a name and a path in JSON, whose quote then ends the query. A
    /// `\` past the last `/` makes source of it, such as a pattern, and no path.
    /// A word without a `/` is a sentence's, whose `?` asks a question.
    pub(super) fn without_asked(&self, token: &str) -> String {
        let Some((front, rest)) = token.split_once('?') else {
            return token.to_owned();
        };
        if logins::address(front).is_some() {
            let (query, fragment) = rest.split_at(rest.find('#').unwrap_or(rest.len()));
            return format!("{front}?{}{fragment}", self.shown_behind(query));
        }
        let (query, behind) = rest.split_at(rest.find(['#', '"', '\\']).unwrap_or(rest.len()));
        let is_path = front
            .rsplit('\\')
            .next()
            .is_some_and(|last| last.contains('/'));
        if is_path && self.asks_a_key(query) {
            format!("{front}?{}{behind}", self.marker)
        } else {
            token.to_owned()
        }
    }

    /// Whether `query`, of a path in prose, holds a parameter whose name is
    /// secret, or is a key, read by what it stands for. A route in it is none,
    /// as prose keeps a path.
    fn asks_a_key(&self, query: &str) -> bool {
        let standing = escaped::read(query);
        standing
            .split(['&', ';'])
            .any(|pair| self.joined(pair).is_some())
            || (!address::is_a_route(query) && key::reads_as_key(&standing, false))
    }
}
