//! What goes on past a line of the value that a key, a flag or a command
//! starts on it.

use super::{
    Below, GONE, Opened, Quoted, Seen, Tail, Until, glue, holds_key, is_key_sign, names_more,
    word_at,
};
use crate::fields::opener::{Ending, Form, Here, Site, command_in, here_in};
use crate::fields::{Fields, Opener, is_word};
use crate::scan::{self, Around, Quote, is_apart, is_space};

/// What goes on past the line `seen` of the value that `opener` starts at `at`,
/// where an `apostrophe` may be open before it. What is glued to a value before
/// it is known up to `glued`, and not looked for again.
///
/// It is hidden to the end of the line where a command gives the value, which is
/// not read, or where something is glued to an empty string.
pub(super) fn opens(
    fields: &Fields,
    seen: &Seen,
    at: usize,
    opener: &Opener,
    apostrophe: bool,
    glued: usize,
) -> Opened {
    let mut past = value_at(fields, seen, at, opener, apostrophe, glued);
    let raw = seen.raw.get(past.since..).unwrap_or_default();
    // No string begins with three backticks, so any more than one hold nothing, with a
    // backslash before them or not.
    let ticked = scan::run(raw, |byte| matches!(byte, b'`' | b'\\'));
    let ticked = raw.get(..ticked).unwrap_or_default();
    let ticked = scan::back(ticked, |byte| byte == b'\\');
    let ticks = raw
        .iter()
        .take(ticked)
        .filter(|byte| **byte == b'`')
        .count();
    let left = match raw {
        _ if ticks > 1 => raw
            .get(ticked)
            .is_some_and(|next| *next != GONE && !is_space(*next)),
        [one @ (b'"' | b'\''), other, next, ..] => {
            one == other && next != one && opener.form != Form::Yaml && !is_apart(Some(next))
        }
        _ => false,
    };
    if left || command_in(raw).is_some() {
        past.hidden = Some(past.since);
    }
    let next = opener.stop.and_then(|stop| after_stop(seen, at, stop));
    past.hidden = past.hidden.or(next);
    past
}

/// Where what follows a key starts that stands in place of a tag or an anchor and ends
/// `stop` after the value at `at` starts, where that is a key or a flag again, or has a
/// `#` after it. Each of them may be the value of the one before, and what is after the
/// last of any.
fn after_stop(seen: &Seen, at: usize, stop: usize) -> Option<usize> {
    let blank = scan::run(seen.view.get(at..)?, is_space);
    let end = at.saturating_add(blank).saturating_add(stop);
    let next = end.saturating_add(scan::run(seen.raw.get(end..)?, is_space));
    let range = word_at(&seen.raw, next);
    let after = seen.raw.get(range.end..)?;
    let noted = after.get(scan::run(after, is_space)) == Some(&b'#');
    let word = seen.raw.get(range)?;
    let signed = word.last().copied().is_some_and(is_key_sign);
    (signed || noted || seen.is_name_at(next)).then_some(next)
}

/// As `opens`, where the value is read.
fn value_at(
    fields: &Fields,
    seen: &Seen,
    at: usize,
    opener: &Opener,
    apostrophe: bool,
    glued: usize,
) -> Opened {
    let Opener {
        key, indent, form, ..
    } = *opener;
    let rest = seen.view.get(at..).unwrap_or_default();
    let blank = scan::run(rest, is_space);
    let at = at.saturating_add(blank);
    let rest = rest.get(blank..).unwrap_or_default();
    let yaml = form == Form::Yaml;
    let below = |begun, block| {
        indent.map(|indent| Below {
            key,
            indent,
            begun,
            block,
            listed: None,
            alone: !yaml && !seen.ends,
        })
    };
    if opener.header || (yaml && indent.is_some() && fields.is_header(rest, true)) {
        return Opened {
            below: below(true, true),
            tail: Some(Tail::Shut),
            ..Opened::default()
        };
    }
    let skipped = if opener.tagged {
        let stop = |end| opener.stop == Some(end);
        fields.properties(rest, true, false, stop).at
    } else {
        0
    };
    let from = at.saturating_add(skipped);
    let rest = rest.get(skipped..).unwrap_or_default();
    let site = form.site(opener.tagged, seen.ends, seen.last);
    if let Some(mut given) = given_to(seen, from, site, false, glued) {
        given.since = from;
        return given;
    }
    if form == Form::Flag
        && from >= glued
        && let Some(past) = handed(fields, seen, from)
    {
        return past;
    }
    let around = Around {
        apostrophe,
        backtick: true,
        short: seen.short,
    };
    if let Some((quote, start)) = scan::opening(rest, around) {
        let mut past = string(seen, from.saturating_add(start), quote, glued, yaml);
        past.since = from;
        // A backslash in a string that is handed over may say more than one thing.
        let closed = !matches!(past.until, Some(Until::Quote(Quoted { glued: false, .. })));
        let content = past.values.first().cloned().filter(|_| closed);
        let content = content.unwrap_or_default();
        let content = seen.raw.get(content).unwrap_or_default();
        let escaped = form == Form::Joined && quote.is_outer() && content.contains(&b'\\');
        // Nor is one between backticks a string to all that read it: what is after it
        // may be of a key within it.
        if escaped || (quote.is_backtick() && names_more(content)) {
            past.hidden = Some(from);
        }
        return past;
    }
    let site = Plain {
        from,
        glued,
        skipped,
        below,
    };
    plain(seen, opener, site)
}

