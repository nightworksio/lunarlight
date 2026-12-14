//! The shared vectors of `vectors/chat/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is told by its first directory, and its second names the
//! vendor. Each case's `input` names a `target`:
//!
//! - `target` is `{ "vendor" }`, the vendor `slack`, `discord`, `teams`,
//!   `matrix`, `mastodon`, `ntfy` or `gotify`, with `webhook`, a webhook's
//!   URL, or else `token`, which ntfy may go without, with `place`, a Slack
//!   or a Discord channel, a Teams bot's conversation, a Matrix room or an
//!   ntfy topic, and `base`, the API's base, which a Teams bot, Matrix,
//!   Mastodon, ntfy and Gotify need and Slack and Discord take in place of
//!   their own. It may have `agent`, the
//!   `User-Agent`; `priority`, each ntfy or Gotify notice's; `marking`,
//!   the name each post is marked under;
//!   `statuses`, Mastodon's `{ "visibility", "language",
//!   "warning", "url_length" }`, each of which may be left out;
//!   `limits`, `{ "title", "first", "rest", "message", "parts",
//!   "markdown_bytes" }`, each of which may be left out, and is then the
//!   vendor's own; and `single`, whether each post is cut to one message.
//!
//! The kinds:
//!
//! - `post/<vendor>/…`: `input` is `{ "target", "post" }`, the post `{
//!   "title", "markdown" }` with `link`, `color` as `[red, green, blue]`,
//!   `time` in RFC 3339, `key`, `marker` and `mentions`, each `{ "user" }` or `{
//!   "role" }` with the vendor's id and perhaps `name`, each of which may
//!   be left out. It may
//!   have `posted`, the id the vendor answered each message with, in
//!   order, `null` for one it answered with none. `expect` is `{ "ok": {
//!   "title", "requests" } }`: the title as it is posted, and the request
//!   for each message, each written with the ids of those before it, as `{
//!   "method", "url", "headers", "body", "repeatable" }`, each header as
//!   `Name: value`, credentials shown, and the body as the JSON value it
//!   is. A refusal names `count` and `most` where it is of how many
//!   messages a post is cut into or of how many mentions it names, and
//!   `markdown`, the kind
//!   `lunarlight_markdown` names, where the Markdown is not read.
//! - `answer/<vendor>/…`: `input` is `{ "target", "status", "headers",
//!   "body" }`, the headers as pairs and the body a text or `null`, one
//!   longer than a request reads. `expect` is `{ "ok": { "id", "permalink"
//!   } }`, each `null` where there is none; a refusal names `status`, and
//!   `code` and `wait_ms` where it has them.
//! - `act/<vendor>/…`: `input` is `{ "target", "act", "message" }`, the
//!   act `edit`, `delete`, `pin` or `unpin` done to the message whose id
//!   the vendor gave as `message`, and for `edit` the `post` as it reads
//!   now and the `index` of the message in it, 0 where it is left out.
//!   `expect` is `{ "ok": <request> }`, the request written as a `post/`
//!   case writes each, its body `null` where it has none.
//! - `done/<vendor>/…`: `input` is `{ "target", "act", "status",
//!   "headers", "body" }`, the answer to the request of `act`, written as
//!   an `answer/` case writes one. `expect` is `{ "ok": {} }` where the act
//!   is done, and a refusal as an `answer/` case names one.
//! - `whoami/<vendor>/…`: `input` is `{ "target" }` and `expect` the
//!   request that asks who the target posts as; or `{ "target", "status",
//!   "headers", "body" }`, its answer, and `expect` `{ "ok": { "account" }
//!   }`, the account's id.
//! - `history/<vendor>/…`: `input` is `{ "target", "account" }`, the
//!   account's id, with `cursor` where the page is a later one, and
//!   `expect` the request for the page; or `{ "target", "account",
//!   "status", "headers", "body" }`, its answer, and `expect` `{ "ok": {
//!   "found", "next" } }`, each message found as `{ "id", "permalink",
//!   "marker", "pinned", "replies_to" }`, each `null` where there is none.
//! - `pins/<vendor>/…`: `input` is `{ "target" }` and `expect` the request
//!   that reads the room's pins; or `{ "target", "status", "headers",
//!   "body" }`, its answer, and `expect` `{ "ok": { "pinned" } }`, the ids
//!   read; or `{ "target", "pinned" }`, the ids to set, and `expect` the
//!   request that sets them.
//! - `interaction/<vendor>/…`: `input` is a delivery: `{ "inbox", "now",
//!   "headers", "body" }`, with `keys`, the secrets its scheme checks it
//!   with, or for Teams `key_set`, the Bot Framework's key set, and
//!   perhaps `seen`, `asker` or `everyone`, and `said`. `inbox` is `{
//!   "vendor" }` with Discord's `application`, Matrix's `prefix` and
//!   `own`, or Teams' `app` and perhaps `cloud`, and perhaps `at`. The
//!   delivery is checked as `lunarlight-webhook` checks one, at `now`, and
//!   `expect` is `{ "refused" }`, its refusal's name, or `{ "ok": {
//!   "read", "acknowledgement" } }`: each interaction read, `{ "kind" }`,
//!   `ping`, `other`, or `command` with `name`, `text`, `options`, `place`,
//!   `user`, `reply` and `service`, or `press` with `action`, `value`,
//!   `message`, `place`, `user`, `reply` and `service`, `reply` naming the
//!   service the answer goes to; and the body it is answered with at once.
//! - `reply/<vendor>/…`: `input` is a delivery, as `interaction/` has it,
//!   with `target` and `markdown`, and `expect` the requests that answer
//!   its first interaction with the Markdown, seen as `seen` says.
//!
//! An error is its kind, as `Kind::name` writes it.

