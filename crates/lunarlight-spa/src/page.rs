//! The app's one page: what it loads, and what is inline in it, read as a
//! browser reads it.

use std::borrow::Cow;

use lunarlight_crypto::Digest;
use lunarlight_http::csp::Directive;
use lunarlight_xml::{Element, Event, Options, Reader};

use crate::content::{Coding, Content, Form};
use crate::error::{Error, Kind};
use crate::outside::Outside;

/// What the page is called where a fault is with the whole of it.
pub(crate) const PAGE: &str = "the page";

/// How deep the page's elements are read. Deeper ones are read beside each
/// other, as a browser puts them.
const MOST_DEPTH: usize = 128;

/// What a `<link>` is to the page where its file is loaded with it.
const LOADED: [&str; 7] = [
    "apple-touch-icon",
    "icon",
    "manifest",
    "mask-icon",
    "modulepreload",
    "preload",
    "stylesheet",
];

/// The app's page: an HTML document that loads the rest.
///
/// It is checked with the rest of the app, by [`Spa::site`](crate::Spa::site).
#[derive(Debug, Clone)]
pub struct Page {
    pub(crate) content: Content,
}

impl Page {
    /// The page `html`, in UTF-8.
    #[must_use]
    pub fn new(html: impl Into<Cow<'static, [u8]>>) -> Self {
        Self {
            content: Content::new(Form::new(html)),
        }
    }

    /// The same page, packed in `coding` beforehand as `bytes`.
    #[must_use]
    pub fn packed(mut self, coding: Coding, bytes: impl Into<Cow<'static, [u8]>>) -> Self {
        self.content = self.content.packed(coding, bytes);
        self
    }
}

/// What a page holds that its policy and the app's files have to answer for.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Held {
    /// The SHA-256 of the text of each inline script.
    pub(crate) scripts: Vec<[u8; 32]>,
    /// The SHA-256 of the text of each inline style.
    pub(crate) styles: Vec<[u8; 32]>,
    /// The path of each file of its own origin it loads.
    pub(crate) names: Vec<String>,
    /// Each thing it loads that is not of its own origin.
    pub(crate) outside: Vec<Outside>,
}

/// Where an address of the page leads.
enum Address {
    /// To nothing that is loaded: it is empty, or a place in the page.
    Nowhere,
    /// To the file at a path of the page's own origin.
    Own(String),
    /// To another origin, or to what it holds in itself.
    Outside(String),
}

/// An element whose text is a script or a style, just opened.
#[derive(Clone, Copy)]
enum Opened {
    Script,
    Style,
}

/// What the page `html` holds.
///
/// The text of an inline script is what a browser hashes, its line ends made
/// one line feed each, as HTML reads them: a page written with the line ends
/// of Windows has the policy of the same page written without.
///
/// # Errors
///
/// [`Kind::Html`] where it is not UTF-8 or ends inside a tag,
/// [`Kind::Base`] where it has a `<base>`, [`Kind::Inline`] where an
/// element has a script or a style in an attribute, and [`Kind::Relative`]
/// where it names a file by an address that is not from the root.
pub(crate) fn held(html: &[u8]) -> Result<Held, Error> {
    let unread = || Error::new(Kind::Html, "");
    let html = std::str::from_utf8(html).map_err(|_| unread())?;
    let mut reader = Reader::new(html, Options::new(MOST_DEPTH).html().flat());
    let mut held = Held::default();
    let mut opened = None;
    // An element takes three bytes at least and gives two events, and
    // anything else a byte and one, so this is every event and the end.
    let events = (0..=html.len()).map(|_| reader.read());
    for event in events.take_while(|event| !matches!(event, Ok(Event::Eof))) {
        match event.map_err(|_| unread())? {
            Event::Start(element) => {
                checked(&element)?;
                match loaded(&element)? {
                    Address::Nowhere => {}
                    Address::Own(path) => held.names.push(path),
                    Address::Outside(address) => {
                        let name = element.name();
                        let directives = held_by(&element).into_iter();
                        held.outside.extend(directives.map(|directive| Outside {
                            element: name.to_ascii_lowercase(),
                            address: address.clone(),
                            directive,
                        }));
                    }
                }
                opened = opens(&element);
            }
            Event::Text(text) => match opened.take() {
                Some(Opened::Script) => held.scripts.push(*Digest::of(text.as_str()).as_bytes()),
                Some(Opened::Style) => held.styles.push(*Digest::of(text.as_str()).as_bytes()),
                None => {}
            },
            _ => opened = None,
        }
    }
    Ok(held)
}

