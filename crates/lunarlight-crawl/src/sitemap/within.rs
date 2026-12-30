//! Whether an address a sitemap lists is within the sitemap's own site.

use lunarlight_url::Url;

/// Whether `loc` is within the site of the sitemap read from `url`: the
/// same scheme, host and port, and for a page, a path under the directory
/// the sitemap is in. An address or a URL that is none is within nothing.
pub(super) fn within(url: &str, loc: &str, index: bool) -> bool {
    let (Ok(sitemap), Ok(loc)) = (Url::parse(url), Url::parse(loc)) else {
        return false;
    };
    // A `blob` URL has the origin of the URL its path writes, which is no
    // address of the site's own.
    if loc.scheme() != sitemap.scheme() || !loc.origin().same_origin(&sitemap.origin()) {
        return false;
    }
    if index {
        return true;
    }
    // A URL with a scheme, host and port has a path that starts with its
    // `/`, so the directory is always found.
    let path = sitemap.path();
    let directory = path.rfind('/').and_then(|end| path.get(..=end));
    directory.is_some_and(|directory| loc.path().starts_with(directory))
}
