//! A text cut into messages that each fit a profile's length.
//!
//! The text is read into its steps once, and cut there rather than in the
//! Markdown: a part ends by closing every element open where it is cut, and
//! the next one starts by opening them again, so a mark, a quote, a list
//! or a code block cut in two reads whole in each part. Each block is cut
//! only where it does not fit by itself, at the coarsest place that splits
//! it: between the blocks it holds, then at a line, a word and a grapheme.
//! The pieces that fit are then packed, as many to a part as fit.
//!
//! A block is cut lazily: of the places that split it, only those where a
//! run that fits ends are cut at, each found by [`longest`], and the places
//! within a run are kept as where packing may cut it again. A block of a
//! deep quote cut at every grapheme would otherwise be as many pieces as it
//! has graphemes, each holding every element open around it twice and each
//! written out to be measured.
//!
//! A piece that is never cut, a grapheme or a link, and that does not fit
//! by itself is refused, or, where the profile cuts as a last resort, cut
//! after all: written without the elements around it, its link written as
//! text, then between its characters. A piece written without the elements
//! around it starts and ends outside those its neighbours are in, so a
//! part that holds it closes theirs before it and opens them again after.
//!
//! What fits is a test of the written message, so it is measured as the
//! target receives it, its escapes, marks and HTML included. The profile's
//! lengths are the test where the caller gives none; a caller whose target
//! bounds more than the message, such as the request or the mail it is
//! sent in, gives its own.

use lunarlight_unicode::grapheme;

use super::events::{self, Block, End, Event, Tag};
use super::profile::{LastResort, Message, Part, Profile};
use crate::{Error, Kind};

/// Whether a message fits as the part it is to be.
pub(crate) type Fits<'f> = &'f dyn Fn(&Message, Part) -> bool;

/// An element open where a piece starts or ends. For a list, how many of
/// its items have started, so that one opened again goes on counting.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Open {
    tag: Tag,
    items: u64,
}

/// A run of steps, with the elements open before it and after it, and
/// where the block it is from starts in the Markdown.
///
/// A run gathered of several that each fit by itself holds the places
/// between them as `joins`, in order: it is packed as those several are,
/// each a unit a part takes whole or not at all.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Piece {
    before: Vec<Open>,
    events: Vec<Event>,
    after: Vec<Open>,
    at: usize,
    joins: Vec<Place>,
}

/// A place in the steps of a piece: before the step at `event`, or, where
/// `byte` is not 0, within the text of that step, after so many bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Place {
    event: usize,
    byte: usize,
}

impl Place {
    /// The end of `events`, after the last of them.
    const fn end(events: &[Event]) -> Self {
        Self {
            event: events.len(),
            byte: 0,
        }
    }

    /// This place, counted in the steps of a piece that starts at `from`.
    const fn after(self, from: Self) -> Self {
        let byte = if self.event == from.event {
            self.byte.saturating_sub(from.byte)
        } else {
            self.byte
        };
        Self {
            event: self.event.saturating_sub(from.event),
            byte,
        }
    }
}

/// Where a piece is cut, coarsest first. Between characters only as a last
/// resort, so it is none of [`LEVELS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Level {
    Blocks,
    Lines,
    Words,
    Graphemes,
    Characters,
}

const LEVELS: [Level; 4] = [Level::Blocks, Level::Lines, Level::Words, Level::Graphemes];

/// `markdown` for `profile`, cut into parts that each fit as `fits` says.
/// `limit` is the most a part may be, where the profile's lengths are the
/// test, for the error that says a piece cannot fit.
pub(crate) fn chunk(
    profile: &Profile,
    markdown: &str,
    fits: Fits<'_>,
    limit: Option<usize>,
) -> Result<Vec<Message>, Error> {
    let blocks = events::read(markdown, profile)?;
    let pieces = pieces(profile, markdown, blocks, fits, limit)?;
    let mut parts = pack(profile, pieces, fits);
    if parts.is_empty() {
        parts.push(super::write(profile, std::iter::empty()));
    }
    Ok(parts)
}

