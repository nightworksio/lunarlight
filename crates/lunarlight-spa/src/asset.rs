//! A file of the app beside its page: where it is, what it is, and how long
//! it is kept.

use std::borrow::Cow;

use lunarlight_encoding::percent::decode;
use lunarlight_http::{MediaType, PathTemplate};
use serde::{Deserialize, Serialize};

use crate::content::{Coding, Content, Form};
use crate::error::{Error, Kind};

/// The least characters of a file's name that are taken for the hash of what
/// it is: as many as the bundlers in use write.
pub const LEAST_HASH: usize = 8;

/// The `Cache-Control` of a file kept for a year, the longest RFC 9111's
/// readers keep one: any cache may, and a reload does not ask (RFC 8246).
const FOR_A_YEAR: &str = "public, max-age=31536000, immutable";

/// The `Cache-Control` of a file that is asked for again each time.
pub(crate) const ASKED_AGAIN: &str = "no-cache";

/// How long a client keeps a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Keeping {
    /// For a year, without asking: its name holds the hash of what it is, so
    /// a file that changes is another file.
    Year,
    /// It is kept, and the server is asked each time whether it still holds,
    /// which costs a `304` where it does: a file that has one name for good,
    /// such as `/robots.txt`.
    Asked,
}

impl Keeping {
    /// What it says to a cache.
    pub(crate) const fn said(self) -> &'static str {
        match self {
            Self::Year => FOR_A_YEAR,
            Self::Asked => ASKED_AGAIN,
        }
    }
}

/// A file of the app beside its page.
///
/// It is checked with the rest of the app, by [`Spa::site`](crate::Spa::site).
#[derive(Debug, Clone)]
pub struct Asset {
    pub(crate) path: String,
    pub(crate) media: String,
    pub(crate) keeping: Keeping,
    pub(crate) content: Content,
}

impl Asset {
    /// The file at `path`, whose name holds the hash of `bytes`, said to be
    /// `media` and kept for a year: `/app-3f9c2a1b.js`.
    ///
    /// The hash is the bundler's, and is not worked out again: a file that
    /// changes under the same name stays what it was, for a year, for
    /// whoever has it. So the name has to hold [`LEAST_HASH`] characters or
    /// more after its first `-`, `.` or `_`, or in all where it has none but
    /// its extension's, which `/app.js` does not. That a name is long is no
    /// proof it holds a hash.
    #[must_use]
    pub fn hashed(
        path: impl Into<String>,
        media: impl Into<String>,
        bytes: impl Into<Cow<'static, [u8]>>,
    ) -> Self {
        Self::kept(path, media, bytes, Keeping::Year)
    }

    /// The file at `path`, which has that name whatever it holds, said to be
    /// `media` and asked for again each time: `/favicon.ico`.
    #[must_use]
    pub fn named(
        path: impl Into<String>,
        media: impl Into<String>,
        bytes: impl Into<Cow<'static, [u8]>>,
    ) -> Self {
        Self::kept(path, media, bytes, Keeping::Asked)
    }

    /// The file at `path` of `bytes`, said to be `media`, kept as `keeping`
    /// says.
    fn kept(
        path: impl Into<String>,
        media: impl Into<String>,
        bytes: impl Into<Cow<'static, [u8]>>,
        keeping: Keeping,
    ) -> Self {
        Self {
            path: path.into(),
            media: media.into(),
            keeping,
            content: Content::new(Form::new(bytes)),
        }
    }

    /// The same file, packed in `coding` beforehand as `bytes`.
    #[must_use]
    pub fn packed(mut self, coding: Coding, bytes: impl Into<Cow<'static, [u8]>>) -> Self {
        self.content = self.content.packed(coding, bytes);
        self
    }

    /// What is wrong with it, taken alone.
    ///
    /// # Errors
    ///
    /// [`Kind::Path`], [`Kind::Unhashed`], [`Kind::Media`], and what
    /// [`Content::check`] refuses.
    pub(crate) fn check(&self) -> Result<(), Error> {
        let refused = |kind| Err(Error::new(kind, self.path.as_str()));
        if !names_a_file(&self.path) {
            return refused(Kind::Path);
        }
        if self.keeping == Keeping::Year && !holds_a_hash(&self.path) {
            return refused(Kind::Unhashed);
        }
        if MediaType::parse(&self.media).is_none() {
            return refused(Kind::Media);
        }
        self.content.check(&self.path)
    }
}

/// Whether `path` is one path from the root that names a file.
fn names_a_file(path: &str) -> bool {
    let read = PathTemplate::new(path);
    !path.ends_with('/') && read.is_ok_and(|path| path.parameters().next().is_none())
}

/// Whether the name of the file at `path` can hold a hash.
fn holds_a_hash(path: &str) -> bool {
    let name = name_of(path);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let hash = stem
        .split_once(['-', '.', '_'])
        .map_or(stem, |(_, hash)| hash);
    hash.len() >= LEAST_HASH
}