/// Where a value with no quotes is.
struct Plain<F> {
    from: usize,
    /// How far the line was read for what is glued to a value before it.
    glued: usize,
    /// How long the tag and the anchor before it are.
    skipped: usize,
    /// The value that is below its key, where some of it is known to be there or not,
    /// and is a block or none.
    below: F,
}

/// What goes on past the line `seen` of the value with no quotes that `opener` starts.
fn plain<F>(seen: &Seen, opener: &Opener, site: Plain<F>) -> Opened
where
    F: Fn(bool, bool) -> Option<Below>,
{
    let Plain {
        from,
        glued,
        skipped,
        below,
    } = site;
    let (form, yaml) = (opener.form, opener.form == Form::Yaml);
    let rest = seen.view.get(from..).unwrap_or_default();
    // The sign of a tag or an anchor is left of one that is gone.
    let signed = opener.tagged && matches!(rest.first(), Some(b'!' | b'&'));
    let gone = rest.get(usize::from(signed)) == Some(&GONE);
    let nothing = rest.first().is_none_or(|byte| *byte == b'#');
    let mut past = Opened {
        from: Some(from),
        since: from,
        ..Opened::default()
    };
    // After an `=` a value that goes on below is all there is on its line.
    if nothing || (gone && (yaml || seen.word <= from)) {
        past.below = below(gone, false);
        past.tail = past.below.map(|_| Tail::Open);
    }
    // What is gone is read once, where an anchor before it ends in a key of its
    // own.
    let read = gone && from >= glued;
    // What a flag is given is all of its word.
    let word = if read && form == Form::Flag {
        scan::run(rest, is_word)
    } else {
        0
    };
    let end = from.saturating_add(word);
    let argument = word > 0;
    // A value that ends as a key does has the next word for that, but where a colon
    // may end a sentence.
    let keyed = !yaml || skipped > 0;
    let on = (read || (!gone && seen.slashes == from)).then(|| seen.glued(from, argument, keyed));
    let mut past = past.with(read.then(|| glue(seen, from)), on.flatten());
    let named = form == Form::Flag && read && seen.is_name_at(from);
    if named || (read && keyed && holds_key(seen, from, skipped > 0)) {
        past.hidden = Some(from);
    }
    if word > 0 {
        past.values.push(from..end);
        past.glued = past.glued.max(Some(end));
    }
    past
}

/// What goes on past the line `seen` of what a flag is given at `from`, where that is
/// told here: what is no plain word, and the whole of `-p"a b"`, of which the rules
/// know the first word alone. What is after an `=` is told as of a setting.
fn handed(fields: &Fields, seen: &Seen, from: usize) -> Option<Opened> {
    let raw = seen.raw.get(from..)?;
    if matches!(raw.first(), Some(b'=' | b':')) {
        return None;
    }
    let Some(length) = scan::plain_word(raw) else {
        let around = Around {
            short: seen.short,
            ..Around::default()
        };
        let view = seen.view.get(from..)?;
        let open = scan::opening(view, around).filter(|(quote, start)| {
            scan::closing(view.get(*start..).unwrap_or_default(), *quote).is_none()
        });
        return Some(Opened {
            until: open.map(|(quote, _)| Until::Quote(Quoted::of(quote))),
            from: Some(from),
            since: from,
            hidden: Some(from),
            ..Opened::default()
        });
    };
    let letter = from
        .checked_sub(2)
        .is_some_and(|dash| seen.raw.get(dash) == Some(&b'-'));
    let end = from.saturating_add(length);
    let word = from.saturating_add(1)..end.saturating_sub(1);
    let quoted = matches!(raw.first(), Some(b'"' | b'\''));
    (quoted && letter && fields.real(&seen.raw, word.clone()).is_some()).then(|| Opened {
        from: Some(end),
        since: from,
        values: std::iter::once(word).collect(),
        ..Opened::default()
    })
}

