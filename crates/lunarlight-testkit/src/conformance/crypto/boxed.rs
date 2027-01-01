//! What every box sealer does: a box opens for the key it was sealed for, and
//! for no other.

use lunarlight_crypto::{BOX_SEAL_BYTES, BoxPrivateKey, BoxSealer};
use lunarlight_secret::Secret;

use super::{Failure, VALUE, changed, ensure, refused, sum, unsealed};

pub(super) fn box_key(name: &str, byte: u8) -> Result<BoxPrivateKey, Failure> {
    Ok(BoxPrivateKey::new(&Secret::named(name, vec![byte; 32]))?)
}

pub(super) async fn a_box_opens_under_the_key_it_was_sealed_for<C: BoxSealer>(
    crypto: &C,
) -> Result<(), Failure> {
    let key = box_key("BOX_KEY", 7)?;
    let to = crypto.box_public(&key).await?;
    for plain in [VALUE, b""] {
        let sealed = crypto.seal_box(&to, plain).await?;
        let opened = crypto.open_box(&key, &sealed).await?;
        ensure(
            opened.expose().as_slice() == plain,
            "a box opened as another value",
        )?;
    }
    Ok(())
}

pub(super) async fn a_box_is_longer_than_its_value_by_what_seals_it<C: BoxSealer>(
    crypto: &C,
) -> Result<(), Failure> {
    let to = crypto.box_public(&box_key("BOX_KEY", 7)?).await?;
    for plain in [VALUE, b""] {
        let sealed = crypto.seal_box(&to, plain).await?;
        ensure(
            sealed.len() == sum(&[plain.len(), BOX_SEAL_BYTES]),
            "a box is longer or shorter than its value and what seals it",
        )?;
    }
    Ok(())
}

pub(super) async fn a_value_boxed_twice_is_boxed_two_ways<C: BoxSealer>(
    crypto: &C,
) -> Result<(), Failure> {
    let to = crypto.box_public(&box_key("BOX_KEY", 7)?).await?;
    let once = crypto.seal_box(&to, VALUE).await?;
    let again = crypto.seal_box(&to, VALUE).await?;
    ensure(once != again, "one value was boxed alike twice")
}

pub(super) async fn a_box_does_not_open_under_another_key<C: BoxSealer>(
    crypto: &C,
) -> Result<(), Failure> {
    let to = crypto.box_public(&box_key("BOX_KEY", 7)?).await?;
    let sealed = crypto.seal_box(&to, VALUE).await?;
    refused(
        crypto.open_box(&box_key("OTHER_KEY", 8)?, &sealed).await,
        &unsealed("OTHER_KEY"),
        "a box opened under another key",
    )
}

pub(super) async fn a_changed_or_cut_box_does_not_open<C: BoxSealer>(
    crypto: &C,
) -> Result<(), Failure> {
    let key = box_key("BOX_KEY", 7)?;
    let sealed = crypto
        .seal_box(&crypto.box_public(&key).await?, VALUE)
        .await?;
    let last = sealed.len().saturating_sub(1);
    let mut damaged: Vec<Vec<u8>> = [0, 32, BOX_SEAL_BYTES, last]
        .into_iter()
        .map(|at| changed(&sealed, at))
        .collect();
    damaged.extend([
        sealed.get(..last).unwrap_or_default().to_vec(),
        sealed
            .get(..BOX_SEAL_BYTES - 1)
            .unwrap_or_default()
            .to_vec(),
        vec![],
    ]);
    for damaged in damaged {
        refused(
            crypto.open_box(&key, &damaged).await,
            &unsealed("BOX_KEY"),
            "a changed or cut box opened",
        )?;
    }
    Ok(())
}
