//! What every store of whole objects by key does.

use std::time::SystemTime;

use lunarlight_files::{FilesErrorKind, Keys, Objects, ObjectsError};

use super::{Failure, ensure, together};

mod parted;
mod ranged;

pub use parted::parted_conformance;
pub use ranged::ranged_conformance;

crate::suite! {
    /// What every [`Objects`] does: it reads an object back whole as it was
    /// put, or refuses one larger than the read's bound, puts one whole in
    /// place of another, answers nothing at a key that holds none, takes one
    /// away, and gives a `/` in a key no meaning. Of several that put an
    /// object where there is none at once, one does. It tells when an object
    /// was put, and names the keys below a prefix in the order of their
    /// bytes, after any text, held or not, with those below a `/` named
    /// once where it is not asked to go deep.
    ///
    /// A store with no write that an object already there refuses, one that
    /// tells no time and one that names no keys refuses the call as
    /// [`FilesErrorKind::Unsupported`] and passes, where the refusal changed
    /// nothing. That an answer names as many keys as it likes is no matter
    /// to the suite: it asks on.
    ///
    /// Each case keeps to keys that begin with
    /// `lunarlight-conformance/objects-<case>/` and takes away first what a
    /// run before left at them, so a bucket that outlives the run is run
    /// again as it is.
    pub fn objects_conformance<O: Objects>:
        an_object_is_read_back_whole_or_refused_as_too_large,
        a_key_that_holds_nothing_answers_nothing,
        a_put_replaces_an_object_whole_and_a_deleted_one_is_gone,
        a_slash_in_a_key_has_no_meaning,
        of_several_putting_where_nothing_is_at_once_one_does,
        when_an_object_was_put_is_told_and_does_not_go_back,
        keys_are_named_in_the_order_of_their_bytes_after_any_text,
        the_keys_below_a_slash_are_named_once_where_it_does_not_go_deep,
}

/// Contents no text holds, so a store that keeps them as text fails.
const CONTENTS: [u8; 6] = [0, 0xff, b'\n', 0x80, b'\r', 0];

/// The key `rest` of the case `name`.
fn key(name: &str, rest: &str) -> String {
    format!("lunarlight-conformance/objects-{name}/{rest}")
}

/// Whether `answer` is a refusal for `reason`.
fn refused<T>(answer: &Result<T, ObjectsError>, reason: FilesErrorKind) -> bool {
    answer.as_ref().err().map(ObjectsError::reason) == Some(reason)
}

/// What `at` holds, read with a bound it fits in.
async fn held<O: Objects>(objects: &O, at: &str) -> Result<Option<Vec<u8>>, ObjectsError> {
    objects.get(at, 1 << 30).await
}

/// An object cut short at the bound is one the caller takes for whole.
async fn an_object_is_read_back_whole_or_refused_as_too_large<O: Objects>(
    objects: &O,
) -> Result<(), Failure> {
    let at = key("read", "kept");
    objects.put(&at, CONTENTS.to_vec()).await?;
    ensure(
        objects.exists(&at).await?,
        "an object put was not told to be there",
    )?;
    let fits = u64::try_from(CONTENTS.len())?;
    ensure(
        objects.get(&at, fits).await?.as_deref() == Some(&CONTENTS[..]),
        "an object as large as the bound was not read back as it was put",
    )?;
    ensure(
        refused(
            &objects.get(&at, fits.saturating_sub(1)).await,
            FilesErrorKind::TooLarge,
        ),
        "an object larger than the bound was not refused as too large",
    )?;
    objects.put(&at, Vec::new()).await?;
    ensure(
        objects.get(&at, 0).await?.as_deref() == Some(&[][..]),
        "an empty object was not read with a bound of nothing",
    )
}

async fn a_key_that_holds_nothing_answers_nothing<O: Objects>(objects: &O) -> Result<(), Failure> {
    let at = key("absent", "never-put");
    ensure(
        held(objects, &at).await?.is_none(),
        "an object never put was read",
    )?;
    ensure(
        !objects.exists(&at).await?,
        "an object never put was told to be there",
    )?;
    let told = objects.modified(&at).await;
    ensure(
        refused(&told, FilesErrorKind::Unsupported) || told?.is_none(),
        "an object never put was told a time it was",
    )?;
    objects
        .delete(&at)
        .await
        .map_err(|_| Failure::new("a delete of a key that holds nothing was refused"))
}

