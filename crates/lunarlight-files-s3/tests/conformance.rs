//! A bucket passes the suite every implementation of the files port
//! passes, over a stand-in for S3 held in memory that answers each request
//! as S3 does, and passes it again over what a run before left.

#[cfg(test)]
mod conformance {
    use std::collections::BTreeMap;
    use std::fmt::Write as _;
    use std::future::{Future, ready};
    use std::sync::{Arc, Mutex};

    use lunarlight_encoding::percent::{Kept, decode, encode};
    use lunarlight_files_s3::{Bucket, Credentials, S3Files, S3Objects};
    use lunarlight_http::range;
    use lunarlight_http::{Headers, Http, HttpError, Method, Request, Response, UnansweredKind};
    use lunarlight_secret::Secret;
    use lunarlight_testkit::conformance::{files_conformance, opened_conformance};
    use lunarlight_testkit::{StoppedClock, answered};

    /// Where the stand-in's bucket is.
    const BUCKET: &str = "http://127.0.0.1:9000/notes/";

    /// S3 in memory: the objects of one bucket, each request answered as S3
    /// answers it, a key that is not there `404` with its error document, a
    /// put that an object already there refuses `412`, an object asked
    /// after with its length, its tag and when it was last put, a range of one
    /// where the tag it is asked by is its own, and its keys listed below a
    /// prefix and after a key, each name escaped.
    #[derive(Default)]
    struct Stand(Mutex<BTreeMap<String, Vec<u8>>>);

    /// The text `escaped` writes.
    fn text(escaped: &str) -> String {
        String::from_utf8(decode(escaped)).unwrap()
    }

