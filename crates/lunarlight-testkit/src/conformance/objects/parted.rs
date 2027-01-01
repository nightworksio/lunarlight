//! What every store that takes an object in parts does.

use lunarlight_files::{FilesErrorKind, Objects, PartedObjects};

use super::super::{Failure, ensure};
use super::{held, key, refused};

crate::suite! {
    /// What every [`PartedObjects`] does, asked beside the [`Objects`] it is:
    /// parts put in any order stand nowhere a reader looks until they are
    /// joined, and are then one object, whole, in place of the one that was
    /// there. An upload let go of takes no part and is not joined, and one
    /// joined by a tag it never gave is refused: each leaves the object that
    /// was there. An upload is named as unfinished until it is let go of.
    ///
    /// A store that names no unfinished upload refuses to as
    /// [`FilesErrorKind::Unsupported`] and passes. Two parts are
    /// [`PartedObjects::part_bytes`] long, so a run writes several MiB to a
    /// store whose parts are.
    ///
    /// The cases keep to keys that begin with
    /// `lunarlight-conformance/objects-parted-`, as those of
    /// [`objects_conformance`](super::objects_conformance) keep to theirs.
    pub fn parted_conformance<O: Objects + PartedObjects>:
        parts_put_in_any_order_are_one_object_once_they_are_joined,
        an_upload_let_go_of_takes_no_part_and_is_not_joined,
        an_upload_joined_by_a_tag_it_never_gave_is_refused,
        an_upload_is_named_as_unfinished_until_it_is_let_go_of,
}

/// The object there before an upload, and the last part of one.
const OLD: &[u8] = b"old";
const LAST: &[u8] = &[0, 0xff, 7];

async fn parts_put_in_any_order_are_one_object_once_they_are_joined<O: Objects + PartedObjects>(
    objects: &O,
) -> Result<(), Failure> {
    let at = key("parted-joined", "kept");
    objects.put(&at, OLD.to_vec()).await?;
    let first: Vec<u8> = (0_u8..251).cycle().take(objects.part_bytes()).collect();
    let upload = objects.begin(&at).await?;
    let last = objects.put_part(&at, &upload, 2, LAST.to_vec()).await?;
    let tags = [
        objects.put_part(&at, &upload, 1, first.clone()).await?,
        last,
    ];
    ensure(
        held(objects, &at).await?.as_deref() == Some(OLD),
        "parts were read before they were joined",
    )?;
    objects.join(&at, &upload, &tags).await?;
    ensure(
        held(objects, &at).await? == Some([first.as_slice(), LAST].concat()),
        "parts joined are other than the parts in the order of their numbers",
    )
}

async fn an_upload_let_go_of_takes_no_part_and_is_not_joined<O: Objects + PartedObjects>(
    objects: &O,
) -> Result<(), Failure> {
    let at = key("parted-let-go", "kept");
    objects.put(&at, OLD.to_vec()).await?;
    let upload = objects.begin(&at).await?;
    let tag = objects.put_part(&at, &upload, 1, LAST.to_vec()).await?;
    objects.let_go(&at, &upload).await?;
    let put = objects.put_part(&at, &upload, 1, LAST.to_vec()).await;
    ensure(put.is_err(), "an upload let go of took a part")?;
    let joined = objects.join(&at, &upload, &[tag]).await;
    ensure(joined.is_err(), "an upload let go of was joined")?;
    ensure(
        held(objects, &at).await?.as_deref() == Some(OLD),
        "an upload let go of changed the object that was there",
    )
}

async fn an_upload_joined_by_a_tag_it_never_gave_is_refused<O: Objects + PartedObjects>(
    objects: &O,
) -> Result<(), Failure> {
    let at = key("parted-mistagged", "kept");
    objects.put(&at, OLD.to_vec()).await?;
    let upload = objects.begin(&at).await?;
    objects.put_part(&at, &upload, 1, LAST.to_vec()).await?;
    let joined = objects
        .join(&at, &upload, &["never-given".to_owned()])
        .await;
    ensure(
        joined.is_err(),
        "an upload was joined by a tag it never gave",
    )?;
    ensure(
        held(objects, &at).await?.as_deref() == Some(OLD),
        "a join that was refused changed the object that was there",
    )?;
    objects.let_go(&at, &upload).await?;
    Ok(())
}

/// An upload nobody is told of is kept, and paid for, for good.
async fn an_upload_is_named_as_unfinished_until_it_is_let_go_of<O: Objects + PartedObjects>(
    objects: &O,
) -> Result<(), Failure> {
    let at = key("parted-unfinished", "kept");
    let upload = objects.begin(&at).await?;
    let left = objects.unfinished(&at, None).await;
    if refused(&left, FilesErrorKind::Unsupported) {
        objects.let_go(&at, &upload).await?;
        return Ok(());
    }
    let ours = left?
        .into_iter()
        .find(|one| one.key == at && one.upload == upload)
        .ok_or_else(|| Failure::new("an upload under way was not named as unfinished"))?;
    let after = objects.unfinished(&at, Some(ours.clone())).await?;
    ensure(
        !after.contains(&ours),
        "the uploads after one name it again",
    )?;
    objects.let_go(&at, &upload).await?;
    ensure(
        !objects.unfinished(&at, None).await?.contains(&ours),
        "an upload let go of was named as unfinished",
    )
}
