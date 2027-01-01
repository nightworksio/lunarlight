//! A bucket passes the suites every store of objects and every
//! implementation of the files port pass, over a stand-in for S3 held in
//! memory that answers each request as S3 does, and passes them again over
//! what a run before left.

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
    use lunarlight_testkit::conformance::{
        files_conformance, objects_conformance, opened_conformance, parted_conformance,
        ranged_conformance, staged_conformance,
    };
    use lunarlight_testkit::{StoppedClock, answered};

    /// Where the stand-in's bucket is.
    const BUCKET: &str = "http://127.0.0.1:9000/notes/";

    /// S3 in memory: the objects of one bucket, each request answered as S3
    /// answers it, a key that is not there `404` with its error document, a
    /// put that an object already there refuses `412`, an object asked
    /// after with its length, its tag and when it was last put, a range of one
    /// where the tag it is asked by is its own, and its keys listed below a
    /// prefix and after a key, each name escaped. Beside them are the uploads
    /// in parts under way.
    #[derive(Default)]
    struct Stand(Mutex<BTreeMap<String, Vec<u8>>>, Mutex<Uploads>);

    /// The uploads in parts under way, by the name each was given, and how
    /// many were begun.
    #[derive(Default)]
    struct Uploads {
        begun: u32,
        under_way: BTreeMap<String, Upload>,
    }

    /// An upload under way: the key it is to, and its parts by their numbers.
    struct Upload {
        key: String,
        parts: BTreeMap<u16, Vec<u8>>,
    }

    /// The text `escaped` writes.
    fn text(escaped: &str) -> String {
        String::from_utf8(decode(escaped)).unwrap()
    }

    /// What `query` gives `name`, or nothing where it does not name it.
    fn queried(query: &str, name: &str) -> String {
        let mut pairs = query.split('&').filter_map(|pair| pair.split_once('='));
        let found = pairs.find(|pair| pair.0 == name);
        found.map(|pair| text(pair.1)).unwrap_or_default()
    }

    /// S3's refusal `status` with the error `code`.
    fn error(status: u16, code: &str) -> Response {
        let body = format!("<Error><Code>{code}</Code><Message>Refused.</Message></Error>");
        Response::new(status, Headers::new(), body)
    }

    impl Uploads {
        /// S3's answer to a listing of the uploads under way asked for by
        /// `query`: those to a key that begins with its prefix, after the one
        /// it marks.
        fn listing(&self, query: &str) -> Response {
            let prefix = queried(query, "prefix");
            let after = (
                queried(query, "key-marker"),
                queried(query, "upload-id-marker"),
            );
            let mut left: Vec<(&String, &String)> = self
                .under_way
                .iter()
                .map(|(id, upload)| (&upload.key, id))
                .filter(|(key, id)| key.starts_with(&prefix) && (*key, *id) > (&after.0, &after.1))
                .collect();
            left.sort();
            let mut named = String::new();
            for (key, id) in left {
                let key = encode(key.as_bytes(), Kept::UNRESERVED);
                write!(
                    named,
                    "<Upload><Key>{key}</Key><UploadId>{id}</UploadId>\
                     <Initiated>2026-12-14T12:00:00.000Z</Initiated></Upload>"
                )
                .unwrap();
            }
            let body = format!(
                "<ListMultipartUploadsResult><EncodingType>url</EncodingType>{named}\
                 </ListMultipartUploadsResult>"
            );
            Response::new(200, Headers::new(), body)
        }

        /// S3's answer to `request` of an upload to `key`, asked by `query`,
        /// which puts an upload joined among the objects `held`.
        fn answer(
            &mut self,
            request: &Request,
            key: &str,
            query: &str,
            held: &mut BTreeMap<String, Vec<u8>>,
        ) -> Response {
            if query == "uploads=" {
                self.begun += 1;
                let id = format!("upload-{}", self.begun);
                let body = format!(
                    "<InitiateMultipartUploadResult><UploadId>{id}</UploadId></InitiateMultipartUploadResult>"
                );
                let upload = Upload {
                    key: key.to_owned(),
                    parts: BTreeMap::new(),
                };
                self.under_way.insert(id, upload);
                return Response::new(200, Headers::new(), body);
            }
            let id = queried(query, "uploadId");
            let upload = self.under_way.get_mut(&id);
            let Some(upload) = upload.filter(|upload| upload.key == key) else {
                return error(404, "NoSuchUpload");
            };
            // A part is tagged without the quotes a tag of an object has, so
            // that it is named in a join as it is.
            let tagged = |part: &[u8]| tag(part).trim_matches('"').to_owned();
            match request.method {
                Method::Put => {
                    let number = queried(query, "partNumber").parse().unwrap();
                    let told = vec![("ETag", tagged(&request.body))];
                    upload.parts.insert(number, request.body.clone());
                    Response::new(200, Headers::received(told), "")
                }
                Method::Post => {
                    let body = String::from_utf8(request.body.clone()).unwrap();
                    let named = body.split("<ETag>").skip(1);
                    let named: Vec<&str> = named
                        .filter_map(|rest| Some(rest.split_once("</ETag>")?.0))
                        .collect();
                    let tags: Vec<String> =
                        upload.parts.values().map(|part| tagged(part)).collect();
                    if named != tags {
                        return error(400, "InvalidPart");
                    }
                    let parts = std::mem::take(&mut upload.parts);
                    held.insert(key.to_owned(), parts.into_values().flatten().collect());
                    self.under_way.remove(&id);
                    let body = "<CompleteMultipartUploadResult></CompleteMultipartUploadResult>";
                    Response::new(200, Headers::new(), body)
                }
                Method::Delete => {
                    self.under_way.remove(&id);
                    Response::new(204, Headers::new(), "")
                }
                method => panic!("S3 is not asked {method} of an upload"),
            }
        }
    }

    /// S3's answer to a listing asked for by `query`, of the keys `held`:
    /// those that begin with its prefix and sort after its `start-after`,
    /// and, where it names a delimiter, what those with one after the
    /// prefix begin with, once each.
    fn listing(held: &BTreeMap<String, Vec<u8>>, query: &str) -> Response {
        let value = |name: &str| queried(query, name);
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
                let listed = if query.ends_with("&uploads=") {
                    self.1.lock().unwrap().listing(query)
                } else {
                    listing(&self.0.lock().unwrap(), query)
                };
                return Ok(listed.within(request.reads()));
            }
            let Some(key) = url.strip_prefix(BUCKET).filter(|_| signed) else {
                return Err(HttpError::new(
                    UnansweredKind::Refused,
                    &request.url,
                    "not S3's",
                ));
            };
            let mut held = self.0.lock().unwrap();
            if let Some((key, query)) = key.split_once('?') {
                let mut uploads = self.1.lock().unwrap();
                let answer = uploads.answer(request, &text(key), query, &mut held);
                return Ok(answer.within(request.reads()));
            }
            let key = text(key);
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
        for _ in 0..2 {
            assert_eq!(
                answered(objects_conformance().run(&objects)).unwrap(),
                Ok(())
            );
            assert_eq!(
                answered(ranged_conformance().run(&objects)).unwrap(),
                Ok(())
            );
            assert_eq!(
                answered(parted_conformance().run(&objects)).unwrap(),
                Ok(())
            );
        }
        let files = S3Files::new(objects);
        for _ in 0..2 {
            assert_eq!(answered(files_conformance().run(&files)).unwrap(), Ok(()));
            assert_eq!(answered(staged_conformance().run(&files)).unwrap(), Ok(()));
            assert_eq!(answered(opened_conformance().run(&files)).unwrap(), Ok(()));
        }
    }
}
