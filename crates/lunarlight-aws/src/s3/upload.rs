//! A form by which a browser puts one object in a bucket without the keys:
//! S3's POST Object, held to a key, a media type, a size and a checksum by
//! a signed policy.
//!
//! A presigned `PUT` signs no size, so whoever holds one writes as many
//! bytes as S3 takes. A policy's `content-length-range` is what S3 bounds
//! an upload by, so an upload held to a size is a form.
//!
//! Each field of the form is a condition of the policy, so none is sent
//! otherwise than it was signed (*POST Policy*, in the *Amazon S3 Developer
//! Guide*). S3 holds the bytes to the size and to the checksum. It does not
//! look at what they are: the media type is what the object is kept and
//! served as, and a browser may send anything under it.
//!
//! It is S3's. R2 speaks the rest of S3's API and does not take the form
//! (*Presigned URLs*, in Cloudflare's R2 documentation).

use std::time::Duration;

use jiff::Timestamp;
use lunarlight_encoding::encode_base64;
use lunarlight_http::{MediaType, Method, Request};
use lunarlight_json::quoted;
use lunarlight_secret::{Secret, SecretText};

use super::{Bucket, S3Error, S3Kind};
use crate::error::Error;
use crate::sign::{Presign, Signer};

/// The field a form carries the file in. It is the last: S3 passes over any
/// field after it.
pub const FILE_FIELD: &str = "file";

/// What S3 fills in with the file's own name wherever a form's field holds
/// it, `${filename}`, begins with this.
const FILLED_IN: &str = "${";

/// One object a form may put: its key, the media type it is kept as, the
/// most bytes it holds and, where the uploader said it first, its checksum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upload {
    bucket: Bucket,
    key: String,
    media_type: String,
    most: u64,
    sha256: Option<[u8; 32]>,
}

impl Bucket {
    /// An upload of at most `most` bytes to `key`, kept as `media_type`.
    ///
    /// # Errors
    ///
    /// [`S3Kind::Key`] as [`url`](Self::url) refuses one, and where `key`
    /// holds `${`, which S3 would fill in; and [`S3Kind::MediaType`] where
    /// `media_type` is not one in printable ASCII, or holds `${`.
    pub fn upload(&self, key: &str, media_type: &str, most: u64) -> Result<Upload, S3Error> {
        self.url(key)?;
        if key.contains(FILLED_IN) {
            return Err(S3Error::new(S3Kind::Key));
        }
        let media_type = carried(media_type)?;
        if media_type.contains(FILLED_IN) {
            return Err(S3Error::new(S3Kind::MediaType));
        }
        Ok(Upload {
            bucket: self.clone(),
            key: key.to_owned(),
            media_type,
            most,
            sha256: None,
        })
    }

    /// The request that puts an object at `key`, kept as `media_type`, with
    /// no body: for [`Signer::presign`], whose URL is handed to whoever has
    /// the bytes and sends them with the same `Content-Type`.
    ///
    /// The URL signs the key, the media type and the time, and says nothing
    /// of the size or of what the bytes are: whoever holds it puts as many
    /// as the service takes. [`upload`](Self::upload) is held to a size.
    ///
    /// # Errors
    ///
    /// [`S3Kind::Key`] as [`url`](Self::url) refuses one, and
    /// [`S3Kind::MediaType`] where `media_type` is not one in printable
    /// ASCII.
    pub fn put_as(&self, key: &str, media_type: &str) -> Result<Request, S3Error> {
        let request = self.request(Method::Put, key)?;
        Ok(request.header("Content-Type", SecretText::plain(carried(media_type)?)))
    }
}

/// `media_type` as RFC 9110 writes it, where a header and a form carry it as
/// it is: in printable ASCII.
fn carried(media_type: &str) -> Result<String, S3Error> {
    MediaType::parse(media_type)
        .map(|read| read.to_string())
        .filter(|written| written.bytes().all(|byte| (b' '..=b'~').contains(&byte)))
        .ok_or(S3Error::new(S3Kind::MediaType))
}

