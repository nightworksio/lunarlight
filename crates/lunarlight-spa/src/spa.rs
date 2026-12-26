//! An app as it is handed over: its page, its files, the paths that are its
//! own, and what its answers carry.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use lunarlight_http::csp::{Csp, Directive, Source};
use lunarlight_http::{MediaType, PathTemplate, SecurityHeaders};

use crate::asset::{ASKED_AGAIN, Asset, ending};
use crate::error::{Error, Kind};
use crate::list::List;
use crate::page::{self, Held, PAGE, Page};
use crate::site::{Served, Site};

/// The media type of a WebAssembly module, which a browser compiles as it
/// arrives under this type alone.
const WASM: &str = "application/wasm";

/// The media type the page is answered as.
const HTML: &str = "text/html; charset=utf-8";

/// What makes the headers of the app's answers of the policy its page needs.
type Secured = Box<dyn FnOnce(Csp) -> SecurityHeaders + Send>;

/// A built single-page app, as it is handed over: everything it serves is
/// named here, and nothing is found by looking for it.
///
/// [`Spa::site`] checks it whole and answers what serves it.
///
/// # The paths of the app's own
///
/// The app routes in the browser, so each of its paths is answered with the
/// one page. [`Spa::path`] names each, as a path template: `/`, `/notes`,
/// `/notes/{id}`. Any other path is none of the app's, so an API's path that
/// is misspelt, and an address that leads nowhere, are a `404` and never the
/// page with a `200`, which a program reads as a success and a search engine
/// keeps.
///
/// # The policy
///
/// The page is held to the Content-Security-Policy it needs and no more,
/// made of the page itself: its own origin's files; a module of WebAssembly
/// compiled, where a file is one; the inline scripts and styles that are in
/// it as it is handed over, each by its SHA-256; no other inline script,
/// style or handler; no plugin and no `<base>`. What comes from another
/// origin, or out of a `data:` address, is let in where [`Spa::outside`]
/// names it, and a page that loads such a thing unnamed is refused.
///
/// - **`'wasm-unsafe-eval'` and not `'unsafe-eval'`.** The first lets a
///   script compile WebAssembly, which reaches nothing it is not handed. The
///   second lets it run any text as a script too, which is what an attacker
///   who got a text into the page needs.
/// - **A hash and not a nonce.** A nonce is of one answer, so a page that
///   has one is kept by nobody. This page is kept, and asked after with its
///   `ETag`: the `304` names the same hashes, which still are those of the
///   scripts in the page the browser holds.
///
/// ```
/// use lunarlight_http::Headers;
/// use lunarlight_spa::{Asset, Page, Spa};
///
/// let page = r#"<!doctype html><script type="module" src="/app-3f9c2a1b.js"></script>"#;
/// let site = Spa::new(Page::new(page.as_bytes()))
///     .asset(Asset::hashed("/app-3f9c2a1b.js", "text/javascript", &b"start()"[..]))
///     .path("/")
///     .path("/notes/{id}")
///     .site()?;
///
/// let none = Headers::new();
/// let script = site.answer("GET", "/app-3f9c2a1b.js", &none).ok_or("a file")?;
/// assert_eq!(script.header("cache-control"), Some("public, max-age=31536000, immutable"));
/// let note = site.answer("GET", "/notes/7", &none).ok_or("a path of the app's")?;
/// assert_eq!((note.status(), note.body()), (200, page.as_bytes()));
/// assert_eq!(note.header("cache-control"), Some("no-cache"));
/// assert!(site.answer("GET", "/app-0ld0ld00.js", &none).is_none());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Spa {
    page: Page,
    assets: Vec<Asset>,
    paths: Vec<String>,
    elsewhere: Vec<String>,
    outside: Vec<(Directive, Source)>,
    secured: Secured,
}

impl Spa {
    /// The app of `page`, with no file beside it and no path yet.
    #[must_use]
    pub fn new(page: Page) -> Self {
        Self {
            page,
            assets: Vec::new(),
            paths: Vec::new(),
            elsewhere: Vec::new(),
            outside: Vec::new(),
            secured: Box::new(|policy| SecurityHeaders::strict().csp(policy)),
        }
    }