/// What goes on past the line `seen` of the string that `quote` began, and what
/// is in which starts at `start`, as a value of `yaml` or JSON or of another.
fn string(seen: &Seen, start: usize, quote: Quote, glued: usize, yaml: bool) -> Opened {
    let content = seen.view.get(start..).unwrap_or_default();
    let Some(closing) = scan::closing(content, quote) else {
        return Opened {
            until: Some(Until::Quote(Quoted::of(quote))),
            values: std::iter::once(start..seen.view.len()).collect(),
            ..Opened::default()
        };
    };
    let after = start.saturating_add(closing.end);
    let opened = Opened {
        from: Some(after),
        ..Opened::default()
    };
    // A string that something is gone from goes whole, as it does where that
    // took its line's end.
    let cut = content.get(..closing.start);
    if !cut.is_some_and(|content| content.contains(&GONE)) {
        return opened;
    }
    let value = start..start.saturating_add(closing.start);
    let opened = Opened {
        values: vec![value],
        ..opened
    };
    let rest = (after >= glued).then(|| glue(seen, after));
    let rest = rest.map(|rest| {
        if quote.is_backtick() {
            rest.whole(seen, after, yaml)
        } else {
            rest
        }
    });
    opened.with(rest, None)
}

/// What goes on past the line `seen` of the here-document or the here-string
/// that a value is given at `from`, or a command that is given one and that the
/// line is `within` already, where one is. What is glued to a value before it is
/// known up to `glued`.
pub(super) fn given_to(
    seen: &Seen,
    from: usize,
    site: Site,
    within: bool,
    glued: usize,
) -> Option<Opened> {
    let last = seen.last.filter(|last| *last >= from);
    let within = within || command_in(seen.raw.get(from..)?).is_some();
    if within && last.is_none() && !seen.ends {
        return Some(Opened {
            until: Some(Until::Command),
            from: Some(from),
            ..Opened::default()
        });
    }
    let site = site.shorter(seen.short);
    let site = if within { site.within() } else { site };
    let here = here_in(&seen.view, from, site)?;
    let word = seen.view.get(here.word.clone()).unwrap_or_default();
    let cut = word.contains(&GONE);
    // What is left of one between quotes that something is gone from goes too,
    // and all there is of one that is open, as of a string.
    let string = here.ends.is_none().then_some(here.open).flatten();
    let left = here.quoted && (string.is_some() || cut);
    let mut opened = Opened {
        values: left.then(|| here.word.clone()).into_iter().collect(),
        hidden: here.hidden(seen),
        ..Opened::default()
    };
    let Some(ends) = here.ends else {
        // A here-string goes on as a string does, or as a word does.
        if let Some(quote) = string {
            opened.until = Some(Until::Quote(Quoted::of(quote)));
            return Some(opened);
        }
        let start = if here.quoted {
            here.after
        } else {
            here.word.start
        };
        let read = cut && start >= glued;
        opened.from = Some(here.after);
        let on = seen.glued(here.word.start, false, false);
        return Some(opened.with(read.then(|| glue(seen, start)), on));
    };
    opened.until = Some(if here.usual {
        Until::Word(word.into(), ends)
    } else {
        here.open.map_or(Until::Never, Until::Opened)
    });
    opened.tail = Some(Tail::Shut);
    // What is glued to the word may be a value that looks like one, or a key with the
    // next for its own.
    if !within {
        let rest = seen.view.get(here.after..).unwrap_or_default();
        let length = scan::run(rest, |byte| !is_space(byte) && byte != GONE);
        let end = here.after.saturating_add(length);
        opened.values.push(here.after..end);
        let last = seen.raw.get(here.after..end).and_then(<[u8]>::last);
        if last.copied().is_some_and(is_key_sign) {
            opened.hidden = opened.hidden.or(Some(here.after));
        }
    }
    Some(opened)
}

impl Here {
    /// Where what is hidden to the end of the line `seen` starts, where its word is
    /// handed over and can be read more ways than one, or has the next for its
    /// value.
    fn hidden(&self, seen: &Seen) -> Option<usize> {
        let string = matches!(self.ends, None | Some(Ending::Php));
        // What withholds the word of lines that names a value takes the name from it.
        let hidden = (string && !seen.is_plain_at(self.from))
            || ((string || !self.usual) && self.names_next(seen));
        hidden.then_some(self.from)
    }

    /// Whether its word in the line `seen` is what names the value after it. No Base64
    /// ends the lines of a here-document.
    fn names_next(&self, seen: &Seen) -> bool {
        let last = self.word.end.checked_sub(1);
        let signed = last
            .and_then(|last| seen.raw.get(last))
            .copied()
            .is_some_and(is_key_sign);
        seen.is_name_at(self.from) || (self.ends.is_some() && signed)
    }
}
