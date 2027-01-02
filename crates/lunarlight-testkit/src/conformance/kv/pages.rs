//! What every key-value store does when its keys are read a page at a time.
//!
//! A store pages in an order of its own, and may answer a page of fewer
//! keys than it was asked for, so no case names the keys of one page. Each
//! reads a listing to its end and holds the store to what the port
//! promises of all of it: every key once, no page longer than was asked
//! for, one order whatever the size, and an end.

use std::collections::BTreeSet;

use lunarlight_store::{Cursor, FailedKind, Kv, Page, PageSize};

use super::{Failure, cleared, ensure, made, under};

/// The most pages a case reads of one listing before it says the listing
/// has no end: several times what its keys fill, asked for one at a time.
const MOST_PAGES: usize = 48;

/// How many keys lie under the prefix [`reads_a_page_alone`] reads by pages
/// of [`ALONE`]: several pages of them, so that a store that reads them all
/// for one is far past what a page may read.
const MANY: usize = 14;

/// How many keys each page of [`reads_a_page_alone`] is asked for.
const ALONE: usize = 4;

/// Each page of the listing under `prefix` from `after` on, `size` keys at
/// a time, to the page with no cursor.
async fn walked<K: Kv>(
    kv: &K,
    prefix: &[String],
    mut after: Option<Cursor>,
    size: PageSize,
) -> Result<Vec<Page>, Failure> {
    let mut pages = Vec::new();
    for _ in 0..MOST_PAGES {
        let page = kv.page(prefix, after.take(), size).await?;
        ensure(
            page.keys.len() <= size.get(),
            "a page holds more keys than it was asked for",
        )?;
        after.clone_from(&page.next);
        pages.push(page);
        if after.is_none() {
            return Ok(pages);
        }
    }
    Err(Failure::new("a listing went on past every key it holds"))
}

/// The keys of the listing under `prefix` from `after` on, in the order
/// they were answered, none of them twice.
async fn listed<K: Kv>(
    kv: &K,
    prefix: &[String],
    after: Option<Cursor>,
    size: usize,
) -> Result<Vec<Vec<String>>, Failure> {
    let pages = walked(kv, prefix, after, PageSize::new(size)?).await?;
    let keys: Vec<Vec<String>> = pages.into_iter().flat_map(|page| page.keys).collect();
    let once: BTreeSet<&Vec<String>> = keys.iter().collect();
    ensure(
        once.len() == keys.len(),
        "a key was answered on more than one page",
    )?;
    Ok(keys)
}

/// Makes each of `keys` under `root`, and answers them.
async fn stocked<K: Kv>(
    kv: &K,
    root: &[String],
    keys: &[&[&str]],
) -> Result<Vec<Vec<String>>, Failure> {
    let keys: Vec<Vec<String>> = keys.iter().map(|parts| under(root, parts)).collect();
    for key in &keys {
        made(kv, key, b"1").await?;
    }
    Ok(keys)
}

/// The cursor of the first page under `prefix`, which holds fewer keys
/// than lie under it, with the keys of that page.
async fn begun<K: Kv>(
    kv: &K,
    prefix: &[String],
    size: usize,
) -> Result<(Vec<Vec<String>>, Cursor), Failure> {
    let first = kv.page(prefix, None, PageSize::new(size)?).await?;
    match first.next {
        Some(cursor) => Ok((first.keys, cursor)),
        None => Err(Failure::new(
            "a listing ended before every key under the prefix was answered",
        )),
    }
}

/// The prefix itself is a key, and it is not under itself.
pub(super) async fn a_prefix_with_nothing_under_it_pages_no_key<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let root = cleared(kv, "paged-empty").await?;
    made(kv, &root, b"itself").await?;
    for size in [1, 3] {
        ensure(
            listed(kv, &root, None, size).await?.is_empty(),
            "a prefix with nothing under it paged a key",
        )?;
    }
    Ok(())
}