    /// The app of the files `list` names, the bytes of each given by `read`
    /// for its name: from what is embedded in the program, or from a
    /// directory the host read at its start.
    ///
    /// Its paths are still to be named, with [`path`](Self::path): a build
    /// knows the files and not the routes.
    ///
    /// # Errors
    ///
    /// [`Kind::Missing`] where `read` gives no bytes for a file, and
    /// [`Kind::Length`] where they are of another length than the list says.
    pub fn of<B: Into<Cow<'static, [u8]>>>(
        list: &List,
        mut read: impl FnMut(&str) -> Option<B>,
    ) -> Result<Self, Error> {
        let content = list.page().content(&mut read)?;
        let mut spa = Self::new(Page { content });
        for listed in list.files() {
            spa.assets.push(Asset {
                path: listed.path.clone(),
                media: listed.media.clone(),
                keeping: listed.kept,
                content: listed.content.content(&mut read)?,
            });
        }
        Ok(spa)
    }

    /// The same app, with the file `asset`.
    #[must_use]
    pub fn asset(mut self, asset: Asset) -> Self {
        self.assets.push(asset);
        self
    }

    /// The same app, the page answered at every path of `template`, a path
    /// template of `lunarlight-http`'s.
    ///
    /// A path that ends as a file of the app does, `/old-3f9c2a1b.js` where
    /// the app has a script, is a file that is not there, and none of a
    /// template with a parameter: a browser that holds the page of an
    /// earlier build is told so, and is not handed a page to run as a
    /// script. So does one with its dot escaped or in another case,
    /// `/old%2Ejs` and `/OLD.JS`.
    #[must_use]
    pub fn path(mut self, template: impl Into<String>) -> Self {
        self.paths.push(template.into());
        self
    }

    /// The same app, whose page may name `path`, which is no file of it and
    /// is answered by the application otherwise: an answer of its API the
    /// page has the browser fetch ahead.
    #[must_use]
    pub fn elsewhere(mut self, path: impl Into<String>) -> Self {
        self.elsewhere.push(path.into());
        self
    }

    /// The same app, whose page may load what `directive` is of from `source`
    /// too: a script of another origin, or an icon the page holds in itself.
    ///
    /// The source is added to the policy, beside the app's own origin. The
    /// page is then held to the policy as it is sent, so one that loads
    /// from a source nobody named, which a browser would stop in silence, is
    /// refused as [`Kind::Outside`].
    ///
    /// ```
    /// use lunarlight_http::HostName;
    /// use lunarlight_http::csp::{Directive, Source};
    /// use lunarlight_spa::{Kind, Page, Spa};
    ///
    /// let page = r#"<link rel="icon" href="data:,"><script src="https://cdn.example/a.js"></script>"#;
    /// let app = || Spa::new(Page::new(page.as_bytes())).path("/");
    ///
    /// let icon = app().site().unwrap_err();
    /// assert_eq!((icon.reason(), icon.subject()), (Kind::Outside, "<link> data:"));
    ///
    /// let site = app()
    ///     .outside(Directive::ImgSrc, Source::Data)
    ///     .outside(Directive::ScriptSrc, Source::Host(HostName::new("cdn.example")?))
    ///     .site()?;
    /// let policy = site.security_headers()[0].1.as_str();
    /// assert!(policy.contains("script-src 'self' cdn.example;"));
    /// assert!(policy.contains("img-src 'self' data:"));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn outside(mut self, directive: Directive, source: Source) -> Self {
        self.outside.push((directive, source));
        self
    }

    /// The same app, its answers carrying the headers `secured` makes of the
    /// policy the page needs, in place of [`SecurityHeaders::strict`] with
    /// that policy.
    ///
    /// The policy is handed over so that it is added to and not written
    /// again: a page that asks another origin, say, sets its `connect-src`.
    ///
    /// ```
    /// use lunarlight_http::csp::{Directive, Source};
    /// use lunarlight_http::{HostName, SecurityHeaders};
    /// use lunarlight_spa::{Page, Spa};
    ///
    /// let api = HostName::new("api.example")?;
    /// let site = Spa::new(Page::new(&b"<p>notes</p>"[..]))
    ///     .path("/")
    ///     .security_headers(move |policy| {
    ///         let asked = [Source::SelfOnly, Source::Host(api)];
    ///         SecurityHeaders::strict().csp(policy.set(Directive::ConnectSrc, asked))
    ///     })
    ///     .site()?;
    /// let policy = site.security_headers()[0].1.as_str();
    /// assert!(policy.contains("connect-src 'self' api.example"));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn security_headers(
        mut self,
        secured: impl FnOnce(Csp) -> SecurityHeaders + Send + 'static,
    ) -> Self {
        self.secured = Box::new(secured);
        self
    }

    /// The app checked whole, and ready to answer.
    ///
    /// # Errors
    ///
    /// An [`Error`] of the first thing that is wrong, by the kind [`Kind`]
    /// says and with what it is wrong with: a file whose path, name, type or
    /// gzip is no good, one the page names and nobody gave, a path that is
    /// given twice, or something in the page the policy it is sent with would
    /// stop.
    pub fn site(self) -> Result<Site, Error> {
        self.page.content.check(PAGE)?;
        let held = page::held(self.page.content.plain.bytes())?;
        let modules = self.assets.iter().any(is_module);
        let mut assets = BTreeMap::new();
        let mut endings = BTreeSet::new();
        for asset in self.assets {
            asset.check()?;
            endings.extend(ending(&asset.path));
            let served = Served::new(asset.content, asset.media, asset.keeping.said());
            if assets.insert(asset.path.clone(), served).is_some() {
                return Err(Error::new(Kind::Repeated, asset.path));
            }
        }
        for name in &held.names {
            if !assets.contains_key(name) && !self.elsewhere.contains(name) {
                return Err(Error::new(Kind::Missing, name.as_str()));
            }
        }
        let mut paths: Vec<PathTemplate> = Vec::new();
        for path in self.paths {
            let Ok(template) = PathTemplate::new(&path) else {
                return Err(Error::new(Kind::Template, path));
            };
            if assets.contains_key(&path) || paths.contains(&template) {
                return Err(Error::new(Kind::Repeated, path));
            }
            paths.push(template);
        }
        if paths.is_empty() {
            return Err(Error::new(Kind::Pathless, ""));
        }
        // No nonce, as the page has none, and no word of TLS, which the host
        // that ends the connection knows.
        let secured = (self.secured)(policy(&held, modules, &self.outside));
        let security = secured.write(None, false);
        let sent = security
            .iter()
            .find(|(name, _)| *name == "content-security-policy");
        let sent = sent.map_or("", |(_, policy)| policy.as_str());
        let mut outside = held.outside.iter();
        if let Some(stopped) = outside.find(|outside| !outside.is_let_in(sent)) {
            return Err(Error::new(Kind::Outside, stopped.subject()));
        }
        Ok(Site {
            assets,
            endings,
            page: Served::new(self.page.content, HTML.to_owned(), ASKED_AGAIN),
            paths,
            security,
        })
    }
}

