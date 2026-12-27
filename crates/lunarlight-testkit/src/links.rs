//! Links to one file, signed with nothing.

use lunarlight_encoding::encode_hex;
use lunarlight_files::{
    Below, Lifetime, LinkError, LinkErrorKind, LinkMethod, SignedLink, SignedReads, SignedUpload,
    SignedUploads, UnboundedUploads, Upload,
};
use lunarlight_secret::Secret;

use crate::held::Held;

/// Links by which a client reads or writes one file, for the test of what
/// hands them out: none is signed, and nobody answers one.
///
/// A link says what was asked of it. Its URL is `https://files.example/` and
/// the path, with the most bytes of an upload held to them as `most` in its
/// query, and their SHA-256 in hex as `sha256` where it names one. The media
/// type of an upload is its `Content-Type`, and it expires as many seconds
/// after 1970 as it was asked to hold for. An upload is a `PUT`, never a form.
///
/// An upload of no media type is refused, as every signer refuses it, and the
/// next link of any kind is where the test says so.
#[derive(Debug, Default)]
pub struct FakeLinks {
    fails: Held<Option<LinkError>>,
}

impl FakeLinks {
    /// Refuses the next link with `error`.
    pub fn fail_next(&self, error: LinkError) {
        *self.fails.lock() = Some(error);
    }

    /// The link that writes the file at `path` as `media_type`, held to what
    /// `query` says.
    fn put(
        &self,
        path: &Below,
        query: &str,
        media_type: &str,
        held: Lifetime,
    ) -> Result<SignedLink, LinkError> {
        if media_type.is_empty() {
            return Err(LinkError::new(LinkErrorKind::MediaType, "none"));
        }
        let headers = vec![("Content-Type", media_type.to_owned())];
        self.link(LinkMethod::Put, &format!("{path}{query}"), headers, held)
    }

    /// The link to `target`, unless the test has it refused.
    fn link(
        &self,
        method: LinkMethod,
        target: &str,
        headers: Vec<(&'static str, String)>,
        held: Lifetime,
    ) -> Result<SignedLink, LinkError> {
        if let Some(error) = self.fails.lock().take() {
            return Err(error);
        }
        let url = Secret::new(format!("https://files.example/{target}"));
        let expires = i64::from(held.seconds());
        Ok(SignedLink::new(method, url, headers, expires))
    }
}

impl SignedReads for FakeLinks {
    fn read_link(&self, path: &Below, held: Lifetime) -> Result<SignedLink, LinkError> {
        self.link(LinkMethod::Get, path.as_str(), Vec::new(), held)
    }
}

impl SignedUploads for FakeLinks {
    fn upload(
        &self,
        path: &Below,
        upload: &Upload,
        held: Lifetime,
    ) -> Result<SignedUpload, LinkError> {
        let sum = upload
            .checksum()
            .map(|sum| format!("&sha256={}", encode_hex(sum)));
        let query = format!("?most={}{}", upload.most(), sum.unwrap_or_default());
        self.put(path, &query, upload.media_type(), held)
            .map(SignedUpload::Link)
    }
}

impl UnboundedUploads for FakeLinks {
    fn unbounded_upload(
        &self,
        path: &Below,
        media_type: &str,
        held: Lifetime,
    ) -> Result<SignedLink, LinkError> {
        self.put(path, "", media_type, held)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// The link that `method` is asked of `target` with, sent as `media_type`
    /// where it writes.
    fn link(method: LinkMethod, target: &str, media_type: Option<&str>) -> SignedLink {
        let url = Secret::new(format!("https://files.example/{target}"));
        let headers = media_type.map(|media_type| ("Content-Type", media_type.to_owned()));
        SignedLink::new(method, url, headers.into_iter().collect(), 60)
    }

    fn minute() -> Lifetime {
        Lifetime::new(Duration::from_mins(1)).unwrap()
    }

    #[test]
    fn a_link_says_what_was_asked_of_it() {
        let links = FakeLinks::default();
        let path = Below::new("in/a.png").unwrap();
        let read = links.read_link(&path, minute());
        assert_eq!(read, Ok(link(LinkMethod::Get, "in/a.png", None)));
        let png = Some("image/png");
        let bounded = links.upload(&path, &Upload::new("image/png", 9), minute());
        let expected = link(LinkMethod::Put, "in/a.png?most=9", png);
        assert_eq!(bounded, Ok(SignedUpload::Link(expected)));
        let summed = Upload::new("image/png", 9).sha256([0xab; 32]);
        let summed = links.upload(&path, &summed, minute());
        let target = format!("in/a.png?most=9&sha256={}", "ab".repeat(32));
        let expected = link(LinkMethod::Put, &target, png);
        assert_eq!(summed, Ok(SignedUpload::Link(expected)));
        let unbounded = links.unbounded_upload(&path, "image/png", minute());
        assert_eq!(unbounded, Ok(link(LinkMethod::Put, "in/a.png", png)));
    }

    #[test]
    fn an_upload_of_no_media_type_and_the_link_a_test_says_are_refused() {
        let links = FakeLinks::default();
        let path = Below::new("a").unwrap();
        let bounded = links.upload(&path, &Upload::new("", 1), minute());
        assert_eq!(bounded.unwrap_err().reason(), LinkErrorKind::MediaType);
        let unbounded = links.unbounded_upload(&path, "", minute());
        assert_eq!(unbounded.unwrap_err().reason(), LinkErrorKind::MediaType);
        let refused = LinkError::new(LinkErrorKind::Refused, "the key is gone");
        links.fail_next(refused.clone());
        assert_eq!(links.read_link(&path, minute()), Err(refused.clone()));
        assert!(links.read_link(&path, minute()).is_ok());
        links.fail_next(refused.clone());
        let bounded = links.upload(&path, &Upload::new("a/b", 1), minute());
        assert_eq!(bounded, Err(refused));
        assert_eq!(format!("{links:?}"), "FakeLinks { fails: .. }");
    }
}
