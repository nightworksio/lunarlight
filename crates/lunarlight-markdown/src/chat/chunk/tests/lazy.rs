//! A cut looked for only where a part may end answers as a cut tried at every
//! place does.

use super::*;
use crate::chat::chunk::cut as places;

/// What `chunk` answers where each piece that does not fit is cut at every
/// place of the coarsest level that splits it, and each piece that fits is
/// a unit of its own in packing: what cutting lazily is to answer too.
fn eager(profile: &Profile, markdown: &str, test: Fits<'_>) -> Result<Vec<Message>, Error> {
    let blocks = events::read(markdown, profile)?;
    let fits = |piece: &Piece| {
        let message = render(profile, &piece.before, piece.events.iter(), &piece.after);
        anywhere(test, &message)
    };
    let mut units = Vec::new();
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
            units.push(piece);
            continue;
        }
        if unlabelled(profile, &mut piece, test) {
            pending.push(piece);
            continue;
        }
        let finer = LEVELS
            .into_iter()
            .map(|level| apart(&piece, &places(&piece, level)))
            .find(|finer| finer.len() > 1);
        if let Some(finer) = finer {
            pending.extend(finer.into_iter().rev());
        } else if profile.last == LastResort::Cut {
            match last_resort(&piece) {
                Some(resorted) => pending.extend(resorted.into_iter().rev()),
                None => units.push(piece),
            }
        } else {
            return Err(Error::new(
                Kind::TooNarrow { limit: None },
                markdown,
                piece.at,
            ));
        }
    }
    let mut parts = pack(profile, units, test);
    if parts.is_empty() {
        parts.push(crate::chat::write(profile, std::iter::empty()));
    }
    Ok(parts)
}

/// Holds what `chunk` answers for `markdown` to what [`eager`] does.
fn as_eager(profile: &Profile, markdown: &str, test: Fits<'_>) {
    let lazy = chunk(profile, markdown, test, None);
    let eager = eager(profile, markdown, test);
    match (lazy, eager) {
        (Ok(lazy), Ok(eager)) => assert_eq!(lazy, eager, "{markdown:?}"),
        (Err(lazy), Err(eager)) => assert_eq!(lazy.at(), eager.at(), "{markdown:?}"),
        (lazy, eager) => panic!("{markdown:?}: {lazy:?} against {eager:?}"),
    }
}

#[test]
fn a_lazy_cut_answers_as_a_cut_at_every_place_does() {
    let mut seed = Seeded::new(0x5EED_CAFE_F00D_0001);
    for _ in 0..200 {
        let paragraphs = paragraphs(&mut seed);
        let first = usize::try_from(seed.number() % 120 + 8).unwrap();
        let rest = usize::try_from(seed.number() % 120 + 8).unwrap();
        let quoted = seed.number().is_multiple_of(2);
        let markdown = paragraphs
            .iter()
            .map(|words| {
                let line = words.join(if quoted { "\n" } else { " " });
                if quoted { format!("> - {line}") } else { line }
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        for profile in all() {
            for last in [LastResort::Refuse, LastResort::Cut] {
                let profile = room(profile, first, rest).last_resort(last);
                as_eager(&profile, &markdown, &|message, part| {
                    profile.fits(message, part)
                });
            }
        }
    }
}

#[test]
fn a_lazy_cut_of_a_hostile_text_answers_as_a_cut_at_every_place_does() {
    let mut seed = Seeded::new(0x0DDB_1A5E_5BAD_0002);
    for _ in 0..200 {
        let markdown = lunarlight_testkit::inert::hostile(&mut seed, 16);
        let first = usize::try_from(seed.number() % 64 + 8).unwrap();
        let rest = usize::try_from(seed.number() % 64 + 8).unwrap();
        for profile in all() {
            for last in [LastResort::Refuse, LastResort::Cut] {
                let profile = room(profile, first, rest).last_resort(last);
                as_eager(&profile, &markdown, &|message, part| {
                    profile.fits(message, part)
                });
            }
        }
    }
}

#[test]
fn a_part_may_end_within_what_was_gathered_as_one() {
    // Each word fits by itself where a part is 9, and two together; the
    // first part, of 14, takes a word more than a run of two.
    let markdown = "aaaa bbbb cccc dddd eeee";
    let profile = room(plain(), 14, 9);
    assert_eq!(cut(markdown, &profile), ["aaaa bbbb cccc", "dddd eeee"]);
    as_eager(&profile, markdown, &|message, part| {
        profile.fits(message, part)
    });
    // A paragraph cut after one that fits whole: its first run goes with it.
    let markdown = "x\n\nwwww aaaa bbbb cccc dddd";
    as_eager(&profile, markdown, &|message, part| {
        profile.fits(message, part)
    });
}
