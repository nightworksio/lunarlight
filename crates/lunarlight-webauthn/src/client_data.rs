//! The client data: what the browser says of the ceremony it ran, which
//! the authenticator signs the hash of.

use lunarlight_encoding::encode_base64url;
use serde_json::Value;

use crate::error::{Error, Kind};
use crate::party::{RelyingParty, UnnamedTop};

/// The most bytes of client data read: a browser writes a few hundred.
pub const MOST_CLIENT_DATA_BYTES: usize = 4096;

/// The client data's `type` of a registration.
pub(crate) const CREATE: &str = "webauthn.create";

/// The client data's `type` of an authentication.
pub(crate) const GET: &str = "webauthn.get";

impl RelyingParty {
    /// Checks the client data `bytes` of a ceremony of `type_` whose
    /// challenge was `challenge`, as Web Authentication's sections 7.1 and
    /// 7.2 have a relying party check it: a JSON object whose `type`,
    /// `challenge` and `origin` are text, with a truth value for
    /// `crossOrigin` and a text for `topOrigin` where they are written;
    /// then the type, the challenge, the origin, and the frame the
    /// ceremony ran in, in that order: one in a frame of another origin is
    /// taken where top origins are configured and the browser names the
    /// page it ran on as one of them, or names none and the relying party
    /// takes that ([`UnnamedTop`]). Any other member is passed over, as a
    /// browser may add one.
    pub(crate) fn check_client_data(
        &self,
        bytes: &[u8],
        type_: &str,
        challenge: &[u8],
    ) -> Result<(), Error> {
        if bytes.len() > MOST_CLIENT_DATA_BYTES {
            return Err(Kind::ClientData.into());
        }
        let value: Value = crate::encoding::json(bytes).ok_or(Kind::ClientData)?;
        let members = value.as_object().ok_or(Kind::ClientData)?;
        let text = |name: &str| {
            members
                .get(name)
                .and_then(Value::as_str)
                .ok_or(Kind::ClientData)
        };
        let (written, said, origin) = (text("type")?, text("challenge")?, text("origin")?);
        let cross_origin = match members.get("crossOrigin") {
            None => false,
            Some(value) => value.as_bool().ok_or(Kind::ClientData)?,
        };
        let top_origin = match members.get("topOrigin") {
            None => None,
            Some(value) => Some(value.as_str().ok_or(Kind::ClientData)?),
        };
        if written != type_ {
            return Err(Kind::Type.into());
        }
        if said != encode_base64url(challenge) {
            return Err(Kind::Challenge.into());
        }
        if !self.origins.iter().any(|configured| configured == origin) {
            return Err(Kind::Origin.into());
        }
        // A ceremony in a frame of another origin is taken only by a
        // relying party that names the pages it may be framed in, and only
        // from a browser that names the page it ran on, unless the relying
        // party takes one that does not: a browser before level 3 writes no
        // `topOrigin`, and its ceremony may have been framed by any page.
        if cross_origin && self.top_origins.is_empty() {
            return Err(Kind::CrossOrigin.into());
        }
        if cross_origin && top_origin.is_none() && self.unnamed_top == UnnamedTop::Refused {
            return Err(Kind::TopOrigin.into());
        }
        if let Some(top) = top_origin
            && !self.top_origins.iter().any(|configured| configured == top)
        {
            return Err(Kind::TopOrigin.into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
