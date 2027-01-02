//! The secrets a package hands beside a request: Python's `Secret` is a
//! value of its own package, which no handle of this module's stands for,
//! so its value crosses as bytes in a list beside the request, whose JSON
//! names it by its place, and is held as the bridge's secret handle from
//! there. A key that is no text crosses as the bytes it is, and no
//! credential is written into JSON.
//!
//! Each value is read as a [`Lent`], the one copy of it this module makes,
//! which wipes it wherever it is dropped: a handle takes its bytes and
//! wipes them in turn, and a call that fails before it is made, on a value
//! of the list that is no `bytes` or a host that is no host, wipes those
//! read so far. A credential is left in no memory the allocator hands out
//! again.

#[cfg(any(feature = "egress", feature = "trace"))]
pub(crate) use bounds::{Bounds, bound};
#[cfg(any(
    feature = "hls",
    feature = "openid",
    feature = "redact",
    feature = "session",
    feature = "token",
    feature = "webhook"
))]
pub(crate) use lunarlight_bridge::secret::held;
pub(crate) use lunarlight_bridge::secret::lent;
#[cfg(any(feature = "doctor", feature = "redact"))]
pub(crate) use names::named;
#[cfg(any(
    feature = "cassette",
    feature = "doctor",
    feature = "egress",
    feature = "hls",
    feature = "openid",
    feature = "redact",
    feature = "session",
    feature = "token",
    feature = "trace",
    feature = "webhook"
))]
pub(crate) use read::Lent;

#[cfg(any(
    feature = "cassette",
    feature = "doctor",
    feature = "egress",
    feature = "hls",
    feature = "openid",
    feature = "redact",
    feature = "session",
    feature = "token",
    feature = "trace",
    feature = "webhook"
))]
mod read {
    use pyo3::prelude::*;
    use pyo3::types::PyBytes;
    use zeroize::Zeroizing;

    use crate::failure::Result;

    /// A secret's value as Python hands it, `bytes` and nothing else, copied
    /// once into memory that is wiped wherever it is dropped.
    pub(crate) struct Lent(Zeroizing<Vec<u8>>);

    impl<'a, 'py> FromPyObject<'a, 'py> for Lent {
        type Error = PyErr;

        fn extract(value: Borrowed<'a, 'py, PyAny>) -> Result<Self> {
            Ok(Self(Zeroizing::new(
                value.cast::<PyBytes>()?.as_bytes().to_vec(),
            )))
        }
    }

    impl From<Lent> for Vec<u8> {
        /// The bytes themselves, which the handle made of them wipes: what is
        /// left behind is empty.
        fn from(mut lent: Lent) -> Self {
            std::mem::take(&mut *lent.0)
        }
    }
}

/// The text `secret` holds, as Python takes it: a credential the bridge made
/// is handed to the package's own `Secret`, which holds it from there.
#[cfg(any(feature = "redact", feature = "session", feature = "token"))]
pub(crate) fn text(secret: &lunarlight_bridge::secret::Secret) -> String {
    String::from_utf8_lossy(secret.expose()).into_owned()
}

/// The text each of `secrets` holds, in their order, as [`text`] reads it.
#[cfg(any(feature = "redact", feature = "session", feature = "token"))]
pub(crate) fn texts(secrets: &[lunarlight_bridge::secret::Secret]) -> Vec<String> {
    secrets.iter().map(text).collect()
}

/// The secrets a package hands with their names, for the calls that show a
/// name: `redact` reports a value it finds under its secret's, and a
/// doctor's report and a cassette write the redaction of one that is named.
#[cfg(any(feature = "doctor", feature = "redact"))]
mod names {
    use lunarlight_bridge::secret::{Secret, held};
    use pyo3::prelude::*;
    use pyo3::types::PyList;

    use super::Lent;
    use crate::failure::Result;

    /// The secrets `values`, each named as the list `names` names it at its
    /// place, a text or `None`, where a package hands names. A name is no
    /// secret, so the list is read where it lies in Python, and only the
    /// bridge's handles keep a copy of each.
    pub(crate) fn named(
        values: Vec<Lent>,
        names: Option<&Bound<'_, PyList>>,
    ) -> Result<Vec<Secret>> {
        let names = match names {
            Some(names) => names
                .iter()
                .map(|name| name.extract::<Option<String>>())
                .collect::<Result<Vec<_>>>()?,
            None => Vec::new(),
        };
        Ok(held(values, &names))
    }
}

/// The secrets a package hands with the hosts each is bound to, for the calls
/// that say whether a connection may take a secret where it leads: a handle
/// made without them goes anywhere.
#[cfg(any(feature = "egress", feature = "trace"))]
mod bounds {
    use lunarlight_bridge::Failure;
    use lunarlight_bridge::secret::Secret;

    use super::Lent;

    /// What each secret is bound to: its hosts and whether it goes to them
    /// over plain `http` too, or `None` where it is bound to none.
    pub(crate) type Bounds = Vec<Option<(Vec<String>, bool)>>;

    /// The secrets `values`, each under the name at its place in `names` and
    /// bound as `bounds` says there. One that either has no place for is left
    /// out, so a request that names it is refused, and never sent as one that
    /// is bound to nothing.
    ///
    /// # Errors
    ///
    /// As `Secret::bound_to`'s, where what a secret is bound to is no host.
    pub(crate) fn bound(
        values: Vec<Lent>,
        names: Vec<Option<String>>,
        bounds: Bounds,
    ) -> Result<Vec<Secret>, Failure> {
        values
            .into_iter()
            .zip(names)
            .zip(bounds)
            .map(|((value, name), bound)| {
                let secret = Secret::owned(value.into(), name.as_deref());
                match bound {
                    Some((hosts, plain)) => secret.bound_to(&hosts, plain),
                    None => Ok(secret),
                }
            })
            .collect()
    }
}