/// The most a piece that is not cut further may be, as the profile's
/// lengths measure it: what fits as the first part and as any later one.
pub(crate) fn narrowest(profile: &Profile) -> usize {
    profile.first.min(profile.rest)
}

/// Whether `message` fits wherever it lands: as the first part and as any
/// later one. A piece that is not cut further has to, as it may be either.
fn anywhere(fits: Fits<'_>, message: &Message) -> bool {
    fits(message, Part::First) && fits(message, Part::Later)
}

/// `events`, within the elements of `before` and closing those of
/// `after`, as a message.
fn render<'e>(
    profile: &Profile,
    before: &[Open],
    events: impl Iterator<Item = &'e Event>,
    after: &[Open],
) -> Message {
    super::write(profile, framed(before, events, after).iter())
}

/// `events`, opening the elements of `before` and closing those of
/// `after`, with what a cut leaves at their edges taken off.
fn framed<'e>(
    before: &[Open],
    events: impl Iterator<Item = &'e Event>,
    after: &[Open],
) -> Vec<Event> {
    let mut all = reopen(before);
    all.extend(events.cloned());
    all.extend(after.iter().rev().map(|open| Event::End(open.tag.end())));
    trimmed(&mut all);
    all
}

/// `events` with what a cut leaves at the edges of a part taken off: the
/// spaces and line ends of text outside a code block, and a line break.
/// Left in, they would keep a mark closed at the end of a part, or opened
/// at its start, from reading as a mark.
fn trimmed(events: &mut [Event]) {
    let mut code = false;
    let mut first = None;
    let mut last = None;
    for (index, event) in events.iter().enumerate() {
        match event {
            Event::Start(Tag::Code(_)) => code = true,
            Event::End(End::Code) => code = false,
            _ => {}
        }
        if event.is_leaf() {
            first = first.or(Some((index, code)));
            last = Some((index, code));
        }
        // A link writes its target at its start or at its end, as the
        // profile writes links, so the text after it is not at the start
        // of the part, nor the text before it at the end, even where the
        // link has no text of its own: `a [](u)` keeps the space before
        // `u`, and `[](u) b` the space before `b`.
        match event {
            Event::Start(Tag::Link(_)) => first = first.or(Some((index, code))),
            Event::End(End::Link) => last = Some((index, code)),
            _ => {}
        }
    }
    if let Some((index, false)) = first {
        edge(events.get_mut(index), |text| {
            text.trim_start_matches([' ', '\n'])
        });
    }
    if let Some((index, false)) = last {
        edge(events.get_mut(index), |text| {
            text.trim_end_matches([' ', '\n'])
        });
    }
}

/// `event`, at an edge of a part, with its text cut by `trim`, or nothing
/// where it is a line break.
fn edge(event: Option<&mut Event>, trim: fn(&str) -> &str) {
    match event {
        Some(Event::Text(text)) => *text = trim(text).to_owned(),
        Some(event @ Event::Break) => *event = Event::Text(String::new()),
        _ => {}
    }
}

/// `pieces`, which follow each other, as one message. A piece starts
/// within the elements the one before it ends in, but for one written
/// without them as a last resort: there the elements of the one before are
/// closed, and those of the next opened, so each run reads whole.
fn run(profile: &Profile, pieces: &[&Piece]) -> Message {
    let mut all = Vec::new();
    let mut from = 0;
    for (index, piece) in pieces.iter().enumerate() {
        let next = pieces.get(index.saturating_add(1));
        if next.is_some_and(|next| next.before == piece.after) {
            continue;
        }
        let joined = pieces.get(from..=index).unwrap_or_default();
        let before = joined.first().map_or(&[][..], |piece| &piece.before);
        all.extend(framed(before, rejoined(joined).iter(), &piece.after));
        from = index.saturating_add(1);
    }
    super::write(profile, all.iter())
}

