//! What a page loads that is not of its own origin, and whether the policy
//! that is sent with it lets that in.

use lunarlight_http::base::origin_of;
use lunarlight_http::csp::Directive;

/// How an address that holds in itself what it names begins (RFC 2397).
const DATA: &str = "data:";

/// Something an element of the page loads that is not of its own origin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Outside {
    /// The name of the element.
    pub(crate) element: String,
    /// Where it loads it from, as the page writes it.
    pub(crate) address: String,
    /// The directive that holds it.
    pub(crate) directive: Directive,
}

impl Outside {
    /// What it is and where, for whoever reads why the app is refused. Of a
    /// `data:` address it is what it is said to be, and not what it holds.
    pub(crate) fn subject(&self) -> String {
        let shown = if self.is_data() {
            self.address.split(',').next().unwrap_or_default()
        } else {
            &self.address
        };
        format!("<{}> {shown}", self.element)
    }

    /// Whether `policy`, the header as it is sent, lets it in, read as a
    /// browser reads it: by its directive, or by `default-src` where the
    /// policy has none, and freely where it has neither.
    ///
    /// The header is what is asked, and not what the application said it
    /// wants: a source it named and then took out of the policy lets nothing
    /// in, and one it wrote into the policy itself does.
    pub(crate) fn is_let_in(&self, policy: &str) -> bool {
        let held = sources(policy, self.directive);
        let Some(sources) = held.or_else(|| sources(policy, Directive::DefaultSrc)) else {
            return true;
        };
        // A script is then let in by its hash or by another script alone.
        if self.directive == Directive::ScriptSrc && sources.contains(&"'strict-dynamic'") {
            return false;
        }
        if self.is_data() {
            return sources.contains(&DATA);
        }
        let host = self.host();
        host.is_some_and(|host| sources.iter().any(|source| lets(source, &host)))
    }

    fn is_data(&self) -> bool {
        let scheme = self.address.get(..DATA.len());
        scheme.is_some_and(|scheme| scheme.eq_ignore_ascii_case(DATA))
    }

    /// The host it is loaded from over TLS, with the port where it is
    /// another than TLS's own; none where it is loaded otherwise. A page that
    /// came over TLS loads nothing over plain HTTP.
    fn host(&self) -> Option<String> {
        let origin = if self.address.starts_with("//") {
            origin_of(&format!("https:{}", self.address))
        } else {
            origin_of(&self.address)
        };
        origin?.strip_prefix("https://").map(str::to_owned)
    }
}

/// The sources `policy` gives `directive`, where it names it.
fn sources(policy: &str, directive: Directive) -> Option<Vec<&str>> {
    policy.split(';').find_map(|held| {
        let mut words = held.split_ascii_whitespace();
        (words.next() == Some(directive.name())).then(|| words.collect())
    })
}

/// Whether `source` lets in what comes from `host` over TLS.
fn lets(source: &str, host: &str) -> bool {
    let under = source.strip_prefix("*.").is_some_and(|name| {
        let before = host.strip_suffix(name);
        before.is_some_and(|before| before.ends_with('.'))
    });
    source == "https:" || source == host || under
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outside(directive: Directive, address: &str) -> Outside {
        Outside {
            element: "link".to_owned(),
            address: address.to_owned(),
            directive,
        }
    }

    #[test]
    fn a_source_lets_in_its_own_host_over_tls() {
        let script = |address: &str, sources: &str| {
            let policy = format!("default-src 'none'; script-src {sources}; img-src 'self'");
            outside(Directive::ScriptSrc, address).is_let_in(&policy)
        };
        for (address, sources) in [
            ("https://cdn.example/a.js", "'self' cdn.example"),
            ("HTTPS://CDN.example:443/a.js", "cdn.example"),
            ("//cdn.example/a.js", "cdn.example"),
            ("https://cdn.example:8443/a.js", "cdn.example:8443"),
            ("https://a.cdn.example/a.js", "*.cdn.example"),
            ("https://cdn.example/a.js", "https:"),
        ] {
            assert!(script(address, sources), "{address} by {sources}");
        }
        for (address, sources) in [
            ("https://cdn.example/a.js", "'self'"),
            ("https://cdn.example/a.js", "'none'"),
            ("https://cdn.example/a.js", "data:"),
            ("https://cdn.example/a.js", "other.example"),
            ("https://cdn.example:8443/a.js", "cdn.example"),
            ("https://cdn.example/a.js", "*.cdn.example"),
            ("https://notcdn.example/a.js", "*.cdn.example"),
            ("https://cdn.example/a.js", "cdn.example 'strict-dynamic'"),
            // What a page over TLS does not load, and what names no host.
            ("http://cdn.example/a.js", "cdn.example https:"),
            ("blob:https://cdn.example/a", "cdn.example https:"),
            ("https://cdn.example\\@evil.example/", "cdn.example https:"),
        ] {
            assert!(!script(address, sources), "{address} by {sources}");
        }
    }

    #[test]
    fn what_no_directive_names_is_held_by_the_default() {
        let icon = outside(Directive::ImgSrc, "DATA:image/png;base64,AAAA");
        assert!(icon.is_let_in("default-src 'none'; img-src data:"));
        assert!(icon.is_let_in("default-src 'self' data:"));
        assert!(!icon.is_let_in("default-src data:; img-src 'self'"));
        assert!(!icon.is_let_in("default-src 'self' https:"));
        // A page with no policy, or with one that says nothing of it, is
        // held to nothing.
        assert!(icon.is_let_in(""));
        assert!(icon.is_let_in("frame-ancestors 'none'"));
        // Only a script is loaded by another script's leave.
        let image = outside(Directive::ImgSrc, "//cdn.example/a.png");
        assert!(image.is_let_in("default-src 'strict-dynamic' cdn.example"));
    }

    #[test]
    fn it_is_named_by_what_it_is_and_where() {
        let subject = |address| outside(Directive::ImgSrc, address).subject();
        assert_eq!(subject("//cdn.example/a,b"), "<link> //cdn.example/a,b");
        assert_eq!(
            subject("data:image/png;base64,AAAA"),
            "<link> data:image/png;base64"
        );
    }
}
