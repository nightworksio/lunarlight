//! What every store that answers a range of an object does.

use lunarlight_files::{FilesErrorKind, Objects, RangedObjects};

use super::super::{Failure, ensure};
use super::{key, refused};

crate::suite! {
    /// What every [`RangedObjects`] does, asked beside the [`Objects`] it is:
    /// it tells an object's length and a tag that another object put in its
    /// place has not, answers every byte of a range and no other, and refuses
    /// a range of an object that was replaced or is gone as
    /// [`FilesErrorKind::Changed`], so the pieces of two are never joined.
    ///
    /// The cases keep to keys that begin with
    /// `lunarlight-conformance/objects-ranged-`, as those of
    /// [`objects_conformance`](super::objects_conformance) keep to theirs.
    pub fn ranged_conformance<O: Objects + RangedObjects>:
        an_object_is_told_by_its_length_and_a_tag_no_other_has,
        a_range_of_an_object_is_every_byte_of_it_and_no_other,
        a_range_of_an_object_replaced_or_gone_is_refused_as_changed,
}

/// How many bytes the objects of the cases hold.
const LENGTH: u8 = 40;

/// An object no two neighbours of which are alike, from the byte `first` on.
fn object(first: u8) -> Vec<u8> {
    (first..first.saturating_add(LENGTH)).collect()
}

/// The tag of the object at `at`.
async fn tag<O: RangedObjects>(objects: &O, at: &str) -> Result<String, Failure> {
    let stored = objects.stored(at).await?;
    let stored = stored.ok_or_else(|| Failure::new("an object put was not told of"))?;
    ensure(
        stored.length == u64::from(LENGTH),
        "an object was told to be of another length",
    )?;
    Ok(stored.tag)
}

async fn an_object_is_told_by_its_length_and_a_tag_no_other_has<O: Objects + RangedObjects>(
    objects: &O,
) -> Result<(), Failure> {
    let at = key("ranged-told", "kept");
    objects.delete(&at).await?;
    ensure(
        objects.stored(&at).await?.is_none(),
        "an object that is not there was told of",
    )?;
    objects.put(&at, object(0)).await?;
    let first = tag(objects, &at).await?;
    ensure(
        tag(objects, &at).await? == first,
        "one object was told by two tags",
    )?;
    objects.put(&at, object(1)).await?;
    ensure(
        tag(objects, &at).await? != first,
        "an object put in place of another was told by its tag",
    )
}

async fn a_range_of_an_object_is_every_byte_of_it_and_no_other<O: Objects + RangedObjects>(
    objects: &O,
) -> Result<(), Failure> {
    let at = key("ranged-read", "kept");
    let most = objects.piece_bytes();
    ensure(most > 0, "an object is read in pieces of nothing")?;
    let whole = object(0);
    objects.put(&at, whole.clone()).await?;
    let tag = tag(objects, &at).await?;
    for (first, length) in [(0_u8, LENGTH), (0, 1), (7, 9), (39, 1)] {
        let length = most.min(length.into());
        let piece = objects.get_piece(&at, &tag, first.into(), length).await?;
        let held = whole.iter().skip(first.into());
        ensure(
            held.take(usize::try_from(length)?).eq(&piece),
            "a range of an object is other than the bytes asked for",
        )?;
    }
    Ok(())
}

/// A piece of the new object after one of the old is a file nobody wrote.
async fn a_range_of_an_object_replaced_or_gone_is_refused_as_changed<O: Objects + RangedObjects>(
    objects: &O,
) -> Result<(), Failure> {
    let at = key("ranged-changed", "kept");
    objects.put(&at, object(0)).await?;
    let old = tag(objects, &at).await?;
    objects.put(&at, object(1)).await?;
    ensure(
        refused(
            &objects.get_piece(&at, &old, 0, 1).await,
            FilesErrorKind::Changed,
        ),
        "a range of an object that was replaced was not refused as changed",
    )?;
    let new = tag(objects, &at).await?;
    objects.delete(&at).await?;
    ensure(
        refused(
            &objects.get_piece(&at, &new, 0, 1).await,
            FilesErrorKind::Changed,
        ),
        "a range of an object that is gone was not refused as changed",
    )
}