/// Five keys, read by pages of fewer, of one fewer, of as many, of one
/// more and of the most a page holds.
pub(super) async fn the_pages_of_a_prefix_hold_each_key_under_it_once_whatever_their_size<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let root = cleared(kv, "paged").await?;
    let under_a: [&[&str]; 5] = [
        &["a", "1"],
        &["a", "2"],
        &["a", "2", "b"],
        &["a", "3"],
        &["a", "4"],
    ];
    let mut expected = stocked(kv, &root, &under_a).await?;
    stocked(kv, &root, &[&["a"], &["ab", "1"], &["b", "a", "1"]]).await?;
    let prefix = under(&root, &["a"]);
    let one_by_one = listed(kv, &prefix, None, 1).await?;
    for size in [2, 4, 5, 6, PageSize::MOST] {
        ensure(
            listed(kv, &prefix, None, size).await? == one_by_one,
            "pages of one size follow another order than pages of another",
        )?;
    }
    let mut paged = one_by_one;
    paged.sort();
    expected.sort();
    ensure(
        paged == expected,
        "the pages of a prefix are not every key under it and nothing else",
    )
}

/// A cursor is a place among the keys and not a count of them: the key a
/// page ended at is deleted, with one that was not answered yet, and a key
/// is made, and the listing goes on with every key that stayed.
pub(super) async fn a_listing_goes_on_whatever_was_deleted_and_made_between_its_pages<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let root = cleared(kv, "paged-between").await?;
    let keys = ["a", "b", "c", "d", "e"].map(|part| under(&root, &[part]));
    let mut stamps = Vec::new();
    for key in &keys {
        stamps.push(made(kv, key, b"1").await?);
    }
    let (seen, cursor) = begun(kv, &root, 2).await?;
    let unseen = keys.iter().find(|key| !seen.contains(key));
    let gone: Vec<&Vec<String>> = seen.last().into_iter().chain(unseen).collect();
    for (key, made_at) in keys.iter().zip(stamps) {
        if gone.contains(&key) {
            ensure(
                kv.delete_if(key, made_at).await?,
                "a key was not deleted at the versionstamp it was made at",
            )?;
        }
    }
    let new = under(&root, &["f"]);
    made(kv, &new, b"1").await?;
    let rest = listed(kv, &root, Some(cursor), 2).await?;
    ensure(
        !rest.iter().any(|key| seen.contains(key)),
        "a key was answered again after the page it was on",
    )?;
    let mut stayed = keys
        .iter()
        .filter(|key| !seen.contains(key) && !gone.contains(key));
    ensure(
        stayed.all(|key| rest.contains(key)),
        "a key that was there all along was left out after a deletion",
    )?;
    ensure(
        rest.iter().all(|key| keys.contains(key) || *key == new),
        "a key that was never made was answered",
    )
}

/// A cursor crosses to another request as a text, and it is a place among
/// the keys and not a turn the store keeps: the listing goes on from the
/// text as from the cursor, and a second time from where it went on first.
pub(super) async fn a_cursor_read_back_from_its_text_goes_on_where_it_stood<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let root = cleared(kv, "paged-text").await?;
    stocked(kv, &root, &[&["a"], &["b"], &["c"], &["d"]]).await?;
    let whole = listed(kv, &root, None, 4).await?;
    let (mut seen, cursor) = begun(kv, &root, 2).await?;
    let read = Cursor::read(&cursor.expose())?;
    let from_text = listed(kv, &root, Some(read), 2).await?;
    let from_cursor = listed(kv, &root, Some(cursor), 2).await?;
    ensure(
        from_text == from_cursor,
        "a listing went on from one place to other keys the second time",
    )?;
    seen.extend(from_cursor);
    ensure(
        seen == whole,
        "the pages after a cursor are not the keys that come after it",
    )
}