/// What of a page's policy the text of `element` is held to: a script that
/// names no file, or a style.
fn opens(element: &Element<'_>) -> Option<Opened> {
    let is = |name: &str| element.name().eq_ignore_ascii_case(name);
    if is("script") && element.attribute("src").is_none() {
        Some(Opened::Script)
    } else if is("style") {
        Some(Opened::Style)
    } else {
        None
    }
}

/// Refuses `element` where the page's policy would stop it in silence.
fn checked(element: &Element<'_>) -> Result<(), Error> {
    let name = element.name();
    if name.eq_ignore_ascii_case("base") {
        return Err(Error::new(Kind::Base, name));
    }
    let inline = element.attributes().iter().find(|attribute| {
        let attribute = attribute.name().to_ascii_lowercase();
        attribute == "style" || attribute.starts_with("on")
    });
    match inline {
        Some(attribute) => {
            let subject = format!("<{name} {}>", attribute.name());
            Err(Error::new(Kind::Inline, subject))
        }
        None => Ok(()),
    }
}

/// Where the file `element` loads with the page is, where it loads one.
fn loaded(element: &Element<'_>) -> Result<Address, Error> {
    let attribute = match element.name().to_ascii_lowercase().as_str() {
        "script" | "img" => "src",
        "link" if is_loaded(element.value("rel").unwrap_or_default()) => "href",
        _ => return Ok(Address::Nowhere),
    };
    element
        .value(attribute)
        .map_or(Ok(Address::Nowhere), address)
}

/// The directives of a policy that hold what `element` loads: one for each
/// thing a `<link>` is to the page.
fn held_by(element: &Element<'_>) -> Vec<Directive> {
    match element.name().to_ascii_lowercase().as_str() {
        "script" => vec![Directive::ScriptSrc],
        "img" => vec![Directive::ImgSrc],
        _ => {
            let words = element.value("rel").unwrap_or_default();
            let fetched_as = element.value("as").unwrap_or_default();
            let words = words.split_ascii_whitespace();
            words.filter_map(|word| linked(word, fetched_as)).collect()
        }
    }
}

/// The directive that holds what a `<link>` that is `word` to the page
/// loads. A `preload` says by its `as` what it is, and one that says nothing a
/// browser knows is not loaded.
fn linked(word: &str, fetched_as: &str) -> Option<Directive> {
    Some(match word.to_ascii_lowercase().as_str() {
        "stylesheet" => Directive::StyleSrc,
        "apple-touch-icon" | "icon" | "mask-icon" => Directive::ImgSrc,
        "manifest" => Directive::ManifestSrc,
        "modulepreload" => Directive::ScriptSrc,
        "preload" => match fetched_as.to_ascii_lowercase().as_str() {
            "fetch" => Directive::ConnectSrc,
            "font" => Directive::FontSrc,
            "image" => Directive::ImgSrc,
            "script" => Directive::ScriptSrc,
            "style" => Directive::StyleSrc,
            "track" => Directive::MediaSrc,
            _ => return None,
        },
        _ => return None,
    })
}

/// Whether a `<link>` whose `rel` is `said` is loaded with the page.
fn is_loaded(said: &str) -> bool {
    said.split_ascii_whitespace().any(|word| {
        LOADED
            .iter()
            .any(|loaded| word.eq_ignore_ascii_case(loaded))
    })
}