async fn a_put_replaces_an_object_whole_and_a_deleted_one_is_gone<O: Objects>(
    objects: &O,
) -> Result<(), Failure> {
    let at = key("replaced", "kept");
    objects.put(&at, b"the first and longer".to_vec()).await?;
    objects.put(&at, b"second".to_vec()).await?;
    ensure(
        held(objects, &at).await?.as_deref() == Some(b"second"),
        "an object holds other bytes than the put that replaced it",
    )?;
    objects.delete(&at).await?;
    ensure(
        held(objects, &at).await?.is_none() && !objects.exists(&at).await?,
        "an object deleted is there still",
    )
}

/// A store that takes `a/` for a directory loses an object for what stands
/// below it, or refuses it.
async fn a_slash_in_a_key_has_no_meaning<O: Objects>(objects: &O) -> Result<(), Failure> {
    let (below, above) = (key("slash", "a/b"), key("slash", "a/"));
    objects.delete(&above).await?;
    objects.put(&below, b"below".to_vec()).await?;
    ensure(
        !objects.exists(&above).await?,
        "a key that ends in a slash was there for an object below it",
    )?;
    objects.put(&above, b"above".to_vec()).await?;
    ensure(
        held(objects, &above).await?.as_deref() == Some(b"above")
            && held(objects, &below).await?.as_deref() == Some(b"below"),
        "a key that ends in a slash and one below it do not each hold their own",
    )?;
    objects.delete(&above).await?;
    ensure(
        held(objects, &below).await?.as_deref() == Some(b"below"),
        "an object below a key that ends in a slash went with it",
    )
}

/// Two that each look and then put both find nothing and both put: the
/// store decides in one step, or an object is lost.
async fn of_several_putting_where_nothing_is_at_once_one_does<O: Objects>(
    objects: &O,
) -> Result<(), Failure> {
    let at = key("put-absent", "kept");
    objects.delete(&at).await?;
    let puts = (0_u8..4).map(|putter| objects.put_absent(&at, vec![putter]));
    let answers = together(puts).await;
    if answers
        .iter()
        .any(|answer| refused(answer, FilesErrorKind::Unsupported))
    {
        return ensure(
            !objects.exists(&at).await?,
            "a put refused as unsupported put its object",
        );
    }
    let mut put = Vec::new();
    for (putter, answer) in (0_u8..4).zip(answers) {
        if answer? {
            put.push(putter);
        }
    }
    ensure(
        put.len() == 1,
        "of several that put an object at once, not exactly one was answered that it did",
    )?;
    ensure(
        held(objects, &at).await?.as_deref() == Some(&put[..]),
        "an object put at once holds other bytes than those of the one that put it",
    )
}

async fn when_an_object_was_put_is_told_and_does_not_go_back<O: Objects>(
    objects: &O,
) -> Result<(), Failure> {
    let at = key("modified", "kept");
    objects.put(&at, b"first".to_vec()).await?;
    let first = objects.modified(&at).await;
    if refused(&first, FilesErrorKind::Unsupported) {
        return Ok(());
    }
    let first: Option<SystemTime> = first?;
    ensure(first.is_some(), "an object was told no time it was put")?;
    objects.put(&at, b"second".to_vec()).await?;
    ensure(
        first <= objects.modified(&at).await?,
        "an object put again was told an earlier time than before",
    )
}

/// What a case about a listing holds, in the order a listing names it: that
/// of the bytes of the keys, in which `.` sorts before `/`.
const HELD: [&str; 5] = ["a", "a.b", "a/b", "a/c", "b"];

/// More answers than a listing of [`HELD`] takes, however few keys each
/// names.
const MOST_ANSWERS: usize = 16;