/// The last segment of `path`.
fn name_of(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

/// What the last segment of `path` ends in after its last `.`, where it has
/// one: `js` of `/app.js`.
fn extension(path: &str) -> Option<&str> {
    name_of(path)
        .rsplit_once('.')
        .map(|(_, extension)| extension)
}

/// What the file `path` names ends in, as whoever asks for it means it:
/// each escape read, and in lower case. `/a%2Ejs` and `/A.JS` end as
/// `/a.js` does.
pub(crate) fn ending(path: &str) -> Option<String> {
    let read = decode(path);
    extension(&String::from_utf8_lossy(&read)).map(str::to_ascii_lowercase)
}

/// The media type of the file at `path`, by its extension, for whoever reads
/// a directory: a browser takes a file for nothing else than it is said to
/// be, so a module that is not said to be `application/wasm`, or a script
/// said to be text, does not run.
///
/// It names the types a built app is made of, and nothing where the
/// extension is another: what such a file is, the caller says.
///
/// ```
/// use lunarlight_spa::media_of;
///
/// assert_eq!(media_of("/app-3f9c2a1b_bg.wasm"), Some("application/wasm"));
/// assert_eq!(media_of("/notes.odt"), None);
/// ```
#[must_use]
pub fn media_of(path: &str) -> Option<&'static str> {
    Some(match extension(path)?.to_ascii_lowercase().as_str() {
        "avif" => "image/avif",
        "css" => "text/css; charset=utf-8",
        "gif" => "image/gif",
        "html" => "text/html; charset=utf-8",
        "ico" => "image/vnd.microsoft.icon",
        "jpeg" | "jpg" => "image/jpeg",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "txt" => "text/plain; charset=utf-8",
        "wasm" => "application/wasm",
        "webmanifest" => "application/manifest+json",
        "webp" => "image/webp",
        "woff2" => "font/woff2",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use lunarlight_http::{CacheControl, CacheDirective};

    use super::*;

    #[test]
    fn a_file_is_kept_as_the_caches_read_it() {
        let year = CacheControl::read(Keeping::Year.said()).unwrap();
        assert_eq!(
            year.directives(),
            [
                CacheDirective::Public,
                CacheDirective::MaxAge(std::time::Duration::from_hours(24 * 365)),
                CacheDirective::Immutable,
            ]
        );
        let asked = CacheControl::read(Keeping::Asked.said()).unwrap();
        assert_eq!(asked.directives(), [CacheDirective::NoCache]);
    }

    #[test]
    fn a_name_holds_a_hash_after_its_first_mark() {
        for good in [
            "/app-3f9c2a1b.js",
            "/a/index-B-x_9a1c.css",
            "/app-3f9c2a1b5d6e7f80_bg.wasm",
            "/app.3f9c2a1b.js",
            "/3f9c2a1b.js",
            "/3f9c2a1b",
        ] {
            assert!(holds_a_hash(good), "{good}");
        }
        for bad in [
            "/app.js",
            "/app-3f9c2a1.js",
            "/3f9c2a1.js",
            "/assets-3f9c2a1b/app.js",
        ] {
            assert!(!holds_a_hash(bad), "{bad}");
        }
    }

    #[test]
    fn a_file_s_fault_is_named_by_its_path() {
        let refused = |asset: Asset| asset.check().map_err(|error| error.reason());
        let hashed = |path: &str| refused(Asset::hashed(path, "text/css", &b""[..]));
        assert_eq!(hashed("/app-3f9c2a1b.css"), Ok(()));
        assert_eq!(hashed("/app.css"), Err(Kind::Unhashed));
        let named = |path: &str| refused(Asset::named(path, "text/css", &b""[..]));
        assert_eq!(named("/app.css"), Ok(()));
        for path in [
            "app.css",
            "/",
            "/a/",
            "/{name}.css",
            "/a b.css",
            "/a%20b.css",
            "",
        ] {
            assert_eq!(named(path), Err(Kind::Path), "{path}");
        }
        let untyped = Asset::named("/app.css", "css", &b""[..]);
        assert_eq!(refused(untyped), Err(Kind::Media));
        let packed = Asset::named("/app.css", "text/css", &b"a"[..]);
        let packed = packed.packed(Coding::Gzip, &b"a"[..]).check();
        assert_eq!(packed, Err(Error::new(Kind::Packed, "/app.css")));
    }

    #[test]
    fn a_path_ends_as_whoever_asks_for_it_means_it() {
        for path in [
            "/a.js",
            "/A.Js",
            "/a%2ejs",
            "/a%2EJS",
            "/a%2Fb.js",
            "/a.b.js",
        ] {
            assert_eq!(ending(path).as_deref(), Some("js"), "{path}");
        }
        for path in ["/", "/js", "/a.js/b", "/a.js%2Fb"] {
            assert_eq!(ending(path), None, "{path}");
        }
        assert_eq!(ending("/a%252Ejs"), None);
    }

    #[test]
    fn a_media_type_is_found_by_the_extension_alone() {
        let known = [
            ("/a.avif", "image/avif"),
            ("/a.css", "text/css; charset=utf-8"),
            ("/a.gif", "image/gif"),
            ("/a.html", "text/html; charset=utf-8"),
            ("/a.ico", "image/vnd.microsoft.icon"),
            ("/a.jpeg", "image/jpeg"),
            ("/a.jpg", "image/jpeg"),
            ("/a.js", "text/javascript; charset=utf-8"),
            ("/a.MJS", "text/javascript; charset=utf-8"),
            ("/a.json", "application/json"),
            ("/a.js.map", "application/json"),
            ("/a.png", "image/png"),
            ("/a.svg", "image/svg+xml"),
            ("/a.txt", "text/plain; charset=utf-8"),
            ("/a.wasm", "application/wasm"),
            ("/a.webmanifest", "application/manifest+json"),
            ("/a.webp", "image/webp"),
            ("/a.woff2", "font/woff2"),
        ];
        for (path, media) in known {
            assert_eq!(media_of(path), Some(media), "{path}");
            assert!(MediaType::parse(media).is_some(), "{media}");
        }
        assert_eq!(media_of("/a.b/js"), None);
        assert_eq!(media_of("/a.odt"), None);
    }
}
