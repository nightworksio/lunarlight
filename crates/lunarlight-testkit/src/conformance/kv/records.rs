//! What every key-value store does with several typed records changed
//! together, through [`Records`].

use lunarlight_store::{At, Change, FailedKind, Kv, RecordError, Records, StoreError};

use super::{Failure, cleared, ensure, made, under, value};

/// How many records the cases change together.
const THREE: usize = 3;

/// The records `a` and `c`, kept as text, and `b`, kept as bytes.
type Three = (At<String>, At<Vec<u8>>, At<String>);

fn three(root: &[String]) -> Three {
    let at = |part: &str| under(root, &[part]);
    (At::new(at("a")), At::new(at("b")), At::new(at("c")))
}

/// A store that writes fewer than three keys together refuses three records
/// before what they become is decided, and keeps them as they are.
pub(super) async fn records_are_changed_together_or_refused_before_anything_is_decided<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let root = cleared(kv, "records").await?;
    let (a, b, c) = (
        under(&root, &["a"]),
        under(&root, &["b"]),
        under(&root, &["c"]),
    );
    made(kv, &a, b"one").await?;
    made(kv, &b, &[0xff]).await?;
    let mut handed = None;
    let changed = Records::new(kv)
        .update_together(&three(&root), |held| {
            handed = Some(held);
            (
                Change::Keep("two".to_owned()),
                Change::Remove,
                Change::Keep("three".to_owned()),
            )
        })
        .await;
    let holds = (
        value(kv, &a).await?,
        value(kv, &b).await?,
        value(kv, &c).await?,
    );
    if kv.together() < THREE {
        let refused = |error: &StoreError| error.failed() == FailedKind::Refused;
        ensure(
            matches!(&changed, Err(RecordError::Store(error)) if refused(error)),
            "a store that writes fewer keys together did not refuse three records",
        )?;
        ensure(
            handed.is_none(),
            "what three records become was decided before the store refused them",
        )?;
        return ensure(
            holds == (Some(b"one".to_vec()), Some(vec![0xff]), None),
            "a store that refused three records changed one",
        );
    }
    ensure(
        handed == Some((Some("one".to_owned()), Some(vec![0xff]), None)),
        "three records were handed over as other than they were made",
    )?;
    ensure(changed.is_ok(), "three records were not changed together")?;
    ensure(
        holds == (Some(b"two".to_vec()), None, Some(b"three".to_vec())),
        "three records changed together hold other than they were changed to",
    )
}