/// The steps of `pieces`, in order, a text or a code that was cut between two
/// of them whole again. Left in two, a code's marks would stand within it and
/// take room that a part has for more, and the spaces at the end of a part
/// would be taken off the last of them alone.
fn rejoined(pieces: &[&Piece]) -> Vec<Event> {
    let mut events: Vec<Event> = Vec::new();
    for piece in pieces {
        let mut own = piece.events.as_slice();
        if let Some((first, rest)) = own.split_first()
            && let (Some(Event::Code(held)), Event::Code(more))
            | (Some(Event::Text(held)), Event::Text(more)) = (events.last_mut(), first)
        {
            held.push_str(more);
            own = rest;
        }
        events.extend_from_slice(own);
    }
    events
}

/// The steps that open `open` again. A numbered list goes on from the item
/// it was cut in, or from the next one where it was cut between two.
fn reopen(open: &[Open]) -> Vec<Event> {
    open.iter()
        .enumerate()
        .map(|(index, entry)| {
            let tag = match &entry.tag {
                Tag::List {
                    start: Some(start),
                    loose,
                } => {
                    let within = open
                        .get(index.saturating_add(1))
                        .is_some_and(|inner| matches!(inner.tag, Tag::Item(_)));
                    let started = entry.items.saturating_sub(u64::from(within));
                    Tag::List {
                        start: Some(start.saturating_add(started)),
                        loose: *loose,
                    }
                }
                tag => tag.clone(),
            };
            Event::Start(tag)
        })
        .collect()
}

/// `stack`, after `event`.
fn replay(stack: &mut Vec<Open>, event: &Event) {
    match event {
        Event::Start(tag) => {
            if matches!(tag, Tag::Item(_))
                && let Some(list) = stack.last_mut()
            {
                list.items = list.items.saturating_add(1);
            }
            stack.push(Open {
                tag: tag.clone(),
                items: 0,
            });
        }
        Event::End(_) => {
            stack.pop();
        }
        _ => {}
    }
}

/// The blocks of a document cut into pieces that each fit by themselves,
/// in order: a block is cut only where it does not fit, at the coarsest
/// level that splits it. The walk keeps its own list.
fn pieces(
    profile: &Profile,
    markdown: &str,
    blocks: Vec<Block>,
    test: Fits<'_>,
    limit: Option<usize>,
) -> Result<Vec<Piece>, Error> {
    let fits = |piece: &Piece| {
        let message = render(profile, &piece.before, piece.events.iter(), &piece.after);
        anywhere(test, &message)
    };
    let mut pieces = Vec::new();
    let mut pending: Vec<Piece> = blocks
        .into_iter()
        .rev()
        .map(|block| Piece {
            before: Vec::new(),
            events: block.events,
            after: Vec::new(),
            at: block.at,
            joins: Vec::new(),
        })
        .collect();
    while let Some(mut piece) = pending.pop() {
        if fits(&piece) {
            pieces.push(piece);
            continue;
        }
        if unlabelled(profile, &mut piece, test) {
            pending.push(piece);
            continue;
        }
        let places = LEVELS
            .into_iter()
            .map(|level| cut(&piece, level))
            .find(|places| !places.is_empty());
        if let Some(places) = places {
            let runs = gathered(&piece, &places, &fits);
            pending.extend(runs.into_iter().rev());
        } else if profile.last == LastResort::Cut {
            match last_resort(&piece) {
                Some(resorted) => pending.extend(resorted.into_iter().rev()),
                None => pieces.push(piece),
            }
        } else {
            let kind = Kind::TooNarrow { most: limit };
            return Err(Error::new(kind, markdown, piece.at));
        }
    }
    Ok(pieces)
}

