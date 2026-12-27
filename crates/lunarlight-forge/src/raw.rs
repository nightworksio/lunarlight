//! A file's bytes as they are, read with no more of it than them, and read
//! again only where they changed: the forge is asked with the `ETag` it
//! answered them with, and answers `304` where they are as they were.

use std::fmt;

use lunarlight_http::{Flow, Request, Response, Step, Validators, encode_segment, status};
use lunarlight_secret::SecretText;

use crate::answer::checked;
use crate::api::Forge;
use crate::error::Error;
use crate::file::{GITHUB_RAW, HEAD, checked_path, path_segments};
use crate::repository::{Repository, queried};

/// A file's bytes as they are, and the `ETag` the forge answered them with.
///
/// Its `Debug` shows its content by its length alone: a file may hold
/// anything, a credential among it.
#[derive(Clone, PartialEq, Eq)]
pub struct Raw {
    content: Vec<u8>,
    etag: Option<String>,
}

impl Raw {
    /// Its bytes.
    #[must_use]
    pub fn content(&self) -> &[u8] {
        &self.content
    }

    /// Its bytes, taken.
    #[must_use]
    pub fn into_content(self) -> Vec<u8> {
        self.content
    }

    /// The `ETag` the forge answered them with, where it answered one a
    /// request can carry back: what a later read is
    /// [`conditional`](ReadRaw::conditional) on.
    #[must_use]
    pub fn etag(&self) -> Option<&str> {
        self.etag.as_deref()
    }
}

impl fmt::Debug for Raw {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Raw")
            .field("content", &format_args!("{} bytes", self.content.len()))
            .field("etag", &self.etag)
            .finish()
    }
}

/// What a read of a file's bytes found: them, or that they are as they
/// were when the forge answered the `ETag` the read was conditional on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RawRead {
    /// As they were.
    Unchanged,
    /// Them, as they are.
    Read(Raw),
}

/// The flow that reads a file's bytes as they are: them, or nothing where
/// there is no such file, reference or repository, or none the token is
/// shown. That they are unchanged is an answer of
/// [`conditional`](Self::conditional)'s flow alone.
#[derive(Debug)]
pub struct ReadRaw {
    forge: Forge,
    request: Request,
}

impl ReadRaw {
    /// The same read, of the bytes alone where they are not those the
    /// forge answered `etag` with: an `If-None-Match`, which every forge
    /// answers `304` where they are, and which is left out where no header
    /// can carry it. A `304` to a request that carries none is refused, as
    /// the forge then said that nothing changed since nothing.
    #[must_use]
    pub fn conditional(self, etag: &str) -> RereadRaw {
        RereadRaw {
            read: self,
            held: Validators::given(Some(etag), None),
        }
    }

    /// The file `response` holds, or nothing where there is none.
    fn found(&self, response: &Response) -> Result<Option<Raw>, Error> {
        if response.status == status::NOT_FOUND {
            return Ok(None);
        }
        let content = checked(self.forge, response)?.to_vec();
        let etag = Validators::of(response).etag().map(ToOwned::to_owned);
        Ok(Some(Raw { content, etag }))
    }
}

impl Flow for ReadRaw {
    type Output = Option<Raw>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.request.clone()
    }

    /// # Errors
    ///
    /// Where the forge refuses, or answers more than the request reads:
    /// [`Kind::TooLong`](crate::Kind::TooLong).
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        self.found(&response).map(Step::Done)
    }
}

/// The flow that reads a file's bytes again, as [`ReadRaw::conditional`]
/// makes it: them, or that they are as they were, or nothing where there is
/// no such file, reference or repository, or none the token is shown.
#[derive(Debug)]
pub struct RereadRaw {
    read: ReadRaw,
    /// The `ETag` they were answered with, where a header can carry it.
    held: Validators,
}

impl Flow for RereadRaw {
    type Output = Option<RawRead>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.held.asked(self.read.start())
    }

    /// # Errors
    ///
    /// As [`ReadRaw`]'s, and where the forge answers `304` to a request that
    /// carried no `ETag`: [`Kind::Answered`](crate::Kind::Answered).
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let read = if self.held.unchanged(&response) {
            Some(RawRead::Unchanged)
        } else {
            self.read.found(&response)?.map(RawRead::Read)
        };
        Ok(Step::Done(read))
    }
}

