//! `Lunarlight\Crypto\Cipher` and `Sealing`, what a value is sealed with
//! and for, and `Coding` and `Coded`, how a body is coded in RFC 8188's
//! `aes128gcm` and the header such a body starts with.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_crypto::{FEWEST_RECORD_BYTES, MOST_PUSH_BYTES, PUSH_RECORD_SIZE, SALT_LENGTH};

use crate::thrown::made_by_factories;

/// The cipher a value is sealed with, by the name its standard gives it,
/// which `Cipher::tryFrom()` finds in that case alone. Either takes a
/// 32-byte key, a 12-byte nonce and a 16-byte tag, so a value sealed with
/// either is laid out the same, after the 16-byte salt its own key is
/// derived with, and a value opens with the one it was sealed with alone.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\Cipher")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cipher {
    /// AES-256-GCM (NIST SP 800-38D): the default, and the one a host with
    /// AES in its instructions seals fastest with.
    #[default]
    #[php(value = "AES-256-GCM")]
    Aes256Gcm,
    /// ChaCha20-Poly1305 of RFC 8439, for a host without AES in its
    /// instructions, where AES in software is slow and, done in tables,
    /// leaks its key through the cache's timing.
    #[php(value = "ChaCha20-Poly1305")]
    ChaCha20Poly1305,
}

impl Cipher {
    /// The crate's cipher this case is.
    const fn read(self) -> lunarlight_crypto::Cipher {
        match self {
            Self::Aes256Gcm => lunarlight_crypto::Cipher::Aes256Gcm,
            Self::ChaCha20Poly1305 => lunarlight_crypto::Cipher::ChaCha20Poly1305,
        }
    }
}

/// What a value is sealed for: the purpose the key it is sealed under is
/// derived for, the data it is bound to, both of which must be the same
/// again for it to open, and the cipher it is sealed with. A value sealed
/// for one purpose cannot be opened as another's, so one key can seal
/// values for several. Bound data travels beside the sealed value, and is
/// not in it: the id of the record a token was sealed into, so that a
/// token copied into another record does not open. Neither is a secret, so
/// both are shown.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Sealing")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Sealing {
    purpose: String,
    bound: Vec<u8>,
    cipher: Cipher,
}

#[php_impl]
impl Sealing {
    /// A value sealed for `purpose`, such as `app/token/1`, bound to
    /// `bound`, with `cipher`, AES-256-GCM where it is left out.
    pub fn __construct(
        purpose: &str,
        bound: Option<BinarySlice<u8>>,
        cipher: Option<Cipher>,
    ) -> Self {
        Self {
            purpose: purpose.to_owned(),
            bound: bound.map(<&[u8]>::from).unwrap_or_default().to_vec(),
            cipher: cipher.unwrap_or_default(),
        }
    }

    /// The purpose the key is derived for.
    #[php(getter)]
    pub fn get_purpose(&self) -> String {
        self.purpose.clone()
    }

    /// The data the value is bound to.
    #[php(getter)]
    pub fn get_bound(&self) -> Binary<u8> {
        Binary::from(self.bound.clone())
    }

    /// The cipher it is sealed with.
    #[php(getter)]
    pub fn get_cipher(&self) -> Cipher {
        self.cipher
    }

    /// The same sealing, with `cipher`.
    pub fn with_cipher(&self, cipher: Cipher) -> Self {
        Self {
            purpose: self.purpose.clone(),
            bound: self.bound.clone(),
            cipher,
        }
    }

    /// The info HKDF-SHA256 derives the sealing's key with: the purpose,
    /// and for ChaCha20-Poly1305 a zero byte and the cipher's name, so one
    /// key and purpose never key two algorithms.
    pub fn info(&self) -> Binary<u8> {
        Binary::from(self.read().info().concat())
    }
}