/// How much was handed over: the files are the application's, and are not
/// printed.
impl fmt::Debug for Spa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Spa")
            .field("assets", &self.assets.len())
            .field("paths", &self.paths)
            .finish_non_exhaustive()
    }
}

/// Whether `asset` is a WebAssembly module.
fn is_module(asset: &Asset) -> bool {
    MediaType::parse(&asset.media).is_some_and(|media| media.essence() == WASM)
}

/// The policy of a page that holds `held`, whose app has `modules` of
/// WebAssembly or has none, and may load what `outside` names.
fn policy(held: &Held, modules: bool, outside: &[(Directive, Source)]) -> Csp {
    let compiled = modules.then_some(Source::WasmUnsafeEval);
    let scripts = held.scripts.iter().copied().map(Source::Sha256);
    let styles = held.styles.iter().copied().map(Source::Sha256);
    let own = [Source::SelfOnly];
    let named = |directive: Directive| {
        let sources = outside.iter().filter(move |(held, _)| *held == directive);
        sources.map(|(_, source)| source.clone())
    };
    let policy = Csp::strict()
        .set(
            Directive::ScriptSrc,
            own.clone()
                .into_iter()
                .chain(compiled)
                .chain(scripts)
                .chain(named(Directive::ScriptSrc)),
        )
        .set(
            Directive::StyleSrc,
            own.clone()
                .into_iter()
                .chain(styles)
                .chain(named(Directive::StyleSrc)),
        );
    let others = outside.iter().map(|(directive, _)| *directive);
    let others = others.filter(|it| !matches!(it, Directive::ScriptSrc | Directive::StyleSrc));
    others.fold(policy, |policy, directive| {
        policy.set(directive, own.clone().into_iter().chain(named(directive)))
    })
}
