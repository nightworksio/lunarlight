//! The shared vectors of `vectors/spa/`, run through this crate.
//!
//! # The shape of a vector
//!
//! - `serve/…`: `input` is `{ "page", "files", "paths", "ask" }`, the page's
//!   HTML, the files beside it, the paths of the app's own, and the requests
//!   made in order. A file is `{ "path", "media", "kept", "text" }`, `kept`
//!   being `year` or `asked`, and may have `br`, a text that stands for its
//!   brotli, and `gzip`, its gzip in base64. A request is `{ "method",
//!   "path" }`, and may have `headers`, each `[name, value]`. `outside`, where
//!   it is there, is each source the page may load from beside its own
//!   origin, `[directive, source]`, the source a host or `data:`.
//!
//!   `expect.ok` is each answer in order: `null` for a path that is none of
//!   the app's, or `{ "status", "headers", "body" }`, the headers an object
//!   without the security ones, and the body as text. The security headers
//!   are answered once, beside the answers: `{ "answers", "security" }`. An
//!   app that is not served is `expect.error`, the kind.
//! - `list/…`: `input` is `{ "list", "files" }`, a build's list as JSON and
//!   the text of each file by its name, and `expect.ok` is each file's path,
//!   in the order of the list, with the `ETag` of each form it has:
//!   `{ "path", "plain" }` and `br` or `gzip`; the list is written again as
//!   the same JSON. One that is refused is `expect.error`, the kind.

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;

    use lunarlight_encoding::decode_base64;
    use lunarlight_http::csp::{Directive, Source};
    use lunarlight_http::{Headers, HostName};
    use lunarlight_spa::{Asset, Coding, Error, Keeping, List, Page, Site, Spa};
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Map, Value, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Serve {
        page: String,
        files: Vec<File>,
        paths: Vec<String>,
        #[serde(default)]
        outside: Vec<(String, String)>,
        ask: Vec<Ask>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct File {
        path: String,
        media: String,
        kept: Keeping,
        text: String,
        br: Option<String>,
        gzip: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Ask {
        method: String,
        path: String,
        #[serde(default)]
        headers: Vec<(String, String)>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Listed {
        list: Value,
        files: BTreeMap<String, String>,
    }

    fn asset(file: File) -> Asset {
        let bytes = file.text.into_bytes();
        let mut asset = match file.kept {
            Keeping::Year => Asset::hashed(file.path, file.media, bytes),
            _ => Asset::named(file.path, file.media, bytes),
        };
        if let Some(br) = file.br {
            asset = asset.packed(Coding::Brotli, br.into_bytes());
        }
        if let Some(gzip) = file.gzip {
            asset = asset.packed(Coding::Gzip, decode_base64(&gzip).unwrap());
        }
        asset
    }

    /// `headers` as an object.
    fn object<'h>(headers: impl Iterator<Item = (&'static str, &'h str)>) -> Map<String, Value> {
        headers
            .map(|(name, value)| (name.to_owned(), json!(value)))
            .collect()
    }

    /// The security headers of `site`, as an answer hands its own.
    fn security(site: &Site) -> impl Iterator<Item = (&'static str, &str)> {
        let headers = site.security_headers().iter();
        headers.map(|(name, value)| (*name, value.as_str()))
    }

    fn answered(site: &Site, ask: Ask) -> Value {
        let headers = Headers::received(ask.headers);
        let Some(answer) = site.answer(&ask.method, &ask.path, &headers) else {
            return Value::Null;
        };
        let headers: Vec<_> = answer.headers().collect();
        let security: Vec<_> = security(site).collect();
        let own = headers.strip_suffix(security.as_slice()).unwrap();
        json!({
            "status": answer.status(),
            "headers": object(own.iter().copied()),
            "body": std::str::from_utf8(answer.body()).unwrap(),
        })
    }

    /// The directive `name` and the source `written`.
    fn source(name: &str, written: &str) -> (Directive, Source) {
        let directives = [Directive::ScriptSrc, Directive::StyleSrc, Directive::ImgSrc];
        let directive = directives.into_iter().find(|it| it.name() == name);
        let source = match written {
            "data:" => Source::Data,
            host => Source::Host(HostName::new(host).unwrap()),
        };
        (directive.unwrap(), source)
    }

    fn serve(input: Serve) -> Result<Value, Error> {
        let page = Page::new(input.page.into_bytes());
        let spa = input.files.into_iter().map(asset);
        let spa = spa.fold(Spa::new(page), Spa::asset);
        let spa = input.outside.iter().fold(spa, |spa, (name, written)| {
            let (directive, source) = source(name, written);
            spa.outside(directive, source)
        });
        let site = input.paths.into_iter().fold(spa, Spa::path).site()?;
        let answers = input.ask.into_iter().map(|ask| answered(&site, ask));
        let answers: Vec<Value> = answers.collect();
        Ok(json!({ "answers": answers, "security": object(security(&site)) }))
    }

    fn list(input: &Listed) -> Result<Value, Error> {
        let list = List::read(&input.list.to_string())?;
        let again: Value = serde_json::from_str(&list.write()).unwrap();
        assert_eq!(again, input.list);
        let read = |name: &str| {
            let text = input.files.get(name);
            text.map(|text| text.clone().into_bytes())
        };
        let site = Spa::of(&list, read)?.path("/").site()?;
        let files = site.paths().map(|path| {
            let mut tags = Map::new();
            tags.insert("path".to_owned(), json!(path));
            for (form, accepted) in [("plain", "identity"), ("br", "br"), ("gzip", "gzip")] {
                let asked = Headers::received([("Accept-Encoding", accepted)]);
                let answer = site.answer("GET", path, &asked).unwrap();
                let coding = answer.header("content-encoding").unwrap_or("plain");
                if coding == form {
                    tags.insert(form.to_owned(), json!(answer.header("etag")));
                }
            }
            Value::Object(tags)
        });
        Ok(files.collect())
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let answered = lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/spa"),
            "spa",
            |vector: Vector| {
                let answer = match vector.case.split('/').next() {
                    Some("serve") => serve(serde_json::from_value(vector.input).unwrap()),
                    Some("list") => list(&serde_json::from_value(vector.input).unwrap()),
                    other => panic!("no kind {other:?}"),
                };
                let answer = match answer {
                    Ok(answer) => json!({ "ok": answer }),
                    Err(error) => json!({ "error": error.kind() }),
                };
                (vector.expect, answer)
            },
        )
        .unwrap();
        assert!(answered >= 12);
    }
}