/// Where `address` leads: to another origin where it has a scheme or a host of
/// its own.
///
/// # Errors
///
/// [`Kind::Relative`] where it is read against the path the page is at: the
/// page is one document at many paths.
fn address(address: &str) -> Result<Address, Error> {
    let address = address.trim_ascii();
    let path = address.split(['?', '#']).next().unwrap_or_default();
    let first = path.split('/').next().unwrap_or_default();
    if path.is_empty() {
        return Ok(Address::Nowhere);
    }
    if path.starts_with("//") || first.contains(':') {
        return Ok(Address::Outside(address.to_owned()));
    }
    if !path.starts_with('/') {
        return Err(Error::new(Kind::Relative, address));
    }
    Ok(Address::Own(path.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(html: &str) -> (Kind, String) {
        let error = held(html.as_bytes()).unwrap_err();
        (error.reason(), error.subject().to_owned())
    }

    #[test]
    fn a_page_s_scripts_and_styles_are_hashed_as_a_browser_reads_them() {
        let page = "<!doctype html><title>style</title>\
            <script type=\"module\">\r\nimport(\"/a.js\")\r\n</script>\
            <STYLE>p { color: red }</STYLE><script></script>text\
            <script src=\"/b.js\">passed over</script>";
        let held = held(page.as_bytes()).unwrap();
        assert_eq!(
            held.scripts,
            [*Digest::of("\nimport(\"/a.js\")\n").as_bytes()]
        );
        assert_eq!(held.styles, [*Digest::of("p { color: red }").as_bytes()]);
        assert_eq!(held.names, ["/b.js"]);
    }

    #[test]
    fn a_page_names_the_files_it_loads_from_its_own_origin() {
        let page = r##"
            <link rel="preload" href="/a_bg.wasm?v=1#x" as="fetch">
            <link rel="Alternate StyleSheet" href=" /a.css ">
            <link rel="canonical" href="https://a.example/">
            <link rel="next" href="page/2">
            <link rel="icon" href="data:,">
            <link href="b.css">
            <link rel="manifest">
            <script src="https://cdn.example/a.js"></script>
            <script src="//cdn.example/a.js"></script>
            <img src="#here"><img src="/a.png"><a href="b">b</a>"##;
        let held = held(page.as_bytes()).unwrap();
        assert_eq!(held.names, ["/a_bg.wasm", "/a.css", "/a.png"]);
        let outside: Vec<String> = held.outside.iter().map(Outside::subject).collect();
        assert_eq!(
            outside,
            [
                "<link> data:",
                "<script> https://cdn.example/a.js",
                "<script> //cdn.example/a.js",
            ]
        );
        for word in LOADED {
            assert!(is_loaded(word), "{word}");
        }
    }

    #[test]
    fn what_a_page_loads_from_outside_is_held_by_the_directive_of_what_it_is() {
        let by = |element: &str| {
            let page = element.replace('@', "=\"https://cdn.example/a\"");
            let held = held(page.as_bytes()).unwrap();
            assert_eq!(held.names, Vec::<String>::new());
            let names = held.outside.iter().map(|one| one.directive.name());
            names.collect::<Vec<_>>().join(" ")
        };
        for (element, directives) in [
            ("<SCRIPT src@></SCRIPT>", "script-src"),
            ("<img src@>", "img-src"),
            ("<link rel=stylesheet href@>", "style-src"),
            ("<link rel=\"Shortcut ICON\" href@>", "img-src"),
            ("<link rel=apple-touch-icon href@>", "img-src"),
            ("<link rel=mask-icon href@>", "img-src"),
            ("<link rel=manifest href@>", "manifest-src"),
            ("<link rel=modulepreload href@>", "script-src"),
            ("<link rel=preload as=fetch href@>", "connect-src"),
            ("<link rel=preload as=FONT href@>", "font-src"),
            ("<link rel=preload as=image href@>", "img-src"),
            ("<link rel=preload as=script href@>", "script-src"),
            ("<link rel=preload as=track href@>", "media-src"),
            (
                "<link rel=\"preload stylesheet\" as=style href@>",
                "style-src style-src",
            ),
            ("<link rel=preload href@>", ""),
            ("<link rel=canonical href@>", ""),
            ("<a href@>a</a>", ""),
        ] {
            assert_eq!(by(element), directives, "{element}");
        }
    }

    #[test]
    fn what_the_policy_would_stop_is_refused() {
        let inline = |subject: &str| (Kind::Inline, subject.to_owned());
        assert_eq!(refused("<p onClick=\"a()\">"), inline("<p onClick>"));
        assert_eq!(refused("<p id=a style=\"b\">"), inline("<p style>"));
        assert_eq!(
            refused("<base href=\"/\">"),
            (Kind::Base, "base".to_owned())
        );
        let relative = (Kind::Relative, "a.js".to_owned());
        assert_eq!(refused("<script src=\"a.js\"></script>"), relative);
        let relative = (Kind::Relative, "a/b:c.js".to_owned());
        assert_eq!(refused("<script src=\"a/b:c.js\"></script>"), relative);
        assert_eq!(refused("<p"), (Kind::Html, String::new()));
        assert_eq!(held(b"\xff").unwrap_err().reason(), Kind::Html);
    }

    #[test]
    fn every_event_of_the_densest_page_is_read() {
        let page = format!("{}<img src=\"/last.png\">", "<b>".repeat(500));
        assert_eq!(held(page.as_bytes()).unwrap().names, ["/last.png"]);
        let page = format!("{}<img src=\"/last.png\">", "a<b>".repeat(500));
        assert_eq!(held(page.as_bytes()).unwrap().names, ["/last.png"]);
        assert_eq!(held(b"").unwrap(), Held::default());
    }
}
