//! The authenticator data: what the authenticator says of a ceremony, and
//! signs.

use lunarlight_cbor::{Document, Limits};
use lunarlight_crypto::COSE_KEY_LIMITS;

use crate::error::{Error, Kind};

/// The bytes before the flags say what follows: the SHA-256 of the
/// relying party's id, the flags and the signature counter.
const FIXED: usize = 37;

/// The flag of a user who was present.
const UP: u8 = 0x01;
/// The flag of a user who was verified.
const UV: u8 = 0x04;
/// The flag of a passkey that can be backed up.
const BE: u8 = 0x08;
/// The flag of a passkey that is backed up.
const BS: u8 = 0x10;
/// The flag of attested data: the passkey's id and key follow.
const AT: u8 = 0x40;
/// The flag of extensions: a CBOR map of them comes last.
const ED: u8 = 0x80;

/// The most bytes of the extensions an authenticator answers with: each
/// is a few bytes.
pub const MOST_EXTENSION_BYTES: usize = 4096;

/// How deep the extensions are read: a map of them, and two levels of
/// maps or lists within each.
const EXTENSION_DEPTH: usize = 3;

/// The most items the extensions are read with.
const EXTENSION_ITEMS: usize = 64;

/// The authenticator data, read: the hash of the relying party's id, the
/// flags, the signature counter, and the passkey's id and key and the
/// extensions where the flags say they follow.
///
/// The bytes are read within bounds and in full: attested data only where
/// its flag is set, extensions only where theirs is, and nothing after
/// them. The two bits Web Authentication leaves for later are passed over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthenticatorData<'a> {
    rp_id_hash: &'a [u8],
    flags: u8,
    sign_count: u32,
    attested: Option<Attested<'a>>,
    extensions: Option<&'a [u8]>,
}

/// The passkey an authenticator made, as its data says: the AAGUID of the
/// authenticator's model, the passkey's id, and its public key in its COSE
/// form, not yet read as a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attested<'a> {
    aaguid: [u8; 16],
    id: &'a [u8],
    key: &'a [u8],
}

impl<'a> AuthenticatorData<'a> {
    /// The authenticator data `bytes` hold.
    ///
    /// # Errors
    ///
    /// [`Kind::AuthenticatorData`] where they are shorter than their fixed
    /// part, the attested data or the extensions are not written as their
    /// flags say, or something follows them.
    pub fn read(bytes: &'a [u8]) -> Result<Self, Error> {
        Self::reading(bytes).ok_or_else(|| Kind::AuthenticatorData.into())
    }

    /// The authenticator data `bytes` hold, where they hold one.
    fn reading(bytes: &'a [u8]) -> Option<Self> {
        let (fixed, rest) = bytes.split_at_checked(FIXED)?;
        let (rp_id_hash, rest_of_fixed) = fixed.split_at_checked(32)?;
        let (&flags, counter) = rest_of_fixed.split_first()?;
        let sign_count = u32::from_be_bytes(counter.try_into().ok()?);
        let (attested, rest) = if flags & AT == 0 {
            (None, rest)
        } else {
            let (aaguid, rest) = rest.split_at_checked(16)?;
            let (length, rest) = rest.split_at_checked(2)?;
            let length = usize::from(u16::from_be_bytes(length.try_into().ok()?));
            let (id, rest) = rest.split_at_checked(length)?;
            // Where the key ends is found within the bounds `lunarlight-crypto`
            // reads it within, so that a key found here is one it reads whole.
            let key = Document::read_prefix(rest, COSE_KEY_LIMITS).ok()?.length();
            let (key, rest) = rest.split_at_checked(key)?;
            let aaguid = aaguid.try_into().ok()?;
            (Some(Attested { aaguid, id, key }), rest)
        };
        let extensions = if flags & ED == 0 {
            None
        } else {
            let limits = Limits::new()
                .bytes(MOST_EXTENSION_BYTES)
                .depth(EXTENSION_DEPTH)
                .items(EXTENSION_ITEMS);
            let read = Document::read(rest, limits).ok()?;
            // Each extension is named by text.
            let named = read.root().map()?.all(|(name, _)| name.text().is_some());
            named.then_some(rest)
        };
        if extensions.is_none() && !rest.is_empty() {
            return None;
        }
        Some(Self {
            rp_id_hash,
            flags,
            sign_count,
            attested,
            extensions,
        })
    }

    /// The SHA-256 of the relying party's id it was made for.
    #[must_use]
    pub const fn rp_id_hash(&self) -> &'a [u8] {
        self.rp_id_hash
    }

    /// Whether the authenticator saw the user present.
    #[must_use]
    pub const fn user_present(&self) -> bool {
        self.flags & UP != 0
    }

    /// Whether the authenticator verified the user.
    #[must_use]
    pub const fn user_verified(&self) -> bool {
        self.flags & UV != 0
    }

    /// Whether the passkey can be backed up.
    #[must_use]
    pub const fn backup_eligible(&self) -> bool {
        self.flags & BE != 0
    }

    /// Whether the passkey is backed up.
    #[must_use]
    pub const fn backup_state(&self) -> bool {
        self.flags & BS != 0
    }

    /// The signature counter, 0 where the authenticator counts nothing.
    #[must_use]
    pub const fn sign_count(&self) -> u32 {
        self.sign_count
    }

    /// The passkey the authenticator made, where the data attests one.
    #[must_use]
    pub const fn attested(&self) -> Option<&Attested<'a>> {
        self.attested.as_ref()
    }

    /// The extensions, a CBOR map, where the authenticator answered any.
    #[must_use]
    pub const fn extensions(&self) -> Option<&'a [u8]> {
        self.extensions
    }
}

impl<'a> Attested<'a> {
    /// The AAGUID of the authenticator's model, all zeros where it names
    /// none.
    #[must_use]
    pub const fn aaguid(&self) -> &[u8; 16] {
        &self.aaguid
    }

    /// The passkey's id.
    #[must_use]
    pub const fn id(&self) -> &'a [u8] {
        self.id
    }

    /// The passkey's public key, in its COSE form.
    #[must_use]
    pub const fn key(&self) -> &'a [u8] {
        self.key
    }
}

#[cfg(test)]
mod tests;