/// `piece`, which is never cut and does not fit, made into what may fit, by
/// the first of the last resorts that changes it: left out where it shows
/// nothing but spaces and line ends, as a rule does, which a part's own
/// end stands for; written without the elements around it; its link
/// written as text; or cut between its characters. None where it is one
/// character no part holds, which is then a part of its own. Each resort
/// leaves what the ones before it made, so a piece goes through each of
/// them at most once.
fn last_resort(piece: &Piece) -> Option<Vec<Piece>> {
    let blank = |event: &Event| shown(event).chars().all(|c| c == ' ' || c == '\n');
    let linked = |event: &Event| matches!(event, Event::Start(Tag::Link(_)));
    if piece
        .events
        .iter()
        .all(|event| blank(event) && !linked(event))
    {
        return Some(Vec::new());
    }
    let unwrapped = bare(piece);
    if unwrapped != *piece {
        return Some(vec![unwrapped]);
    }
    if let Some(unlinked) = unlinked(piece) {
        return Some(vec![unlinked]);
    }
    let characters = at_text(piece, &places(piece, Level::Characters));
    (characters.len() > 1).then_some(characters)
}

/// `piece` written as a paragraph of its own, with no other element open
/// around it or in it but a link: its marks, its quote, its list item, its
/// heading and its fence left out. Inline code is written as text, and a
/// rule as nothing.
fn bare(piece: &Piece) -> Piece {
    let paragraph = vec![Open {
        tag: Tag::Paragraph,
        items: 0,
    }];
    let events = piece
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Code(code) => Some(Event::Text(code.clone())),
            Event::Start(Tag::Link(_)) | Event::End(End::Link) | Event::Text(_) | Event::Break => {
                Some(event.clone())
            }
            Event::Start(_) | Event::End(_) | Event::Rule => None,
        })
        .collect();
    Piece {
        before: paragraph.clone(),
        events,
        after: paragraph,
        at: piece.at,
        joins: Vec::new(),
    }
}

/// `piece` with each link in it written as its text, a space and its
/// target, as plain text, or as its target alone where its text is
/// nothing or the target itself. The target is the one the link was
/// written with, encoded past what could end it, so it reads as text what
/// the link would have led to, and is never decoded into something else.
/// None where `piece` holds no link.
fn unlinked(piece: &Piece) -> Option<Piece> {
    let mut linked = false;
    let mut events = Vec::with_capacity(piece.events.len());
    let mut link: Option<(&str, String)> = None;
    for event in &piece.events {
        match event {
            Event::Start(Tag::Link(url)) => {
                linked = true;
                link = Some((url, String::new()));
            }
            // A piece is never cut within a link, so its end closes the
            // link it opened.
            // The target follows a space, but none where what comes before
            // it already parts it from the word before: text that ends in a
            // space or a line break, a hard break, or the piece's start. A
            // link of no text after `a ` is `a url`. A space at the piece's
            // edge is one a part leaves out. The piece is bare, its marks,
            // code and rules gone, and neither end of a link is kept here,
            // so what comes before is text, a break or nothing.
            Event::End(End::Link) => {
                if let Some((url, text)) = link.take()
                    && text != url
                {
                    let joined = matches!(
                        events.last(),
                        Some(Event::Text(before)) if !before.ends_with([' ', '\n'])
                    );
                    let space = if joined { " " } else { "" };
                    events.push(Event::Text(format!("{space}{url}")));
                }
            }
            event => {
                if let Some((_, text)) = &mut link {
                    text.push_str(shown(event));
                }
                events.push(event.clone());
            }
        }
    }
    linked.then(|| Piece {
        before: piece.before.clone(),
        events,
        after: piece.after.clone(),
        at: piece.at,
        joins: Vec::new(),
    })
}