impl Repository {
    /// The flow that reads the bytes of the file at `path` at `reference`,
    /// a branch, a tag or a commit, or on the default branch where it
    /// names none: them alone, as they are, with no sha or revision, which
    /// [`file`](Self::file) reads. A caller that reads a file again and
    /// again asks [`conditional`](ReadRaw::conditional) on what it read
    /// before.
    ///
    /// GitHub answers the bytes of a file of up to 100 MB so, Forgejo and
    /// GitLab of any.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`](crate::Kind::BadName) where `reference` is empty
    /// or longer than is read, and [`Kind::BadPath`](crate::Kind::BadPath)
    /// where `path` is not a file's path.
    pub fn raw(&self, path: &str, reference: Option<&str>) -> Result<ReadRaw, Error> {
        let path = checked_path(path)?;
        let reference = reference.map(queried).transpose()?;
        let asked = |reference: Option<String>| {
            reference.map_or_else(String::new, |reference| format!("?ref={reference}"))
        };
        let request = match self.forge() {
            Forge::GitHub => self
                .get(&format!(
                    "/contents/{}{}",
                    path_segments(path),
                    asked(reference)
                ))
                .replacing("Accept", SecretText::plain(GITHUB_RAW)),
            Forge::GitLab => {
                let reference = reference.unwrap_or_else(|| HEAD.to_owned());
                self.get(&format!(
                    "/repository/files/{}/raw?ref={reference}",
                    encode_segment(path)
                ))
            }
            Forge::Forgejo => {
                self.get(&format!("/raw/{}{}", path_segments(path), asked(reference)))
            }
        };
        Ok(ReadRaw {
            forge: self.forge(),
            request,
        })
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::exchange::response;

    use super::*;
    use crate::api::Api;
    use crate::error::Kind;
    use crate::testing::{answered, first};

    fn url(flow: ReadRaw) -> String {
        first(flow).url.expose().to_string()
    }

    #[test]
    fn a_file_s_bytes_are_asked_for_each_forge_its_own_way() {
        let github = Api::github().repository("a/b").unwrap();
        let request = first(github.raw("dir/a b.txt", Some("feature/x")).unwrap());
        assert_eq!(
            request.url.expose().as_str(),
            "https://api.github.com/repos/a/b/contents/dir/a%20b.txt?ref=feature%2Fx"
        );
        assert_eq!(
            request
                .headers
                .get("accept")
                .map(|value| value.expose().to_string()),
            Some(GITHUB_RAW.to_owned())
        );
        assert_eq!(
            url(github.raw("a", None).unwrap()),
            "https://api.github.com/repos/a/b/contents/a"
        );
        let gitlab = Api::gitlab().repository("g/p").unwrap();
        assert_eq!(
            url(gitlab.raw("dir/a.txt", Some("v1")).unwrap()),
            "https://gitlab.com/api/v4/projects/g%2Fp/repository/files/dir%2Fa.txt/raw?ref=v1"
        );
        assert_eq!(
            url(gitlab.raw("a", None).unwrap()),
            "https://gitlab.com/api/v4/projects/g%2Fp/repository/files/a/raw?ref=HEAD"
        );
        let forgejo = Api::codeberg().repository("a/b").unwrap();
        assert_eq!(
            url(forgejo.raw("dir/a.txt", Some("main")).unwrap()),
            "https://codeberg.org/api/v1/repos/a/b/raw/dir/a.txt?ref=main"
        );
        assert_eq!(
            url(forgejo.raw("a", None).unwrap()),
            "https://codeberg.org/api/v1/repos/a/b/raw/a"
        );
        assert_eq!(
            github.raw("a", Some("")).unwrap_err().reason(),
            Kind::BadName
        );
        assert_eq!(gitlab.raw("/a", None).unwrap_err().reason(), Kind::BadPath);
    }

    #[test]
    fn a_file_s_bytes_are_read_with_their_etag_or_found_unchanged() {
        let gitlab = Api::gitlab().repository("g/p").unwrap();
        let mut read = gitlab.raw("a", None).unwrap();
        read.start();
        let raw = Raw {
            content: b"token = x".to_vec(),
            etag: Some("\"7\"".to_owned()),
        };
        let came = read
            .answer(response(200, &[("ETag", "\"7\"")], "token = x"))
            .unwrap();
        assert!(matches!(&came, Step::Done(Some(read)) if *read == raw));
        assert_eq!(
            (raw.content(), raw.etag()),
            (&b"token = x"[..], Some("\"7\""))
        );
        assert_eq!(
            format!("{raw:?}"),
            r#"Raw { content: 9 bytes, etag: Some("\"7\"") }"#
        );
        assert_eq!(raw.clone().into_content(), b"token = x");
        let conditional = gitlab.raw("a", None).unwrap().conditional("\"7\"");
        let request = first(conditional);
        assert_eq!(
            request
                .headers
                .get("if-none-match")
                .map(|value| value.expose().to_string()),
            Some("\"7\"".to_owned())
        );
        let unchanged = answered(gitlab.raw("a", None).unwrap().conditional("\"7\""), 304, "");
        assert_eq!(unchanged.unwrap(), Some(RawRead::Unchanged));
        assert_eq!(
            answered(gitlab.raw("a", None).unwrap(), 404, "").unwrap(),
            None
        );
        let untagged = answered(gitlab.raw("a", None).unwrap(), 200, "x").unwrap();
        let bare = Raw {
            content: b"x".to_vec(),
            etag: None,
        };
        assert_eq!(bare.etag(), None);
        assert_eq!(untagged, Some(bare.clone()));
        let changed = answered(
            gitlab.raw("a", None).unwrap().conditional("\"7\""),
            200,
            "x",
        );
        assert_eq!(changed.unwrap(), Some(RawRead::Read(bare)));
        let refused = answered(gitlab.raw("a", None).unwrap(), 403, "").unwrap_err();
        assert_eq!(refused.reason(), Kind::Forbidden);
    }

    #[test]
    fn a_304_to_a_read_that_carried_no_etag_is_refused() {
        let gitlab = Api::gitlab().repository("g/p").unwrap();
        let raw = || gitlab.raw("a", None).unwrap();
        // No header can carry this one, so the request has none.
        let uncarried = || raw().conditional("\"é\"");
        assert_eq!(first(uncarried()).headers.get("if-none-match"), None);
        for refused in [
            answered(raw(), 304, "").unwrap_err(),
            answered(uncarried(), 304, "").unwrap_err(),
        ] {
            assert_eq!(refused.reason(), Kind::Answered);
            assert_eq!(refused.status(), Some(304));
        }
    }
}
