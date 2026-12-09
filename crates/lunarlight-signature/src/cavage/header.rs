//! The `Signature` header: its parameters read, and written.
//!
//! The header is a list of `name="value"` apart by commas, as an
//! `Authorization` header's parameters are. The times are written without
//! quotes, and are read with them too, as some senders write them. A
//! quoted value ends at the next quote: no sender escapes one, and a
//! backslash is a character of the value.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use super::{
    AlgorithmName, Bounds, CREATED, Covered, DATE, Input, Presented, Refused, SIGNATURE, Stamp,
};

/// The space allowed around a parameter.
const SPACE: [char; 2] = [' ', '\t'];

/// The signature `value` writes, read within `bounds`.
pub(super) fn read(value: &str, bounds: Bounds) -> Result<Presented, Refused> {
    let malformed = Refused::Malformed { field: SIGNATURE };
    if value.len() > bounds.most {
        return Err(Refused::TooLong { most: bounds.most });
    }
    let parameters = parameters(value).ok_or(malformed.clone())?;
    let parameter = |name: &str| {
        parameters
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| *value)
    };
    let key_id = parameter("keyId")
        .filter(|key_id| !key_id.is_empty())
        .ok_or(malformed.clone())?;
    let signature = parameter("signature")
        .and_then(|encoded| STANDARD.decode(encoded).ok())
        .filter(|signature| !signature.is_empty())
        .ok_or(malformed.clone())?;
    let algorithm = parameter("algorithm")
        .map(|name| AlgorithmName::named(name).ok_or(Refused::Algorithm))
        .transpose()?;
    let stamp = |name: &str| {
        parameter(name)
            .map(|written| Stamp::read(written).ok_or(malformed.clone()))
            .transpose()
    };
    let created = stamp("created")?;
    let expires = stamp("expires")?;
    // A signature that names no headers covers when it was made: its own
    // `created` where it has one, as the draft's last versions say, and
    // the `Date` header where it has none, as its first ones did.
    let unnamed = if created.is_some() { CREATED } else { DATE };
    let names = || {
        parameter("headers")
            .unwrap_or(unnamed)
            .split(' ')
            .filter(|name| !name.is_empty())
    };
    if names().count() > bounds.covered {
        return Err(Refused::TooMany {
            most: bounds.covered,
        });
    }
    let covered: Vec<String> = names().map(str::to_ascii_lowercase).collect();
    if covered.is_empty() {
        return Err(Refused::Nothing);
    }
    for name in &covered {
        Covered::read(name)?;
    }
    Ok(Presented {
        input: Input {
            key_id: key_id.to_owned(),
            algorithm,
            covered,
            created,
            expires,
        },
        signature,
    })
}

/// The parameters of `header`, each a name and its value without its
/// quotes; nothing where it is not a list of them, or names one twice.
fn parameters(header: &str) -> Option<Vec<(&str, &str)>> {
    let mut found: Vec<(&str, &str)> = Vec::new();
    let mut rest = header.trim_matches(SPACE);
    while !rest.is_empty() {
        let (key, after) = rest.split_once('=')?;
        let key = key.trim_end_matches(SPACE);
        let named = !key.is_empty() && key.bytes().all(|byte| byte.is_ascii_alphanumeric());
        if !named || found.iter().any(|(seen, _)| *seen == key) {
            return None;
        }
        let after = after.trim_start_matches(SPACE);
        let (value, after) = if let Some(quoted) = after.strip_prefix('"') {
            quoted.split_once('"')?
        } else {
            let end = after.find(',').unwrap_or(after.len());
            let (value, after) = after.split_at_checked(end)?;
            let value = value.trim_end_matches(SPACE);
            let bare = !value.is_empty() && !value.contains(['"', '=', ' ', '\t']);
            (bare.then_some(value)?, after)
        };
        found.push((key, value));
        rest = after.trim_start_matches(SPACE);
        match rest.strip_prefix(',') {
            Some(next) => rest = next.trim_start_matches(SPACE),
            None if rest.is_empty() => {}
            None => return None,
        }
    }
    (!found.is_empty()).then_some(found)
}

impl Input {
    /// The `Signature` header carrying `signature`, made over this input:
    /// an ECDSA signature as DER.
    ///
    /// # Errors
    ///
    /// The key's id cannot be written in a header, or the signature covers
    /// nothing or a name that is none the draft knows or no header's.
    pub fn header(&self, signature: &[u8]) -> Result<String, Refused> {
        let writable = !self.key_id.is_empty()
            && self
                .key_id
                .bytes()
                .all(|byte| (b' '..=b'~').contains(&byte) && byte != b'"');
        if !writable {
            return Err(Refused::KeyId);
        }
        if self.covered.is_empty() {
            return Err(Refused::Nothing);
        }
        for name in &self.covered {
            Covered::read(name)?;
        }
        let mut parameters = vec![format!("keyId=\"{}\"", self.key_id)];
        parameters.extend(
            self.algorithm
                .map(|algorithm| format!("algorithm=\"{}\"", algorithm.name())),
        );
        for (name, stamp) in [("created", &self.created), ("expires", &self.expires)] {
            parameters.extend(
                stamp
                    .as_ref()
                    .map(|stamp| format!("{name}={}", stamp.written)),
            );
        }
        parameters.push(format!("headers=\"{}\"", self.covered.join(" ")));
        parameters.push(format!("signature=\"{}\"", STANDARD.encode(signature)));
        Ok(parameters.join(","))
    }
}

#[cfg(test)]
mod tests;
