//! A bucket passes the suite every implementation of the files port
//! passes, over a stand-in for S3 held in memory that answers each request
//! as S3 does, and passes it again over what a run before left.

#[cfg(test)]
mod conformance {
    use std::collections::BTreeMap;
    use std::future::{Future, ready};
    use std::sync::Mutex;

    use lunarlight_files_s3::{Bucket, Credentials, S3Files, S3Objects};
    use lunarlight_http::{Headers, Http, HttpError, Method, Request, Response, UnansweredKind};
    use lunarlight_secret::Secret;
    use lunarlight_testkit::conformance::files_conformance;
    use lunarlight_testkit::{FakeClock, answered};

    /// Where the stand-in's bucket is.
    const BUCKET: &str = "http://127.0.0.1:9000/notes/";

    /// S3 in memory: the objects of one bucket, each request answered as S3
    /// answers it, a key that is not there `404` with its error document, a
    /// put that an object already there refuses `412`, and an object asked
    /// after with when it was last put.
    #[derive(Default)]
    struct Stand(Mutex<BTreeMap<String, Vec<u8>>>);

    impl Stand {
        fn answer(&self, request: &Request) -> Result<Response, HttpError> {
            if let Some(refused) = request.unsendable() {
                return Err(refused);
            }
            let signed = request.headers.get("authorization").is_some();
            let url = request.url.expose();
            let Some(key) = url.strip_prefix(BUCKET).filter(|_| signed) else {
                return Err(HttpError::new(
                    UnansweredKind::Refused,
                    &request.url,
                    "not S3's",
                ));
            };
            let key = String::from_utf8(lunarlight_http::percent::decode(key)).unwrap();
            let mut held = self.0.lock().unwrap();
            let none = "<Error><Code>NoSuchKey</Code><Message>The specified key does not exist.</Message></Error>";
            let answer = match (request.method, held.get(&key)) {
                (Method::Get, Some(object)) => Response::new(200, Headers::new(), object.clone()),
                (Method::Head, Some(_)) => {
                    let told = [("Last-Modified", "Mon, 14 Dec 2026 12:00:00 GMT")];
                    Response::new(200, Headers::received(told), "")
                }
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
        let clock = FakeClock::at("2026-12-14T12:00:00Z".parse().unwrap());
        let objects = S3Objects::new(&bucket, keys, Stand::default(), clock).unwrap();
        let files = S3Files::new(objects);
        for _ in 0..2 {
            assert_eq!(answered(files_conformance().run(&files)).unwrap(), Ok(()));
        }
    }
}
