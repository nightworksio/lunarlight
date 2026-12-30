//! The shared vectors of `vectors/aws/`, run through this crate.
//!
//! `vectors/aws/README.md` says what each kind of case holds.

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;

    use lunarlight_aws::lambda::{self, RequestPayload};
    use lunarlight_aws::protocol::error_name;
    use lunarlight_aws::provide::{
        AssumeRoleWithWebIdentity, ContainerEndpoint, MOST_ANSWER_BYTES, STS, container_answer,
        web_identity_answer,
    };
    use lunarlight_aws::s3::{self, Bucket};
    use lunarlight_aws::secrets::{GetSecretValue, SecretValue, SecretsError};
    use lunarlight_aws::{
        Credentials, CredentialsError, Dated, Endpoint, Error, Escaping, NoRegion, PathForm,
        Payload, Presign, Rules, Signer, TokenPlace, Unkeyed, configured, configured_region,
    };
    use lunarlight_encoding::{decode_base64, decode_hex, encode_base64};
    use lunarlight_http::range::Part;
    use lunarlight_http::{Headers, Method, Request, Response};
    use lunarlight_secret::{Secret, SecretText};
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// What a vector asks: one of twenty-one things.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields, rename_all = "snake_case")]
    enum Input {
        Sign(Box<Signing>),
        Presign(Box<Presigning>),
        Preview(Box<Previewing>),
        Policy(Box<SignedPolicy>),
        Endpoint(Reached),
        Configured(Named),
        SecretRequest(Box<AskedSecret>),
        SecretAnswer(Answered),
        SecretValues(Answered),
        LambdaRequest(Event),
        LambdaResponse(Answering),
        S3Request(AskedObject),
        S3Answer(AnsweredObject),
        S3Form(Box<AskedForm>),
        ErrorName(Refusal),
        Region(Variables),
        ContainerEndpoint(Variables),
        ContainerRequest(AskedContainer),
        ContainerAnswer(AnsweredCredentials),
        WebIdentityRequest(AskedRole),
        WebIdentityAnswer(AnsweredCredentials),
    }

    /// A refusal of AWS's: the `X-Amzn-ErrorType` it answered with, where
    /// it did, and its body, or none where it was longer than was read.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Refusal {
        header: Option<String>,
        body: Option<String>,
    }

    impl Refusal {
        fn response(&self) -> Response {
            let mut headers = Headers::new();
            if let Some(value) = &self.header {
                headers.add("X-Amzn-ErrorType", SecretText::plain(value.as_str()));
            }
            Response {
                body: self.body.as_ref().map(|body| body.clone().into_bytes()),
                ..Response::new(400, headers, "")
            }
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Variables {
        variables: BTreeMap<String, String>,
    }

    impl Variables {
        /// What the variable `name` is set to, as an environment answers.
        fn var(&self, name: &str) -> Option<String> {
            self.variables.get(name).cloned()
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct AskedContainer {
        url: String,
        token: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct AnsweredCredentials {
        status: u16,
        body: Option<String>,
    }

    impl AnsweredCredentials {
        /// The answer as a client hands it on: `body`, or none where it
        /// was longer than was read.
        fn response(&self) -> Response {
            match &self.body {
                Some(body) => Response::new(self.status, Headers::new(), body.as_str()),
                None => Response {
                    body: None,
                    most: MOST_ANSWER_BYTES,
                    ..Response::new(self.status, Headers::new(), "")
                },
            }
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct AskedRole {
        role_arn: String,
        session_name: String,
        token: String,
        region: String,
        given: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct SignedPolicy {
        url: String,
        policy: String,
        credentials: Keys,
        region: String,
        now: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct AskedForm {
        bucket: String,
        key: String,
        media_type: String,
        most: u64,
        sha256: Option<String>,
        region: String,
        given: Option<String>,
        credentials: Keys,
        now: String,
        expires: u32,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct AskedObject {
        operation: String,
        bucket: String,
        #[serde(default)]
        key: String,
        region: String,
        given: Option<String>,
        most: Option<u64>,
        body: Option<String>,
        media_type: Option<String>,
        upload: Option<String>,
        number: Option<u16>,
        tags: Option<Vec<String>>,
        prefix: Option<String>,
        after: Option<String>,
        deep: Option<bool>,
        tag: Option<String>,
        first: Option<u64>,
        last: Option<u64>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct AnsweredObject {
        operation: String,
        status: u16,
        body: Option<String>,
        most: Option<u64>,
        last_modified: Option<String>,
        etag: Option<String>,
        content_length: Option<String>,
        content_range: Option<String>,
        tag: Option<String>,
        first: Option<u64>,
        last: Option<u64>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct AskedSecret {
        secret_id: String,
        version_id: Option<String>,
        version_stage: Option<String>,
        region: String,
        given: Option<String>,
        credentials: Keys,
        now: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Answered {
        status: u16,
        body: Option<String>,
        most_bytes: Option<usize>,
    }

    impl Answered {
        /// The answer as a client hands it on: `body`, or none where it
        /// was longer than the `most_bytes` that were read of it.
        fn response(&self) -> Response {
            match &self.body {
                Some(body) => Response::new(self.status, Headers::new(), body.as_str()),
                None => Response {
                    body: None,
                    most: self.most_bytes.unwrap(),
                    ..Response::new(self.status, Headers::new(), "")
                },
            }
        }
    }

    /// A refusal of Secrets Manager's answer as a vector expects it: its
    /// kind, and the most bytes read of an answer too long.
    fn secret_refused(error: &SecretsError) -> Json {
        let mut refused = json!({ "error": error.kind() });
        if let Some(most) = error.most() {
            refused["most_bytes"] = json!(most);
        }
        refused
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Event {
        event: String,
        limits: Option<Bounds>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        bytes: usize,
        depth: usize,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Answering {
        status: u16,
        headers: Vec<(String, String)>,
        body_base64: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Signing {
        method: String,
        url: String,
        headers: Vec<(String, String)>,
        body: String,
        credentials: Keys,
        region: String,
        service: String,
        now: String,
        rules: Ruled,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Presigning {
        method: String,
        url: String,
        headers: Vec<(String, String)>,
        body: String,
        credentials: Keys,
        region: String,
        service: String,
        now: String,
        rules: Ruled,
        expires: u32,
        hash: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Previewing {
        method: String,
        url: String,
        headers: Vec<(String, String)>,
        body: String,
        region: String,
        service: String,
        now: String,
        rules: Ruled,
        #[serde(default)]
        temporary: bool,
        expires: Option<u32>,
        hash: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Keys {
        access_key_id: String,
        secret_access_key: String,
        session_token: Option<String>,
        only_to: Option<Vec<String>>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Ruled {
        path: String,
        escaping: String,
        payload: String,
        session: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Reached {
        prefix: String,
        region: String,
        given: Option<String>,
        #[serde(default)]
        private: bool,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Named {
        service_id: String,
        variables: BTreeMap<String, String>,
    }

    impl Ruled {
        fn rules(&self) -> Rules {
            let path = match self.path.as_str() {
                "normalized" => PathForm::Normalized,
                "as_written" => PathForm::AsWritten,
                other => panic!("no path form is {other}"),
            };
            let escaping = match self.escaping.as_str() {
                "once" => Escaping::Once,
                "twice" => Escaping::Twice,
                other => panic!("no escaping is {other}"),
            };
            let payload = match self.payload.as_str() {
                "signed" => Payload::Signed,
                "sent" => Payload::Sent,
                other => panic!("no payload is {other}"),
            };
            let session = match self.session.as_str() {
                "signed" => TokenPlace::Signed,
                "added" => TokenPlace::Added,
                other => panic!("no place of a token is {other}"),
            };
            Rules {
                path,
                escaping,
                payload,
                session,
            }
        }
    }

    fn method(name: &str) -> Method {
        [
            Method::Get,
            Method::Post,
            Method::Put,
            Method::Patch,
            Method::Delete,
        ]
        .into_iter()
        .find(|method| method.as_str() == name)
        .unwrap_or_else(|| panic!("no method is {name}"))
    }

    fn signer(keys: &Keys, region: &str, service: &str, rules: &Ruled) -> Result<Signer, Error> {
        let mut credentials = Credentials::new(
            Secret::new(keys.access_key_id.as_str()),
            Secret::new(keys.secret_access_key.as_str()),
        );
        if let Some(token) = &keys.session_token {
            credentials = credentials.with_session_token(Secret::new(token.as_str()));
        }
        if let Some(hosts) = &keys.only_to {
            credentials = credentials.only_to(hosts).unwrap();
        }
        Ok(Signer::new(credentials, region, service)?.with_rules(rules.rules()))
    }

    /// The request the suite names. Its headers are held as a message
    /// received holds them, so a value folded over lines, which no header
    /// given to a request is, is signed as the suite signs it.
    fn request(method_name: &str, url: &str, headers: &[(String, String)], body: &str) -> Request {
        let url = SecretText::plain(url);
        let mut request = Request::new(method(method_name), url).body(body);
        request.headers = Headers::received(headers.iter().cloned());
        request
    }

    fn presigned(asked: &Presigning) -> Result<Json, Error> {
        let signer = signer(
            &asked.credentials,
            &asked.region,
            &asked.service,
            &asked.rules,
        )?;
        let request = request(&asked.method, &asked.url, &asked.headers, &asked.body);
        let mut presign = Presign::new(asked.expires)?;
        match asked.hash.as_str() {
            "hashed" => {}
            "unsigned" => presign = presign.unsigned_payload(),
            other => panic!("no hash of a body is {other}"),
        }
        let now = asked.now.parse().unwrap();
        let signature = signer.presigned_signature(&request, now, presign)?;
        let presigned = signer.presign(request.clone(), now, presign)?;
        // The URL is all that changes, and it shows none of its secrets.
        assert_eq!(presigned.headers, request.headers);
        assert_eq!(presigned.body, request.body);
        let shown = presigned.url.to_string();
        assert!(
            !shown.contains(signature.value().expose().as_str()),
            "{shown}"
        );
        Ok(json!({
            "canonical_request": signature.canonical_request().expose(),
            "string_to_sign": signature.string_to_sign(),
            "url": presigned.url.expose().as_str(),
        }))
    }

    /// What a signer with no keys writes, a signer's own without its keys
    /// writing the same. The request's headers are its own, plain.
    fn previewed(asked: &Previewing) -> Result<Json, Error> {
        let mut unkeyed =
            Unkeyed::new(&asked.region, &asked.service)?.with_rules(asked.rules.rules());
        let keys = Keys {
            access_key_id: "AKIDEXAMPLE".to_owned(),
            secret_access_key: "key".to_owned(),
            session_token: asked.temporary.then(|| "token".to_owned()),
            only_to: None,
        };
        if asked.temporary {
            unkeyed = unkeyed.with_session_token();
        }
        let signer = signer(&keys, &asked.region, &asked.service, &asked.rules)?;
        assert_eq!(signer.unkeyed(), unkeyed);
        let mut request = Request::new(method(&asked.method), SecretText::plain(&asked.url));
        request = request.body(asked.body.as_str());
        for (name, value) in &asked.headers {
            request.headers.add(name.as_str(), SecretText::plain(value));
        }
        assert_eq!(request.headers.unsendable(), None);
        let now = asked.now.parse().unwrap();
        let preview = match (asked.expires, asked.hash.as_deref()) {
            (None, None) => unkeyed.preview(&request, now)?,
            (Some(expires), Some(hash)) => {
                let presign = Presign::new(expires)?;
                let presign = match hash {
                    "hashed" => presign,
                    "unsigned" => presign.unsigned_payload(),
                    other => panic!("no hash of a body is {other}"),
                };
                unkeyed.presigned_preview(&request, now, presign)?
            }
            other => panic!("a presigned preview names both its expiry and its hash: {other:?}"),
        };
        Ok(json!({
            "method": preview.method().as_str(),
            "url": preview.url(),
            "headers": preview.headers(),
        }))
    }

    fn signed(signing: &Signing) -> Result<Json, Error> {
        let signer = signer(
            &signing.credentials,
            &signing.region,
            &signing.service,
            &signing.rules,
        )?;
        let request = request(
            &signing.method,
            &signing.url,
            &signing.headers,
            &signing.body,
        );
        let now = signing.now.parse().unwrap();
        let signature = signer.signature(&request, now)?;
        let request = signer.sign(request, now)?;
        let headers: Vec<(String, String)> = request
            .headers
            .iter()
            .map(|(name, value)| (name.clone(), value.expose().to_string()))
            .collect();
        Ok(json!({
            "canonical_request": signature.canonical_request().expose(),
            "string_to_sign": signature.string_to_sign(),
            "headers": headers,
        }))
    }

    fn secret_request(asked: &AskedSecret) -> Result<Json, &'static str> {
        let mut request = GetSecretValue::new(&asked.secret_id).map_err(|e| e.kind())?;
        if let Some(id) = &asked.version_id {
            request = request.with_version_id(id).map_err(|e| e.kind())?;
        }
        if let Some(stage) = &asked.version_stage {
            request = request.with_version_stage(stage).map_err(|e| e.kind())?;
        }
        let ruled = Ruled {
            path: "normalized".to_owned(),
            escaping: "twice".to_owned(),
            payload: "signed".to_owned(),
            session: "signed".to_owned(),
        };
        let service = lunarlight_aws::secrets::SERVICE;
        let signer =
            signer(&asked.credentials, &asked.region, service, &ruled).map_err(Error::kind)?;
        let endpoint = Endpoint::resolved(service, &asked.region, asked.given.as_deref())
            .map_err(Error::kind)?;
        let request = request.request(&endpoint);
        let now = asked.now.parse().unwrap();
        let signature = signer.signature(&request, now).map_err(Error::kind)?;
        let sent = signer.sign(request, now).map_err(Error::kind)?;
        Ok(json!({
            "method": sent.method.as_str(),
            "url": sent.url.expose().as_str(),
            "headers": exposed(&sent.headers),
            "body": String::from_utf8(sent.body.clone()).unwrap(),
            "canonical_request": signature.canonical_request().expose(),
            "string_to_sign": signature.string_to_sign(),
        }))
    }

    fn exposed(headers: &Headers) -> Vec<(String, String)> {
        headers
            .iter()
            .map(|(name, value)| (name.clone(), value.expose().to_string()))
            .collect()
    }

    fn secret_answer(answered: &Answered) -> Result<Json, Json> {
        let value = SecretValue::read(answered.response()).map_err(|e| secret_refused(&e))?;
        // Nothing the value holds is shown by its `Debug`.
        let shown = format!("{value:?}");
        if let Some(text) = value.text().filter(|text| !text.expose().is_empty()) {
            assert!(!shown.contains(text.expose().as_str()), "{shown}");
        }
        Ok(json!({
            "arn": value.arn(),
            "name": value.name(),
            "version_id": value.version_id(),
            "version_stages": value.version_stages(),
            "text": value.text().map(|text| text.expose().as_str()),
            "binary_base64": value.binary().map(|bytes| encode_base64(bytes.expose())),
        }))
    }

    fn secret_values(answered: &Answered) -> Result<Json, Json> {
        let value = SecretValue::read(answered.response()).map_err(|e| secret_refused(&e))?;
        let values = value.values().map_err(|e| secret_refused(&e))?;
        Ok(values
            .iter()
            .map(|(name, held)| {
                assert_eq!(held.name(), Some(name.as_str()));
                (name.clone(), json!(held.expose()))
            })
            .collect::<serde_json::Map<_, _>>()
            .into())
    }

    fn lambda_request(event: &Event) -> Result<Json, &'static str> {
        let limits = event
            .limits
            .as_ref()
            .map_or_else(lambda::Limits::new, |bounds| {
                lambda::Limits::new()
                    .bytes(bounds.bytes)
                    .depth(bounds.depth)
            });
        let request = RequestPayload::read_within(event.event.as_bytes(), limits)
            .map_err(lambda::PayloadError::kind)?;
        let written = request.written();
        // What is written is read again as the same request.
        let again = RequestPayload::read(written.expose().as_bytes()).unwrap();
        assert_eq!(again, request);
        Ok(json!({
            "method": request.method(),
            "path": request.path(),
            "query": request.query(),
            "headers": exposed(request.headers()),
            "body_base64": encode_base64(request.body()),
            "source_ip": request.source_ip().map(|address| address.to_string()),
            "request_id": request.request_id(),
            "written": written.expose().as_str(),
            "shown": written.to_string(),
        }))
    }

    fn lambda_response(answering: &Answering) -> Result<Json, &'static str> {
        let headers = Headers::received(answering.headers.iter().cloned());
        let body = decode_base64(&answering.body_base64).unwrap();
        let response = Response::new(answering.status, headers, body);
        let written = lambda::response(&response).map_err(lambda::PayloadError::kind)?;
        Ok(json!({
            "written": written.expose().as_str(),
            "shown": written.to_string(),
        }))
    }

    /// S3's rules, which sign its requests, its policies and its forms.
    fn s3_signer(keys: &Keys, region: &str) -> Result<Signer, Error> {
        let ruled = Ruled {
            path: "as_written".to_owned(),
            escaping: "once".to_owned(),
            payload: "sent".to_owned(),
            session: "signed".to_owned(),
        };
        signer(keys, region, s3::SERVICE, &ruled)
    }

    fn policy(asked: &SignedPolicy) -> Result<Json, Error> {
        let signer = s3_signer(&asked.credentials, &asked.region)?;
        let signature = signer.policy(&asked.url, &asked.policy, asked.now.parse().unwrap())?;
        Ok(json!(signature.expose()))
    }

    fn s3_form(asked: &AskedForm) -> Result<Json, &'static str> {
        let endpoint = Endpoint::resolved(s3::SERVICE, &asked.region, asked.given.as_deref())
            .map_err(Error::kind)?;
        let bucket = Bucket::new(&asked.bucket, &endpoint).map_err(|e| e.kind())?;
        let mut upload = bucket
            .upload(&asked.key, &asked.media_type, asked.most)
            .map_err(|e| e.kind())?;
        if let Some(sha256) = &asked.sha256 {
            upload = upload.sha256(decode_hex(sha256).unwrap().try_into().unwrap());
        }
        let held = Presign::new(asked.expires).map_err(Error::kind)?;
        let signer = s3_signer(&asked.credentials, &asked.region).map_err(Error::kind)?;
        let form = upload
            .form(&signer, asked.now.parse().unwrap(), held)
            .map_err(Error::kind)?;
        let fields: Vec<(&str, String)> = form
            .fields()
            .iter()
            .map(|(name, value)| (*name, value.expose().to_string()))
            .collect();
        let policy = fields.iter().find(|(name, _)| *name == "policy").unwrap();
        let policy = String::from_utf8(decode_base64(&policy.1).unwrap()).unwrap();
        // What is signed is JSON, however its `$` is written.
        serde_json::from_str::<Json>(&policy).unwrap();
        Ok(json!({ "url": form.url(), "fields": fields, "policy": policy }))
    }

    /// The request a vector asks for, unsigned: the endpoint read first,
    /// then the bucket's name, then the key.
    fn s3_request(asked: &AskedObject) -> Result<Json, &'static str> {
        let endpoint = Endpoint::resolved(s3::SERVICE, &asked.region, asked.given.as_deref())
            .map_err(Error::kind)?;
        let bucket = Bucket::new(&asked.bucket, &endpoint).map_err(|e| e.kind())?;
        let key = asked.key.as_str();
        let request = match asked.operation.as_str() {
            "get" => bucket.get(key, asked.most.unwrap()),
            "get_piece" => {
                let piece = Part::new(asked.first.unwrap(), asked.last.unwrap()).unwrap();
                bucket.get_piece(key, asked.tag.as_deref().unwrap(), piece)
            }
            "head" => bucket.head(key),
            "put" => bucket.put(key, asked.body.clone().unwrap().into_bytes()),
            "put_absent" => bucket.put_absent(key, asked.body.clone().unwrap().into_bytes()),
            "put_as" => bucket.put_as(key, asked.media_type.as_deref().unwrap()),
            "delete" => bucket.delete(key),
            "begin" => bucket.begin(key),
            "put_part" => {
                let contents = asked.body.clone().unwrap().into_bytes();
                let upload = asked.upload.as_deref().unwrap();
                bucket.put_part(key, upload, asked.number.unwrap(), contents)
            }
            "join" => {
                let upload = asked.upload.as_deref().unwrap();
                bucket.join(key, upload, asked.tags.as_deref().unwrap())
            }
            "let_go" => bucket.let_go(key, asked.upload.as_deref().unwrap()),
            "uploads" => {
                let upload = asked.upload.as_deref();
                bucket.uploads(
                    asked.prefix.as_deref().unwrap(),
                    upload.map(|upload| (key, upload)),
                )
            }
            "list" => bucket.list(
                asked.prefix.as_deref().unwrap(),
                asked.after.as_deref().unwrap_or_default(),
                asked.deep.unwrap(),
            ),
            other => panic!("no operation is {other}"),
        }
        .map_err(|e| e.kind())?;
        Ok(json!({
            "method": request.method.as_str(),
            "url": request.url.expose().as_str(),
            "headers": exposed(&request.headers),
            "body": String::from_utf8(request.body.clone()).unwrap(),
            "sealed": request.sealed,
            "most": request.most,
            "repeatable": request.repeatable,
        }))
    }

    /// An answer read, a refusal with its status, the code it names and
    /// what it says.
    fn s3_answer(answered: &AnsweredObject) -> Result<Json, Json> {
        let told = answered.last_modified.as_deref();
        let told = told.map(|told| ("Last-Modified", told));
        let tag = answered.etag.as_deref().map(|tag| ("ETag", tag));
        let length = answered.content_length.as_deref();
        let length = length.map(|length| ("Content-Length", length));
        let range = answered.content_range.as_deref();
        let range = range.map(|range| ("Content-Range", range));
        let headers = told.into_iter().chain(tag).chain(length).chain(range);
        let headers = Headers::received(headers);
        let mut response = Response::new(answered.status, headers, "");
        response.body = answered.body.clone().map(String::into_bytes);
        let read = match answered.operation.as_str() {
            "get" => s3::object(response, answered.most.unwrap()).map(
                |object| json!({ "object": object.map(|bytes| String::from_utf8(bytes).unwrap()) }),
            ),
            "get_piece" => {
                let piece = Part::new(answered.first.unwrap(), answered.last.unwrap()).unwrap();
                s3::piece(response, answered.tag.as_deref().unwrap(), piece)
                    .map(|bytes| json!({ "piece": String::from_utf8(bytes).unwrap() }))
            }
            "stored" => s3::stored(&response).map(|stored| {
                json!({ "stored": stored.map(|stored| json!({
                    "length": stored.length,
                    "tag": stored.tag,
                    "modified": stored.modified.map(|put| put.to_string()),
                })) })
            }),
            "head" => s3::found(&response).map(|found| json!({ "found": found })),
            "put" | "delete" => s3::done(&response).map(|()| json!({ "done": true })),
            "put_absent" => s3::put_new(&response).map(|put| json!({ "put": put })),
            "modified" => s3::modified(&response)
                .map(|put| json!({ "modified": put.map(|put| put.to_string()) })),
            "begin" => s3::begun(&response).map(|upload| json!({ "upload": upload })),
            "put_part" => s3::part_tag(&response).map(|tag| json!({ "tag": tag })),
            "join" => s3::joined(&response).map(|()| json!({ "done": true })),
            "let_go" => s3::let_gone(&response).map(|()| json!({ "done": true })),
            "uploads" => s3::uploads(&response).map(|uploads| {
                let uploads = uploads.iter().map(|one| {
                    json!({
                        "key": one.key,
                        "upload": one.upload,
                        "begun": one.begun.to_string(),
                    })
                });
                json!({ "uploads": uploads.collect::<Vec<Json>>() })
            }),
            "list" => s3::listed(&response).map(|listed| {
                json!({
                    "keys": listed.keys(),
                    "prefixes": listed.prefixes(),
                    "more": listed.more(),
                })
            }),
            other => panic!("no operation is {other}"),
        };
        read.map_err(|error| {
            let mut refused = json!({ "error": error.kind() });
            if let Some(status) = error.status() {
                refused["status"] = json!(status);
            }
            if let Some(code) = error.code() {
                refused["code"] = json!(code);
            }
            if let Some(said) = error.said() {
                refused["said"] = json!(said.as_str());
            }
            if let Some(most) = error.most() {
                refused["most_bytes"] = json!(most);
            }
            refused
        })
    }

    /// Dated credentials as a vector expects them, each part exposed; and
    /// nothing of them in their `Debug`.
    fn dated(read: &Dated) -> Json {
        let keys = read.credentials();
        let shown = format!("{read:?}");
        for secret in [&keys.access_key_id, &keys.secret_access_key] {
            assert!(!shown.contains(secret.expose().as_str()), "{shown}");
        }
        json!({
            "access_key_id": keys.access_key_id.expose(),
            "secret_access_key": keys.secret_access_key.expose(),
            "session_token": keys.session_token.as_ref().map(|token| token.expose().as_str()),
            "until": read.until().map(|until| until.to_string()),
        })
    }

    fn told(error: &CredentialsError) -> &'static str {
        error.kind().name()
    }

    fn container_endpoint(set: &Variables) -> Result<Json, &'static str> {
        let endpoint = ContainerEndpoint::configured(|name| set.var(name)).map_err(|e| told(&e))?;
        let address = endpoint.address().map(|address| address.to_string());
        Ok(json!({ "url": endpoint.url(), "address": address }))
    }

    fn container_request(asked: &AskedContainer) -> Result<Json, &'static str> {
        let endpoint = ContainerEndpoint::new(&asked.url).map_err(|e| told(&e))?;
        let token = asked.token.as_deref().map(Secret::<String>::new);
        let request = endpoint.request(token.as_ref()).map_err(|e| told(&e))?;
        let addresses = request.addresses.as_ref().map(|addresses| {
            let written = addresses.iter().map(ToString::to_string);
            written.collect::<Vec<_>>()
        });
        Ok(json!({
            "method": request.method.as_str(),
            "url": request.url.expose().as_str(),
            "headers": exposed(&request.headers),
            "addresses": addresses,
            "most": request.most,
        }))
    }

    fn web_identity_request(asked: &AskedRole) -> Result<Json, &'static str> {
        let given = asked.given.as_deref();
        let endpoint = Endpoint::resolved(STS, &asked.region, given).map_err(Error::kind)?;
        let role = AssumeRoleWithWebIdentity::new(&asked.role_arn, &asked.session_name);
        let token = Secret::new(asked.token.as_str());
        let request = role.request(&endpoint, &token);
        assert!(!format!("{request:?}").contains(asked.token.as_str()));
        Ok(json!({
            "method": request.method.as_str(),
            "url": request.url.expose().as_str(),
            "headers": exposed(&request.headers),
            "body": String::from_utf8(request.body.clone()).unwrap(),
            "sealed": request.sealed,
            "repeatable": request.repeatable,
            "most": request.most,
        }))
    }

    fn answer(input: &Input) -> Json {
        let refused = match input {
            Input::S3Answer(answered) => s3_answer(answered),
            Input::SecretAnswer(answered) => secret_answer(answered),
            Input::SecretValues(answered) => secret_values(answered),
            _ => return kind_answer(input),
        };
        refused.map_or_else(|refused| refused, |ok| json!({ "ok": ok }))
    }

    /// The answer to a case whose error is its kind alone.
    fn kind_answer(input: &Input) -> Json {
        let answered = match input {
            Input::Sign(signing) => signed(signing).map_err(Error::kind),
            Input::Presign(asked) => presigned(asked).map_err(Error::kind),
            Input::Preview(asked) => previewed(asked).map_err(Error::kind),
            Input::Endpoint(reached) => {
                let given = reached.given.as_deref();
                let resolved = if reached.private {
                    Endpoint::resolved_private
                } else {
                    Endpoint::resolved
                };
                resolved(&reached.prefix, &reached.region, given)
                    .map(|endpoint| json!(endpoint.url()))
                    .map_err(Error::kind)
            }
            Input::Configured(named) => {
                let var = |name: &str| named.variables.get(name).cloned();
                Ok(json!(configured(&named.service_id, var)))
            }
            Input::SecretRequest(asked) => secret_request(asked),
            Input::LambdaRequest(event) => lambda_request(event),
            Input::LambdaResponse(answering) => lambda_response(answering),
            Input::S3Request(asked) => s3_request(asked),
            Input::Policy(asked) => policy(asked).map_err(Error::kind),
            Input::S3Form(asked) => s3_form(asked),
            Input::ErrorName(refusal) => Ok(json!(error_name(&refusal.response()))),
            Input::Region(set) => configured_region(|name| set.var(name))
                .map(|region| json!(region))
                .map_err(NoRegion::kind),
            Input::ContainerEndpoint(set) => container_endpoint(set),
            Input::ContainerRequest(asked) => container_request(asked),
            Input::ContainerAnswer(answered) => container_answer(answered.response())
                .map(|read| dated(&read))
                .map_err(|e| told(&e)),
            Input::WebIdentityRequest(asked) => web_identity_request(asked),
            Input::WebIdentityAnswer(answered) => web_identity_answer(answered.response())
                .map(|read| dated(&read))
                .map_err(|e| told(&e)),
            Input::S3Answer(_) | Input::SecretAnswer(_) | Input::SecretValues(_) => {
                unreachable!("an answer that names more than its kind is answered in `answer`")
            }
        };
        match answered {
            Ok(answer) => json!({ "ok": answer }),
            Err(kind) => json!({ "error": kind }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let mut suites = [0, 0];
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/aws"),
            "aws",
            |vector: Vector<Input>| {
                for (count, suite) in suites.iter_mut().zip(["sign/suite/", "presign/suite/"]) {
                    *count += usize::from(vector.case.starts_with(suite));
                }
                (vector.expect, answer(&vector.input))
            },
        )
        .unwrap();
        assert_eq!(
            suites,
            [38, 38],
            "AWS's own suite has 38 cases, each signed in its headers and presigned"
        );
    }
}