impl Sealing {
    /// The crate's sealing this is.
    pub(crate) fn read(&self) -> lunarlight_crypto::Sealing<'_> {
        lunarlight_crypto::Sealing::new(&self.purpose, &self.bound).with_cipher(self.cipher.read())
    }
}

/// How a body is coded in RFC 8188's `aes128gcm`: the size of each record
/// and the key id its header names, and the bounds of the coding and of
/// Web Push's messages in it (RFC 8291). Neither is a secret, so both are
/// shown.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Coding")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Coding {
    record_size: i64,
    key_id: Vec<u8>,
}

#[php_impl]
impl Coding {
    /// The bytes of the salt a coded body starts with (RFC 8188, section
    /// 2.1).
    const SALT_LENGTH: usize = SALT_LENGTH;
    /// The least record size RFC 8188 allows: one byte of content, the
    /// delimiter and the tag.
    const FEWEST_RECORD_BYTES: u32 = FEWEST_RECORD_BYTES;
    /// The record size a push message's header names: RFC 8291 asks for
    /// one record larger than the message, and this is the size its example
    /// names.
    const PUSH_RECORD_SIZE: u32 = PUSH_RECORD_SIZE;
    /// The most bytes a push message and its padding may have together:
    /// what fits in the 4096 bytes of a body every push service takes,
    /// after the header of 86 bytes, the delimiter and the tag (RFC 8291,
    /// section 4).
    const MOST_PUSH_BYTES: usize = MOST_PUSH_BYTES;

    /// Records of `recordSize` bytes, under the key id `keyId`, empty where
    /// it is left out. Each is asked when a body is coded.
    pub fn __construct(recordSize: i64, keyId: Option<BinarySlice<u8>>) -> Self {
        Self {
            record_size: recordSize,
            key_id: keyId.map(<&[u8]>::from).unwrap_or_default().to_vec(),
        }
    }

    /// The bytes of each record, the last as long as it needs.
    #[php(getter)]
    pub fn get_record_size(&self) -> i64 {
        self.record_size
    }

    /// The key id the header names.
    #[php(getter)]
    pub fn get_key_id(&self) -> Binary<u8> {
        Binary::from(self.key_id.clone())
    }
}

impl Coding {
    /// The crate's coding this is, or `None` where its record size is no
    /// size of four bytes, which no body is coded in.
    pub(crate) fn read(&self) -> Option<lunarlight_crypto::Coding<'_>> {
        let record_size = u32::try_from(self.record_size).ok()?;
        Some(lunarlight_crypto::Coding::new(record_size, &self.key_id))
    }
}

/// The header a coded body starts with, as RFC 8188's section 2.1 writes
/// it, and the records after it, whether they open or not. Only
/// `Coded::read()` makes one. What it holds is sealed, so it is shown.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Coded")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Coded {
    salt: Vec<u8>,
    record_size: u32,
    key_id: Vec<u8>,
    records: Vec<u8>,
}

#[php_impl]
impl Coded {
    /// The header of `sealed`, or `null` where it is cut short or names a
    /// record size below `Coding::FEWEST_RECORD_BYTES`.
    pub fn read(sealed: BinarySlice<u8>) -> Option<Self> {
        lunarlight_crypto::Coded::read(sealed.into()).map(|read| Self {
            salt: read.salt.to_vec(),
            record_size: read.coding.record_size,
            key_id: read.coding.key_id.to_vec(),
            records: read.records.to_vec(),
        })
    }

    /// The salt the body's keys are derived under.
    #[php(getter)]
    pub fn get_salt(&self) -> Binary<u8> {
        Binary::from(self.salt.clone())
    }

    /// The record size and the key id the header names.
    #[php(getter)]
    pub fn get_coding(&self) -> Coding {
        Coding {
            record_size: i64::from(self.record_size),
            key_id: self.key_id.clone(),
        }
    }

    /// The bytes after the header, the records.
    #[php(getter)]
    pub fn get_records(&self) -> Binary<u8> {
        Binary::from(self.records.clone())
    }
}