/// Puts an object at each key of [`HELD`] of the case `name`, the last first.
async fn grown<O: Objects>(objects: &O, name: &str) -> Result<(), ObjectsError> {
    for rest in HELD.iter().rev() {
        objects.put(&key(name, rest), b"held".to_vec()).await?;
    }
    Ok(())
}

/// Every key and prefix of the case `name` that begins with `prefix` and sorts
/// after `after`, each without what every key of the case begins with, asked
/// on until the store says it is done.
async fn listed<O: Objects>(
    objects: &O,
    name: &str,
    (prefix, after): (&str, &str),
    deep: bool,
) -> Result<(Vec<String>, Vec<String>), Failure> {
    let above = key(name, "");
    let bare = |named: &[String]| -> Vec<String> {
        let bare = |key: &String| key.strip_prefix(&above).unwrap_or(key).to_owned();
        named.iter().map(bare).collect()
    };
    let prefix = key(name, prefix);
    let mut after = if after.is_empty() {
        String::new()
    } else {
        key(name, after)
    };
    let (mut keys, mut prefixes) = (Vec::new(), Vec::new());
    for _ in 0..MOST_ANSWERS {
        let answer: Keys = objects.list(&prefix, &after, deep).await?;
        keys.extend(bare(answer.keys()));
        prefixes.extend(bare(answer.prefixes()));
        let Some(more) = answer.more() else {
            // A store may name again a prefix it was asked to go on after.
            prefixes.dedup();
            return Ok((keys, prefixes));
        };
        more.clone_into(&mut after);
    }
    Err(Failure::new("a listing did not end"))
}

/// A key left out is a file nobody finds, and one named out of order is where
/// a walk that goes on from it starts wrong.
async fn keys_are_named_in_the_order_of_their_bytes_after_any_text<O: Objects>(
    objects: &O,
) -> Result<(), Failure> {
    grown(objects, "listed").await?;
    let first = objects.list(&key("listed", ""), "", true).await;
    if refused(&first, FilesErrorKind::Unsupported) {
        return Ok(());
    }
    let asked: [((&str, &str), &[&str], &str); 5] = [
        (
            ("", ""),
            &HELD,
            "a listing names other than every key below its prefix, in order",
        ),
        (
            ("a", ""),
            &["a", "a.b", "a/b", "a/c"],
            "a listing below a part of a name names other than the keys that begin with it",
        ),
        (
            ("", "a/b"),
            &["a/c", "b"],
            "a listing after a key names other than the keys after it",
        ),
        (
            ("", "a/bb"),
            &["a/c", "b"],
            "a listing after what is no key names other than the keys after it",
        ),
        (("never", ""), &[], "a listing of nothing names something"),
    ];
    for (within, names, otherwise) in asked {
        let (keys, prefixes) = listed(objects, "listed", within, true).await?;
        ensure(keys == names, otherwise)?;
        ensure(
            prefixes.is_empty(),
            "a listing that goes deep names a prefix",
        )?;
    }
    Ok(())
}

async fn the_keys_below_a_slash_are_named_once_where_it_does_not_go_deep<O: Objects>(
    objects: &O,
) -> Result<(), Failure> {
    grown(objects, "rolled").await?;
    let first = objects.list(&key("rolled", ""), "", false).await;
    if refused(&first, FilesErrorKind::Unsupported) {
        return Ok(());
    }
    let (keys, prefixes) = listed(objects, "rolled", ("", ""), false).await?;
    ensure(
        keys == ["a", "a.b", "b"],
        "a listing that does not go deep names other than the keys with no slash after its prefix",
    )?;
    ensure(
        prefixes == ["a/"],
        "a listing that does not go deep does not name once what the keys below a slash begin with",
    )?;
    // The prefix itself may be named again, for the keys below it.
    let (keys, _) = listed(objects, "rolled", ("", "a/"), false).await?;
    ensure(
        keys == ["b"],
        "a listing after a prefix names other than the keys after it",
    )?;
    let (keys, prefixes) = listed(objects, "rolled", ("a/", ""), false).await?;
    ensure(
        keys == ["a/b", "a/c"] && prefixes.is_empty(),
        "a listing below a prefix names other than the keys below it",
    )
}

#[cfg(test)]
mod tests;