impl Upload {
    /// The same upload, of the bytes `sha256` is the SHA-256 of and no
    /// others: S3 takes the checksum of what it is sent and refuses what is
    /// not them.
    #[must_use]
    pub fn sha256(self, sha256: [u8; 32]) -> Self {
        Self {
            sha256: Some(sha256),
            ..self
        }
    }

    /// The form that puts it, signed by `signer` at `now`, for as long as
    /// `held` says from the whole second `now` is in. `signer` signs for
    /// [`SERVICE`](super::SERVICE) in the bucket's region.
    ///
    /// Whoever holds the form may post it as often as they like until it
    /// expires, each time over the object before. Signed with temporary
    /// credentials it expires with them, where that is sooner.
    ///
    /// # Errors
    ///
    /// [`Error::Misdirected`] where the signer's keys are bound to hosts
    /// and the bucket is at another, and [`Error::Expires`] where the form
    /// would hold past the last instant there is.
    pub fn form(&self, signer: &Signer, now: Timestamp, held: Presign) -> Result<PostForm, Error> {
        let until = now
            .checked_add(Duration::from_secs(u64::from(held.expires())))
            .map_err(|_| Error::Expires)?;
        let mut fields = vec![
            ("key", SecretText::plain(&self.key)),
            ("Content-Type", SecretText::plain(&self.media_type)),
        ];
        if let Some(sha256) = &self.sha256 {
            fields.extend([
                ("x-amz-checksum-algorithm", SecretText::plain("SHA256")),
                (
                    "x-amz-checksum-sha256",
                    SecretText::plain(encode_base64(sha256)),
                ),
            ]);
        }
        fields.extend(signer.fields(now));

        let expiration = until.strftime("%Y-%m-%dT%H:%M:%S.000Z").to_string();
        let mut conditions = vec![condition("bucket", self.bucket.name())];
        conditions.extend(
            fields
                .iter()
                .map(|(name, value)| condition(name, &value.expose())),
        );
        conditions.push(format!(r#"["content-length-range",0,{}]"#, self.most));
        let policy = encode_base64(
            format!(
                r#"{{"expiration":{},"conditions":[{}]}}"#,
                quoted(&expiration),
                conditions.join(",")
            )
            .as_bytes(),
        );
        let signature = signer.policy(&self.bucket.url, &policy, now)?;
        // The policy holds the key's id and the session token.
        fields.push(("policy", SecretText::secret(Secret::new(policy))));
        fields.push(("x-amz-signature", SecretText::secret(signature)));
        Ok(PostForm {
            url: self.bucket.url.clone(),
            fields,
        })
    }
}

/// The condition that the field `name` is `value` and nothing else. A `$` in
/// a policy is escaped, as S3 reads one as the start of a field's name, and
/// written as JSON writes any character by its number.
fn condition(name: &str, value: &str) -> String {
    format!(
        "{{{}:{}}}",
        quoted(name),
        quoted(value).replace('$', "\\u0024")
    )
}

/// A form that puts one object: where it is posted, as
/// `multipart/form-data`, and its fields, which come before the file's own,
/// [`FILE_FIELD`].
///
/// It is a credential until it expires. Its `Debug` shows neither the policy
/// nor the signature, nor the key's id or the session token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostForm {
    url: String,
    fields: Vec<(&'static str, SecretText)>,
}

impl PostForm {
    /// Where the form is posted.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The form's fields, each a name and its value, in the order they are
    /// written before the file.
    #[must_use]
    pub fn fields(&self) -> &[(&'static str, SecretText)] {
        &self.fields
    }

    /// The form's URL and its fields, for whoever hands it on.
    #[must_use]
    pub fn into_parts(self) -> (String, Vec<(&'static str, SecretText)>) {
        (self.url, self.fields)
    }
}

#[cfg(test)]
mod tests;