/// Takes the language off `piece` where it is a whole code block that
/// names one, and a line of it does not fit with the language named, so
/// that every part of it can be fenced alike. Says whether it did.
fn unlabelled(profile: &Profile, piece: &mut Piece, test: Fits<'_>) -> bool {
    let [
        Event::Start(Tag::Code(label)),
        Event::Text(code),
        Event::End(End::Code),
    ] = piece.events.as_mut_slice()
    else {
        return false;
    };
    if label.is_empty() {
        return false;
    }
    let fits = code.split('\n').all(|line| {
        let events = [
            Event::Start(Tag::Code(label.clone())),
            Event::Text(line.to_owned()),
            Event::End(End::Code),
        ];
        let message = render(profile, &piece.before, events.iter(), &piece.after);
        anywhere(test, &message)
    });
    if fits {
        return false;
    }
    label.clear();
    true
}

/// The places of `level` in `piece`, each where a cut leaves a step on
/// either side of it, or none.
fn cut(piece: &Piece, level: Level) -> Vec<Place> {
    match level {
        Level::Blocks => {
            let leaves = piece.events.iter().map(Event::is_leaf);
            showing(&blocks(piece), leaves)
                .into_iter()
                .map(|event| Place { event, byte: 0 })
                .collect()
        }
        level => located(piece, &places(piece, level)),
    }
}

/// `piece`, which does not fit, cut at `places`, the places of one level
/// in it, into runs of what lies between them, in order: each the longest
/// from where the last one ends that fits as `fits` says, with the places
/// within it as its joins, or what lies between two places alone where
/// even that does not fit, to be cut finer.
///
/// What fits is found by [`longest`], so a piece is written out to be
/// measured about twice for each run, however many places it has, and
/// what lies between two places is a piece of its own only where it is cut
/// finer. What fits together, each part of it fits by itself, so the runs
/// are packed as the pieces between every place would be.
fn gathered(piece: &Piece, places: &[Place], fits: &dyn Fn(&Piece) -> bool) -> Vec<Piece> {
    let end = Place::end(&piece.events);
    // Where each of what lies between two places ends.
    let ends: Vec<Place> = places.iter().copied().chain([end]).collect();
    let mut runs = Vec::new();
    let mut from = Place::default();
    let mut before = piece.before.clone();
    let mut done = 0;
    while let Some(left) = ends.get(done..).filter(|left| !left.is_empty()) {
        let run = |count: usize| {
            let to = left.get(count.saturating_sub(1)).copied().unwrap_or(end);
            slice(piece, before.clone(), from, to)
        };
        let count = longest(left.len(), &|count: usize| fits(&run(count)));
        let taken = count.max(1);
        let mut found = run(taken);
        found.joins = left
            .get(..taken.saturating_sub(1))
            .unwrap_or_default()
            .iter()
            .map(|place| place.after(from))
            .collect();
        from = left.get(taken.saturating_sub(1)).copied().unwrap_or(end);
        before.clone_from(&found.after);
        done = done.saturating_add(taken);
        runs.push(found);
    }
    runs
}

/// The steps of `piece` from `from` to `to`, within the elements of
/// `before`, which are those open at `from`, as a piece.
fn slice(piece: &Piece, before: Vec<Open>, from: Place, to: Place) -> Piece {
    let mut after = before.clone();
    let mut events = Vec::new();
    let within = piece
        .events
        .iter()
        .enumerate()
        .take(to.event.saturating_add(1))
        .skip(from.event);
    for (index, event) in within {
        let start = if index == from.event { from.byte } else { 0 };
        let stop = (index == to.event).then_some(to.byte);
        let part = |text: &String| {
            let stop = stop.unwrap_or(text.len());
            text.get(start..stop).unwrap_or_default().to_owned()
        };
        let event = match (event, stop) {
            (_, Some(0)) => break,
            (Event::Text(text), _) => Event::Text(part(text)),
            (Event::Code(text), _) => Event::Code(part(text)),
            (event, _) => event.clone(),
        };
        replay(&mut after, &event);
        events.push(event);
    }
    Piece {
        before,
        events,
        after,
        at: piece.at,
        joins: Vec::new(),
    }
}