#[cfg(test)]
mod runner {
    use jiff::Timestamp;
    use lunarlight_chat::{
        Account, Act, Cloud, Cursor, Error, Inbox, Interaction, Limits, Mention, Pins, Post,
        Posted, Seen, Statuses, Target, Thread, Vendor, Visibility, Vouched,
    };
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_http::{Headers, IdempotencyKey, Request, Response};
    use lunarlight_secret::Secret;
    use lunarlight_testkit::vectors::Vector;
    use lunarlight_testkit::{FakeClock, answered};
    use lunarlight_webhook::{Key, Keys, openid, verify};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Aimed {
        vendor: String,
        webhook: Option<String>,
        token: Option<String>,
        place: Option<String>,
        base: Option<String>,
        agent: Option<String>,
        priority: Option<u8>,
        marking: Option<String>,
        statuses: Option<Written>,
        limits: Option<Bounds>,
        #[serde(default)]
        single: bool,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Named {
        user: Option<String>,
        role: Option<String>,
        name: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Written {
        visibility: Option<String>,
        language: Option<String>,
        warning: Option<String>,
        url_length: Option<usize>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        title: Option<usize>,
        first: Option<usize>,
        rest: Option<usize>,
        message: Option<usize>,
        parts: Option<usize>,
        markdown_bytes: Option<usize>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Said {
        title: String,
        markdown: String,
        link: Option<String>,
        color: Option<[u8; 3]>,
        time: Option<String>,
        key: Option<String>,
        marker: Option<String>,
        #[serde(default)]
        mentions: Vec<Named>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Posting {
        target: Aimed,
        post: Said,
        #[serde(default)]
        posted: Vec<Option<String>>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Answered {
        target: Aimed,
        status: u16,
        headers: Vec<(String, String)>,
        body: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Acting {
        target: Aimed,
        act: String,
        message: String,
        post: Option<Said>,
        #[serde(default)]
        index: usize,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Done {
        target: Aimed,
        act: String,
        status: u16,
        headers: Vec<(String, String)>,
        body: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Asking {
        target: Aimed,
        account: Option<String>,
        cursor: Option<String>,
        status: Option<u16>,
        #[serde(default)]
        headers: Vec<(String, String)>,
        body: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Pinning {
        target: Aimed,
        pinned: Option<Vec<String>>,
        status: Option<u16>,
        #[serde(default)]
        headers: Vec<(String, String)>,
        body: Option<String>,
    }

    fn act(name: &str) -> Act {
        Act::ALL
            .into_iter()
            .find(|act| act.name() == name)
            .unwrap_or_else(|| panic!("no act {name}"))
    }

    fn vendor(name: &str) -> Vendor {
        match name {
            "slack" => Vendor::Slack,
            "discord" => Vendor::Discord,
            "teams" => Vendor::Teams,
            "matrix" => Vendor::Matrix,
            "mastodon" => Vendor::Mastodon,
            "ntfy" => Vendor::Ntfy,
            "gotify" => Vendor::Gotify,
            other => panic!("no vendor {other}"),
        }
    }

    fn statuses(written: Option<Written>) -> Result<Statuses, Error> {
        let Some(written) = written else {
            return Ok(Statuses::new());
        };
        let mut statuses = Statuses::new();
        if let Some(visibility) = written.visibility {
            statuses = statuses.visibility(match visibility.as_str() {
                "public" => Visibility::Public,
                "unlisted" => Visibility::Unlisted,
                "private" => Visibility::Private,
                other => panic!("no visibility {other}"),
            });
        }
        if let Some(language) = written.language {
            statuses = statuses.language(&language)?;
        }
        if let Some(warning) = written.warning {
            statuses = statuses.warning(&warning);
        }
        if let Some(length) = written.url_length {
            statuses = statuses.counting_urls_as(length);
        }
        Ok(statuses)
    }

    fn limits(bounds: Option<Bounds>) -> Limits {
        let Some(bounds) = bounds else {
            return Limits::new();
        };
        let mut limits = Limits::new();
        let set = [
            (bounds.title, Limits::title as fn(Limits, usize) -> Limits),
            (bounds.first, Limits::first),
            (bounds.rest, Limits::rest),
            (bounds.message, Limits::message),
            (bounds.parts, Limits::parts),
        ];
        for (bound, setter) in set {
            if let Some(bound) = bound {
                limits = setter(limits, bound);
            }
        }
        if let Some(bytes) = bounds.markdown_bytes {
            limits = limits.markdown(lunarlight_markdown::Limits::default().bytes(bytes));
        }
        limits
    }

    fn target(aimed: Aimed) -> Result<Target, Error> {
        let vendor = vendor(&aimed.vendor);
        let secret = |text: Option<String>| Secret::new(text.unwrap_or_default());
        let mut target = match (vendor, aimed.webhook) {
            (Vendor::Slack, Some(url)) => Target::slack_webhook(secret(Some(url)))?,
            (Vendor::Discord, Some(url)) => Target::discord_webhook(secret(Some(url)))?,
            (Vendor::Teams, Some(url)) => Target::teams_webhook(secret(Some(url)))?,
            (Vendor::Slack, None) => Target::slack(
                secret(aimed.token),
                aimed.place.as_deref().unwrap_or_default(),
            )?,
            (Vendor::Discord, None) => Target::discord(
                secret(aimed.token),
                aimed.place.as_deref().unwrap_or_default(),
            )?,
            (Vendor::Matrix, _) => Target::matrix(
                aimed.base.as_deref().unwrap_or_default(),
                secret(aimed.token),
                aimed.place.as_deref().unwrap_or_default(),
            )?,
            (Vendor::Mastodon, _) => Target::mastodon(
                aimed.base.as_deref().unwrap_or_default(),
                secret(aimed.token),
                statuses(aimed.statuses)?,
            )?,
            (Vendor::Teams, None) => Target::teams_bot(
                aimed.base.as_deref().unwrap_or_default(),
                secret(aimed.token),
                aimed.place.as_deref().unwrap_or_default(),
            )?,
            (Vendor::Ntfy, None) => Target::ntfy(
                aimed.base.as_deref().unwrap_or_default(),
                secret(aimed.place),
                aimed.token.map(Secret::new),
            )?,
            (Vendor::Gotify, None) => Target::gotify(
                aimed.base.as_deref().unwrap_or_default(),
                secret(aimed.token),
            )?,
            (other, None) => panic!("{other:?} is reached through a webhook alone"),
            (other, Some(_)) => panic!("{other:?} has no webhook"),
        };
        if let (Some(base), Vendor::Slack | Vendor::Discord) = (&aimed.base, vendor) {
            target = target.at(base)?;
        }
        if let Some(agent) = &aimed.agent {
            target = target.identified(agent);
        }
        if let Some(level) = aimed.priority {
            target = target.priority(level)?;
        }
        if let Some(name) = &aimed.marking {
            target = target.marking(name)?;
        }
        if aimed.single {
            target = target.single();
        }
        Ok(target.limits(limits(aimed.limits)))
    }

    fn post(said: &Said) -> Result<Post, Error> {
        let mut post = Post::new(&said.title, &said.markdown)?;
        if let Some(link) = &said.link {
            post = post.link(link)?;
        }
        if let Some([red, green, blue]) = said.color {
            post = post.color(red, green, blue);
        }
        if let Some(time) = &said.time {
            post = post.time(time.parse::<Timestamp>().unwrap());
        }
        if let Some(key) = &said.key {
            post = post.key(&IdempotencyKey::new(key).unwrap());
        }
        if let Some(marker) = &said.marker {
            post = post.marker(marker)?;
        }
        for named in &said.mentions {
            let mention = match (&named.user, &named.role) {
                (Some(user), None) => Mention::user(user),
                (None, Some(role)) => Mention::role(role),
                _ => panic!("a mention names a user or a role"),
            };
            post = post.mention(match &named.name {
                Some(name) => mention.named(name),
                None => mention,
            });
        }
        Ok(post)
    }

    /// `request` as a vector expects it.
    fn written(request: &Request) -> Json {
        let headers: Vec<String> = request
            .headers
            .iter()
            .map(|(name, value)| format!("{name}: {}", value.expose().as_str()))
            .collect();
        let body: Json = if request.body.is_empty() {
            Json::Null
        } else {
            serde_json::from_slice(&request.body).unwrap()
        };
        json!({
            "method": request.method.as_str(),
            "url": request.url.expose().as_str(),
            "headers": headers,
            "body": body,
            "repeatable": request.repeatable,
        })
    }

    fn posting(input: Json) -> Result<Json, Error> {
        let input: Posting = serde_json::from_value(input).unwrap();
        let target = target(input.target)?;
        let post = post(&input.post)?;
        let thread: Thread = target.cut(&post)?;
        let vendor = target.vendor();
        let mut posted = Vec::new();
        let mut requests = Vec::new();
        for index in 0..thread.len() {
            requests.push(written(&target.request(&thread, index, &posted)?));
            if let Some(Some(id)) = input.posted.get(index) {
                posted.push(Posted::kept(vendor, id)?);
            }
        }
        Ok(json!({ "title": thread.title(), "requests": requests }))
    }

    fn answering(input: Json) -> Result<Json, Error> {
        let input: Answered = serde_json::from_value(input).unwrap();
        let target = target(input.target)?;
        let response = Response {
            status: input.status,
            headers: Headers::received(input.headers),
            body: input.body.map(String::into_bytes),
        };
        let posted = target.read(&response)?;
        Ok(json!({ "id": posted.id(), "permalink": posted.permalink() }))
    }

    fn acting(input: Json) -> Result<Json, Error> {
        let input: Acting = serde_json::from_value(input).unwrap();
        let target = target(input.target)?;
        let message = Posted::kept(target.vendor(), &input.message)?;
        let request = match act(&input.act) {
            Act::Edit => {
                let said = input.post.expect("an edit names the post");
                let thread = target.cut(&post(&said)?)?;
                target.edit(&thread, input.index, &message)?
            }
            Act::Delete => target.delete(&message)?,
            Act::Pin => target.pin(&message)?,
            Act::Unpin => target.unpin(&message)?,
            other => panic!("no act {other:?}"),
        };
        Ok(written(&request))
    }

    fn done(input: Json) -> Result<Json, Error> {
        let input: Done = serde_json::from_value(input).unwrap();
        let target = target(input.target)?;
        let response = Response {
            status: input.status,
            headers: Headers::received(input.headers),
            body: input.body.map(String::into_bytes),
        };
        target.read_act(act(&input.act), &response)?;
        Ok(json!({}))
    }

    fn whoami(input: Json) -> Result<Json, Error> {
        let input: Asking = serde_json::from_value(input).unwrap();
        let target = target(input.target)?;
        let Some(status) = input.status else {
            return Ok(written(&target.whoami()?));
        };
        let response = Response {
            status,
            headers: Headers::received(input.headers),
            body: input.body.map(String::into_bytes),
        };
        let account = target.read_whoami(&response)?;
        Ok(json!({ "account": account.id() }))
    }

    fn history(input: Json) -> Result<Json, Error> {
        let input: Asking = serde_json::from_value(input).unwrap();
        let target = target(input.target)?;
        let account = Account::kept(
            target.vendor(),
            &input.account.expect("a history names its account"),
        )?;
        let Some(status) = input.status else {
            let cursor = input.cursor.as_deref().map(Cursor::new);
            return Ok(written(&target.history(&account, cursor.as_ref())?));
        };
        let response = Response {
            status,
            headers: Headers::received(input.headers),
            body: input.body.map(String::into_bytes),
        };
        let page = target.read_history(&account, &response)?;
        let found: Vec<Json> = page
            .found()
            .iter()
            .map(|found| {
                json!({
                    "id": found.posted().id(),
                    "permalink": found.posted().permalink(),
                    "marker": found.marker(),
                    "pinned": found.pinned(),
                    "replies_to": found.replies_to(),
                })
            })
            .collect();
        Ok(json!({ "found": found, "next": page.next().map(Cursor::as_str) }))
    }

    fn pinning(input: Json) -> Result<Json, Error> {
        let input: Pinning = serde_json::from_value(input).unwrap();
        let target = target(input.target)?;
        if let Some(pinned) = input.pinned {
            let mut pins = Pins::default();
            for id in &pinned {
                pins = pins.with(&Posted::kept(Vendor::Matrix, id)?);
            }
            return Ok(written(&target.repin(&pins)?));
        }
        let Some(status) = input.status else {
            return Ok(written(&target.pins()?));
        };
        let response = Response {
            status,
            headers: Headers::received(input.headers),
            body: input.body.map(String::into_bytes),
        };
        let pins = target.read_pins(&response)?;
        Ok(json!({ "pinned": pins.events() }))
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Taking {
        vendor: String,
        application: Option<String>,
        prefix: Option<String>,
        own: Option<String>,
        app: Option<String>,
        cloud: Option<String>,
        at: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Delivered {
        inbox: Taking,
        now: String,
        #[serde(default)]
        headers: Vec<(String, String)>,
        body: String,
        #[serde(default)]
        keys: Vec<String>,
        key_set: Option<Json>,
        seen: Option<String>,
        said: Option<String>,
        target: Option<Aimed>,
        markdown: Option<String>,
    }

    fn inbox(taking: &Taking) -> Result<Inbox, Error> {
        let named = |name: &Option<String>| name.as_deref().unwrap();
        let inbox = match taking.vendor.as_str() {
            "slack" => Inbox::slack(),
            "discord" => Inbox::discord(named(&taking.application))?,
            "matrix" => Inbox::matrix(named(&taking.prefix), named(&taking.own))?,
            "teams" => {
                let cloud = taking.cloud.as_deref().map_or(Cloud::Public, |name| {
                    Cloud::ALL
                        .into_iter()
                        .find(|cloud| cloud.name() == name)
                        .unwrap()
                });
                Inbox::teams(named(&taking.app), cloud)?
            }
            other => panic!("{other} takes nothing in"),
        };
        match &taking.at {
            Some(base) => inbox.at(base),
            None => Ok(inbox),
        }
    }

    fn seen(name: Option<&str>) -> Seen {
        match name {
            Some("everyone") => Seen::Everyone,
            _ => Seen::Asker,
        }
    }

    /// The delivery `delivered` carries, checked at its time as
    /// `lunarlight-webhook` checks one and read; or what is expected of it
    /// where it is refused.
    fn received(delivered: &Delivered) -> Result<(Inbox, Vec<Interaction>), Json> {
        let inbox = inbox(&delivered.inbox).map_err(|error| refused(&error))?;
        let clock = FakeClock::at(delivered.now.parse::<Timestamp>().unwrap());
        let headers = Headers::received(delivered.headers.clone());
        let body = delivered.body.as_bytes();
        let verifier = RustCrypto::verifying().taking_rsa_from(openid::FEWEST_RSA_BITS);
        let read = match inbox.scheme() {
            Some(scheme) => {
                let keys: Keys = delivered
                    .keys
                    .iter()
                    .map(|key| Key::new(Secret::new(key.clone())))
                    .collect();
                let checked = verify(&verifier, &scheme, &headers, body, &keys, &clock);
                let verified = answered(checked)
                    .unwrap()
                    .map_err(|refusal| json!({ "refused": refusal.name() }))?;
                inbox.read(Vouched::Delivery(&verified), body)
            }
            None => {
                let set = delivered.key_set.as_ref().unwrap().to_string();
                let keys = inbox
                    .endorsed(set.as_bytes())
                    .map_err(|error| refused(&error))?;
                let token = delivered
                    .headers
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case("authorization"))
                    .and_then(|(_, value)| value.strip_prefix("Bearer "))
                    .unwrap();
                let rules = inbox.rules().unwrap();
                let checked = answered(rules.check(&verifier, token, &keys, &clock))
                    .unwrap()
                    .map_err(|refusal| json!({ "refused": refusal.name() }))?;
                inbox.read(Vouched::Token(&checked), body)
            }
        };
        read.map(|read| (inbox, read))
            .map_err(|error| refused(&error))
    }

    /// An interaction as a vector expects it.
    fn shown(read: &Interaction) -> Json {
        match read {
            Interaction::Ping => json!({ "kind": "ping" }),
            Interaction::Other => json!({ "kind": "other" }),
            Interaction::Command(command) => json!({
                "kind": "command",
                "name": command.name(),
                "text": command.text(),
                "options": command.options(),
                "place": command.place(),
                "user": command.user(),
                "reply": command.reply().vendor().name(),
                "service": command.reply().service(),
            }),
            Interaction::Press(press) => json!({
                "kind": "press",
                "action": press.action(),
                "value": press.value(),
                "message": press.message(),
                "place": press.place(),
                "user": press.user(),
                "reply": press.reply().vendor().name(),
                "service": press.reply().service(),
            }),
            other => panic!("{other:?} is no interaction a vector shows"),
        }
    }

    fn interaction(input: Json) -> Json {
        let delivered: Delivered = serde_json::from_value(input).unwrap();
        let (inbox, read) = match received(&delivered) {
            Ok(received) => received,
            Err(expected) => return expected,
        };
        let shown: Vec<Json> = read.iter().map(shown).collect();
        let said = delivered.said.as_deref().unwrap_or_default();
        let acknowledgement = inbox.acknowledgement(&read, seen(delivered.seen.as_deref()), said);
        json!({ "ok": { "read": shown, "acknowledgement": acknowledgement } })
    }

    fn replying(input: Json) -> Json {
        let mut delivered: Delivered = serde_json::from_value(input).unwrap();
        let (_, read) = match received(&delivered) {
            Ok(received) => received,
            Err(expected) => return expected,
        };
        let reply = match read.first() {
            Some(Interaction::Command(command)) => command.reply(),
            Some(Interaction::Press(press)) => press.reply(),
            other => panic!("{other:?} has no reply"),
        };
        let target = match target(delivered.target.take().unwrap()) {
            Ok(target) => target,
            Err(error) => return refused(&error),
        };
        let markdown = delivered.markdown.as_deref().unwrap();
        match target.answer(reply, markdown, seen(delivered.seen.as_deref())) {
            Ok(requests) => json!({ "ok": requests.iter().map(written).collect::<Vec<_>>() }),
            Err(error) => refused(&error),
        }
    }

    /// An error as a vector expects it: its kind, and the places it names.
    fn refused(error: &Error) -> Json {
        let mut expected = json!({ "error": error.kind() });
        if let Some(status) = error.status() {
            expected["status"] = json!(status);
        }
        if let Some(code) = error.code() {
            expected["code"] = json!(code);
        }
        if let Some(wait) = error.retry_after() {
            expected["wait_ms"] = json!(u64::try_from(wait.as_millis()).unwrap());
        }
        if let Some((count, most)) = error.sizes() {
            expected["count"] = json!(count);
            expected["most"] = json!(most);
        }
        if let Some(markdown) = error.markdown() {
            expected["markdown"] = json!(markdown.name());
        }
        expected
    }

    /// The answer to the case `case`, as its vector expects it.
    pub(crate) fn answer(case: &str, input: Json) -> Json {
        let answer = match case.split('/').next() {
            Some("interaction") => return interaction(input),
            Some("reply") => return replying(input),
            Some("post") => posting(input),
            Some("answer") => answering(input),
            Some("act") => acting(input),
            Some("done") => done(input),
            Some("pins") => pinning(input),
            Some("whoami") => whoami(input),
            Some("history") => history(input),
            _ => panic!("{case}: no such kind of case"),
        };
        match answer {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => refused(&error),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/chat"),
            "chat",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