/// A cursor is a place in the listing of its prefix, and in no other: not
/// in a prefix beside it, not in the one above it, and not in one under it.
pub(super) async fn a_cursor_is_refused_under_another_prefix<K: Kv>(kv: &K) -> Result<(), Failure> {
    let root = cleared(kv, "paged-apart").await?;
    let keys: [&[&str]; 5] = [
        &["a", "1"],
        &["a", "1", "x"],
        &["a", "2"],
        &["b", "1"],
        &["b", "2"],
    ];
    stocked(kv, &root, &keys).await?;
    let prefix = under(&root, &["a"]);
    let (_, cursor) = begun(kv, &prefix, 1).await?;
    let one = PageSize::new(1)?;
    for other in [
        under(&root, &["b"]),
        root.clone(),
        under(&root, &["a", "1"]),
    ] {
        match kv.page(&other, Some(cursor.clone()), one).await {
            Ok(_) => {
                return Err(Failure::new(
                    "a cursor of another prefix was answered a page",
                ));
            }
            Err(refused) => ensure(
                refused.failed() == FailedKind::Refused,
                "a cursor of another prefix failed as other than a refusal",
            )?,
        }
    }
    kv.page(&prefix, Some(cursor), one).await?;
    Ok(())
}

/// A store that finds the keys under a prefix by a pattern reads `%` and
/// `_` in the prefix as any text, and one that keeps a key as a text may
/// cut it at a byte no text ends at, or sort the last character there is
/// before the first.
pub(super) async fn a_page_tells_keys_apart_whatever_bytes_their_parts_hold<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let root = cleared(kv, "paged-bytes").await?;
    let under_it: [&[&str]; 8] = [
        &["100%_", "a"],
        &["100%_", "a", "b"],
        &["100%_", "a\u{0}"],
        &["100%_", "\u{0}"],
        &["100%_", "\u{10FFFF}"],
        &["100%_", "%"],
        &["100%_", "_"],
        &["100%_", "\\"],
    ];
    let mut expected = stocked(kv, &root, &under_it).await?;
    let beside: [&[&str]; 4] = [
        &["100%_"],
        &["100xyz", "a"],
        &["100%_a", "b"],
        &["100%", "_", "a"],
    ];
    stocked(kv, &root, &beside).await?;
    let prefix = under(&root, &["100%_"]);
    expected.sort();
    for size in [2, PageSize::MOST] {
        let mut paged = listed(kv, &prefix, None, size).await?;
        paged.sort();
        ensure(
            paged == expected,
            "a key was paged under a prefix it is not under, or left out of its own",
        )?;
    }
    Ok(())
}

/// Holds a store that reads a page alone to doing so: for each page of a
/// listing it is handed no more keys than the page may hold and one past
/// them, which says whether there are more, and the pages are together
/// every key under the prefix, once.
///
/// `read` answers how many entries the store has been handed so far by
/// what it runs over: a fake that counts them, as what a store reads does
/// not show in what it answers. A store that cuts its pages from all its
/// keys, as [`Page::cut`] does, is as right a store and fails this, so it
/// is no case of [`kv_conformance`](super::kv_conformance).
///
/// # Errors
///
/// What the store read past a page, or left out of its pages, or that
/// `read` counts something else; and the store's own error.
pub async fn reads_a_page_alone<K: Kv>(kv: &K, read: impl Fn() -> usize) -> Result<(), Failure> {
    let root = cleared(kv, "paged-alone").await?;
    made(kv, &root, b"itself").await?;
    let mut expected = Vec::new();
    for at in 0..MANY {
        let key = under(&root, &[&format!("{at:02}")]);
        made(kv, &key, b"1").await?;
        expected.push(key);
    }
    let size = PageSize::new(ALONE)?;
    let begun = read();
    let (mut paged, mut after) = (Vec::new(), None);
    for _ in 0..MOST_PAGES {
        let before = read();
        let page = kv.page(&root, after, size).await?;
        ensure(
            read().saturating_sub(before) <= ALONE.saturating_add(1),
            "a page read more keys than it may hold and one past them",
        )?;
        paged.extend(page.keys);
        after = page.next;
        if after.is_none() {
            break;
        }
    }
    ensure(
        read().saturating_sub(begun) >= MANY,
        "the count is not of what the store read",
    )?;
    paged.sort();
    ensure(
        paged == expected,
        "the pages read alone are not every key under the prefix, once",
    )
}