/// `piece` cut at each of `places`, in order, leaving out what is empty
/// between two of them.
fn apart(piece: &Piece, places: &[Place]) -> Vec<Piece> {
    let end = Place::end(&piece.events);
    let mut pieces = Vec::new();
    let mut from = Place::default();
    let mut before = piece.before.clone();
    for &to in places.iter().chain([&end]) {
        let between = slice(piece, before.clone(), from, to);
        if !between.events.is_empty() {
            before.clone_from(&between.after);
            pieces.push(between);
        }
        from = to;
    }
    pieces
}

/// Where in `piece` a block may be cut from the next: before each block
/// or rule that comes after a step other than an opening one, at the
/// shallowest depth any of them is at.
///
/// The steps of a flow are blocks, each with its inline steps in a block
/// of its own, so a block or a rule that is not the first of its element
/// comes right after a block's end or a rule: the place is after the
/// steps that close the first and before those that open the second. One
/// that is the first of its element comes right after the step that opens
/// that element, and a cut there would leave the opening step with
/// nothing in it, so it is no place: a list item of two paragraphs is cut
/// between them, not between the item and its first.
fn blocks(piece: &Piece) -> Vec<usize> {
    let mut depth = piece.before.len();
    let mut places: Vec<(usize, usize)> = Vec::new();
    let mut previous: Option<&Event> = None;
    for (index, event) in piece.events.iter().enumerate() {
        let opens = matches!(event, Event::Start(_));
        let starts = matches!(event, Event::Start(tag) if block(tag)) || *event == Event::Rule;
        let after_open = previous.is_none_or(|previous| matches!(previous, Event::Start(_)));
        if starts && !after_open {
            places.push((index, depth));
        }
        if opens {
            depth = depth.saturating_add(1);
        } else if matches!(event, Event::End(_)) {
            depth = depth.saturating_sub(1);
        }
        previous = Some(event);
    }
    let shallowest = places.iter().map(|(_, depth)| *depth).min();
    places
        .into_iter()
        .filter(|(_, depth)| Some(*depth) == shallowest)
        .map(|(index, _)| index)
        .collect()
}

/// Whether `tag` opens a block.
const fn block(tag: &Tag) -> bool {
    matches!(
        tag,
        Tag::Paragraph
            | Tag::Heading(_)
            | Tag::Quote
            | Tag::List { .. }
            | Tag::Item(_)
            | Tag::Code(_)
    )
}

/// Those of `cuts`, the places of steps in order, that leave something
/// shown on each side, where `leaves` says of each step whether it shows
/// something. The steps are walked once, however many places before one
/// that shows are passed over, as in a list of many empty items.
fn showing(cuts: &[usize], leaves: impl Iterator<Item = bool>) -> Vec<usize> {
    let mut accepted = Vec::new();
    let mut cuts = cuts.iter().copied().peekable();
    let mut shown = false;
    for (index, leaf) in leaves.enumerate() {
        if cuts.next_if_eq(&index).is_some() && shown {
            accepted.push(index);
            shown = false;
        }
        shown = shown || leaf;
    }
    if !shown {
        accepted.pop();
    }
    accepted
}

/// What a step shows, as the cuts within a piece count it: its text, and a
/// line's end for a break or a rule.
fn shown(event: &Event) -> &str {
    match event {
        Event::Text(text) | Event::Code(text) => text,
        Event::Break | Event::Rule => "\n",
        Event::Start(_) | Event::End(_) => "",
    }
}