    /// S3's answer to a listing asked for by `query`, of the keys `held`:
    /// those that begin with its prefix and sort after its `start-after`,
    /// and, where it names a delimiter, what those with one after the
    /// prefix begin with, once each.
    fn listing(held: &BTreeMap<String, Vec<u8>>, query: &str) -> Response {
        let value = |name: &str| {
            let mut pairs = query.split('&').filter_map(|pair| pair.split_once('='));
            let found = pairs.find(|pair| pair.0 == name);
            found.map(|pair| text(pair.1)).unwrap_or_default()
        };
        assert_eq!(
            (value("list-type"), value("encoding-type")),
            ("2".to_owned(), "url".to_owned())
        );
        let (prefix, after, delimiter) =
            (value("prefix"), value("start-after"), value("delimiter"));
        let escaped = |name: &str| encode(name.as_bytes(), Kept::UNRESERVED);
        let mut named = String::new();
        let mut rolled: Vec<String> = Vec::new();
        let below = held
            .keys()
            .filter(|key| key.starts_with(&prefix) && **key > after);
        for key in below {
            let rest = key.strip_prefix(&prefix).unwrap();
            match rest.split_once('/') {
                Some((first, _)) if delimiter == "/" => {
                    let begins = format!("{prefix}{first}/");
                    if rolled.last() != Some(&begins) {
                        rolled.push(begins);
                    }
                }
                _ => write!(named, "<Contents><Key>{}</Key></Contents>", escaped(key)).unwrap(),
            }
        }
        for begins in rolled {
            let begins = escaped(&begins);
            write!(
                named,
                "<CommonPrefixes><Prefix>{begins}</Prefix></CommonPrefixes>"
            )
            .unwrap();
        }
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ListBucketResult><EncodingType>url</EncodingType>\
             <IsTruncated>false</IsTruncated>{named}</ListBucketResult>"
        );
        Response::new(200, Headers::new(), body)
    }

    /// The entity tag of `object`, which another of other bytes has not.
    fn tag(object: &[u8]) -> String {
        let sum = object.iter().fold(7_u64, |sum, byte| {
            sum.wrapping_mul(31).wrapping_add(u64::from(*byte))
        });
        format!("\"{sum:x}\"")
    }

    /// S3's answer to `request`, a read of `object`: the whole, or the range it
    /// asks for, where the object is the one it is asked by.
    fn object(request: &Request, object: &[u8]) -> Response {
        let tag = tag(object);
        let asked = request.headers.get("if-match");
        if asked.is_some_and(|asked| asked.expose().as_str() != tag) {
            return Response::new(412, Headers::new(), "");
        }
        let length = u64::try_from(object.len()).unwrap();
        let answer = range::answer(request.method, &request.headers, length);
        let mut told = vec![
            ("ETag", tag),
            ("Last-Modified", "Mon, 14 Dec 2026 12:00:00 GMT".to_owned()),
        ];
        let range = answer.content_range();
        told.extend(range.map(|range| ("Content-Range", range.to_string())));
        let part = range.and_then(|range| range.part());
        let body = part.map_or(object, |part| {
            let first = usize::try_from(part.first()).unwrap();
            &object[first..=usize::try_from(part.last()).unwrap()]
        });
        told.push(("Content-Length", body.len().to_string()));
        let body = if request.method == Method::Head {
            &[]
        } else {
            body
        };
        Response::new(answer.status(), Headers::received(told), body)
    }

    impl Stand {
        fn answer(&self, request: &Request) -> Result<Response, HttpError> {
            if let Some(refused) = request.unsendable() {
                return Err(refused);
            }
            let signed = request.headers.get("authorization").is_some();
            let url = request.url.expose();
            let keys = BUCKET.trim_end_matches('/');
            if let Some(query) = url
                .strip_prefix(keys)
                .and_then(|rest| rest.strip_prefix('?'))
                && signed
                && request.method == Method::Get
            {
                let held = self.0.lock().unwrap();
                return Ok(listing(&held, query).within(request.reads()));
            }
            let Some(key) = url.strip_prefix(BUCKET).filter(|_| signed) else {
                return Err(HttpError::new(
                    UnansweredKind::Refused,
                    &request.url,
                    "not S3's",
                ));
            };
            let key = text(key);
            let mut held = self.0.lock().unwrap();
            let none = "<Error><Code>NoSuchKey</Code><Message>The specified key does not exist.</Message></Error>";
            let answer = match (request.method, held.get(&key)) {
                (Method::Get | Method::Head, Some(held)) => object(request, held),
                (Method::Put, Some(_)) if request.headers.get("if-none-match").is_some() => {
                    Response::new(412, Headers::new(), "")
                }
                (Method::Get | Method::Head, None) => Response::new(404, Headers::new(), none),
                (Method::Put, _) => {
                    held.insert(key, request.body.clone());
                    Response::new(200, Headers::new(), "")
                }
                (Method::Delete, _) => {
                    held.remove(&key);
                    Response::new(204, Headers::new(), "")
                }
                (method, _) => panic!("S3 is not asked {method}"),
            };
            Ok(answer.within(request.reads()))
        }
    }

    impl Http for Stand {
        fn send(
            &self,
            request: Request,
        ) -> impl Future<Output = Result<Response, HttpError>> + Send {
            ready(self.answer(&request))
        }
    }

    #[test]
    fn a_bucket_passes_again_and_again() {
        let bucket = Bucket {
            name: "notes".to_owned(),
            region: "eu-west-1".to_owned(),
            endpoint: Some("http://127.0.0.1:9000".to_owned()),
        };
        let keys = Credentials::new(Secret::new("AKIDEXAMPLE"), Secret::new("key"));
        let clock = StoppedClock::at("2026-12-14T12:00:00Z".parse().unwrap());
        let objects = S3Objects::new(&bucket, keys, Arc::new(Stand::default()), clock).unwrap();
        let files = S3Files::new(objects);
        for _ in 0..2 {
            assert_eq!(answered(files_conformance().run(&files)).unwrap(), Ok(()));
            assert_eq!(answered(opened_conformance().run(&files)).unwrap(), Ok(()));
        }
    }
}