/// The places of `level` in what `piece` shows, in bytes from its start:
/// after a line's end, after the spaces before a word, between two
/// graphemes, or, as a last resort, between two characters. A place is
/// always between two graphemes but at that last level, never at the start
/// or the end, and never within a link.
fn places(piece: &Piece, level: Level) -> Vec<usize> {
    let mut text = String::new();
    let mut links: Vec<(usize, usize)> = Vec::new();
    for event in &piece.events {
        match event {
            Event::Start(Tag::Link(_)) => links.push((text.len(), usize::MAX)),
            Event::End(End::Link) => {
                if let Some(link) = links.last_mut() {
                    link.1 = text.len();
                }
            }
            event => text.push_str(shown(event)),
        }
    }
    let bytes = text.as_bytes();
    // Where each character or grapheme starts but the first, which starts
    // the piece, where no cut is.
    let starts: Vec<usize> = match level {
        Level::Characters => text.char_indices().skip(1).map(|(at, _)| at).collect(),
        _ => {
            let mut ends: Vec<usize> = grapheme::ends(&text).collect();
            // The last ends the piece, where no cut is either.
            ends.pop();
            ends
        }
    };
    let starts = starts.into_iter().filter(|&at| {
        let before = bytes.get(at.saturating_sub(1)).copied();
        match level {
            Level::Lines => before == Some(b'\n'),
            Level::Words => before == Some(b' ') && bytes.get(at) != Some(&b' '),
            Level::Blocks | Level::Graphemes | Level::Characters => true,
        }
    });
    outside(starts, links.into_iter()).collect()
}

/// Those of `places` that are within none of `links`, each its start and
/// its end: a place at either edge of a link is not within it. Both are in
/// order and no two links overlap, so a link that ends at or before one
/// place is passed for every later one, and each is walked once: a line of
/// many links takes time in proportion to its length.
fn outside(
    places: impl Iterator<Item = usize>,
    links: impl Iterator<Item = (usize, usize)>,
) -> impl Iterator<Item = usize> {
    let mut links = links.peekable();
    places.filter(move |&at| {
        while links.next_if(|&(_, end)| end <= at).is_some() {}
        links.peek().is_none_or(|&(start, _)| at <= start)
    })
}

/// Where in the steps of `piece` each of `cuts` is, in bytes of what it
/// shows, in order. A cut where one step ends and another starts goes
/// after the steps that close elements and before those that open them.
fn located(piece: &Piece, cuts: &[usize]) -> Vec<Place> {
    let mut found = Vec::with_capacity(cuts.len());
    let mut cuts = cuts.iter().copied().peekable();
    let mut offset = 0;
    for (event, step) in piece.events.iter().enumerate() {
        let length = shown(step).len();
        if !matches!(step, Event::End(_)) && cuts.next_if_eq(&offset).is_some() {
            found.push(Place { event, byte: 0 });
        }
        if matches!(step, Event::Text(_) | Event::Code(_)) {
            while let Some(cut) = cuts.next_if(|&cut| cut < offset.saturating_add(length)) {
                let byte = cut.saturating_sub(offset);
                found.push(Place { event, byte });
            }
        }
        offset = offset.saturating_add(length);
    }
    found
}

/// `piece` cut at each of `cuts`, in bytes of what it shows, as
/// [`located`] places them.
fn at_text(piece: &Piece, cuts: &[usize]) -> Vec<Piece> {
    apart(piece, &located(piece, cuts))
}

/// `piece` cut after the first `count` of the runs it was gathered of:
/// what comes before, and what is left.
fn split(piece: &Piece, count: usize) -> (Piece, Piece) {
    let joins = &piece.joins;
    let at = joins
        .get(count.saturating_sub(1))
        .copied()
        .unwrap_or_else(|| Place::end(&piece.events));
    let mut head = slice(piece, piece.before.clone(), Place::default(), at);
    head.joins = joins
        .get(..count.saturating_sub(1))
        .unwrap_or_default()
        .to_vec();
    let end = Place::end(&piece.events);
    let mut tail = slice(piece, head.after.clone(), at, end);
    tail.joins = joins
        .get(count..)
        .unwrap_or_default()
        .iter()
        .map(|place| place.after(at))
        .collect();
    (head, tail)
}

/// How many units a piece is packed as: one, and one more for each join.
fn units(piece: &Piece) -> usize {
    piece.joins.len().saturating_add(1)
}

/// The first `count` units of `pieces`, as packing counts them, written as
/// one message, with how many of `pieces` it holds whole and what is left
/// of the one it ends within.
fn first(profile: &Profile, pieces: &[Piece], count: usize) -> (Message, usize, Option<Piece>) {
    let mut whole = 0_usize;
    let mut within = count;
    for piece in pieces {
        let size = units(piece);
        if within < size {
            break;
        }
        within = within.saturating_sub(size);
        whole = whole.saturating_add(1);
    }
    let cut = pieces
        .get(whole)
        .filter(|_| within > 0)
        .map(|piece| split(piece, within));
    let mut held: Vec<&Piece> = pieces.get(..whole).unwrap_or_default().iter().collect();
    held.extend(cut.as_ref().map(|(head, _)| head));
    let message = run(profile, &held);
    (message, whole, cut.map(|(_, tail)| tail))
}

/// `pieces` packed into parts, as many to a part as fit it: the first part
/// as `test` holds a first part to, and every later one as it holds a later
/// one to.
///
/// A part is counted in units: a piece, or each of the runs a gathered
/// piece holds, so a part may end within a gathered piece, as it would
/// between the pieces it was gathered of. A part that would show nothing is
/// left out.
fn pack(profile: &Profile, mut pieces: Vec<Piece>, test: Fits<'_>) -> Vec<Message> {
    let mut parts = Vec::new();
    let mut left = pieces
        .iter()
        .map(units)
        .fold(0_usize, usize::saturating_add);
    let mut start = 0;
    while let Some(rest) = pieces.get(start..).filter(|rest| !rest.is_empty()) {
        let part = if parts.is_empty() {
            Part::First
        } else {
            Part::Later
        };
        let fits = |count: usize| test(&first(profile, rest, count).0, part);
        let count = longest(left, &fits).max(1);
        let (message, whole, tail) = first(profile, rest, count);
        // Spaces with no room beside what is around them are what a cut leaves
        // at an edge: a message of nothing, which no service takes.
        if !message.body.is_empty() {
            parts.push(message);
        }
        start = start.saturating_add(whole);
        if let Some(tail) = tail
            && let Some(cut) = pieces.get_mut(start)
        {
            *cut = tail;
        }
        left = left.saturating_sub(count);
    }
    parts
}

/// The most of `available` units for which `fits` holds, where it holds
/// for every count up to one it fails at, as a bound does; none where it
/// holds for not even one.
///
/// It is how a text's parts are packed, for a caller that packs something
/// else beside them, such as the people a message names. The count is
/// found by doubling, then halving, so `fits` is asked of at most about
/// twice what fits, and about twice for each binary digit of the answer: a
/// caller whose test writes what it measures writes little that it does
/// not send.
///
/// ```
/// use lunarlight_markdown::chat::longest;
///
/// let names = ["ann", "bob", "cleo", "dan"];
/// let within = |count: usize| names.iter().take(count).map(|name| name.len()).sum::<usize>() <= 10;
/// assert_eq!(longest(names.len(), &within), 3);
/// ```
#[must_use]
pub fn longest(available: usize, fits: &dyn Fn(usize) -> bool) -> usize {
    let mut good = 0;
    let mut bad = None;
    for doubling in 0..usize::BITS {
        if good == available {
            break;
        }
        let probe = good.saturating_add(1 << doubling).min(available);
        if fits(probe) {
            good = probe;
        } else {
            bad = Some(probe);
            break;
        }
    }
    let Some(mut bad) = bad else {
        return good;
    };
    for _ in 0..usize::BITS {
        if bad.saturating_sub(good) <= 1 {
            break;
        }
        let middle = good.saturating_add((bad.saturating_sub(good)) / 2);
        if fits(middle) {
            good = middle;
        } else {
            bad = middle;
        }
    }
    good
}

#[cfg(test)]
mod tests;
