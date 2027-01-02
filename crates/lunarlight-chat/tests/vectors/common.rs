//! What every kind of case reads alike: the `target` an `input` names, the
//! `post` it says, and a request written as a vector expects it.
//!
//! A `target` and a `post` are read here as the head of `vectors.rs` says
//! them, for every module that answers a kind or a call.
//!
//! An `apprise` target that names `webhook` in place of `base` and `place`
//! is posted to at that address, and a `webhook` one that names `token`
//! carries it as a bearer's.
//!
//! A Teams bot's `target` that has no `token` is one not signed in, whose
//! requests carry no `Authorization`.
//!
//! A `target` may also have:
//! - `unaddressed`: whether a Teams or a Slack webhook is made with no URL,
//!   and then given its `webhook` where the case names one;
//! - `unplaced`: whether a Slack, Discord, Matrix or Teams bot is made in no
//!   place, and names none; a Slack or a Discord one that names no `token`
//!   either is an app that holds none;
//! - `allowing_http`: whether an ntfy, Gotify, Apprise or webhook target may
//!   be reached over plain `http` on any host;
//! - `plain_text`: whether a Gotify server's notices are plain text;
//! - `sealed`: whether a webhook's requests show nothing of its URL;
//! - `forum`: whether a Discord target posts into a forum, each post a
//!   thread of its own;
//! - `archive_after`: `hour`, `day`, `three_days` or `week`, how long a
//!   thread a Discord bot opens is left before it is archived;
//! - `replacing_fragments`: whether a post's marker takes the place of its
//!   link's own fragment;
//! - `marking_links`: whether a Discord webhook writes a post's marker on
//!   its link;
//! - `user` and `password`: what an ntfy or an Apprise target is logged in
//!   with;
//! - `gathering_sections`: whether its answers to Slack are gathered into as
//!   few messages as hold their sections;
//! - `client`: the client's token a Gotify server's notices are read back
//!   with;
//! - `tags`: what each ntfy notice is tagged with, or which services an
//!   Apprise API notifies;
//! - `urls`: the services an Apprise API at an address is told to notify;
//! - `tone`: `info`, `success`, `warning` or `failure`, what each notice
//!   through an Apprise API tells of;
//! - `threaded`: whether a Teams bot posts each message after the first in
//!   the first's thread.
//!
//! Its `limits` may also have:
//! - `answer_parts`: the most messages of an answer;
//! - `mentions`: the most mentions a post names;
//! - `first_mentions`: the most of them the first message pings;
//! - `rest_mentions`: the most of them a message of mentions alone pings;
//! - `lenient`: whether the text is posted however it reads.
//!
//! A `post` may also have:
//! - `route`: written beside its marker;
//! - `footer`: Markdown its first message ends with;
//! - `buttons`: each `{ "label", "url" }`, a link, or `{ "label", "id" }`,
//!   an action, with `style`, `primary`, `secondary` (where it is left
//!   out) or `danger`, and `value`, a JSON object written as text, or
//!   `plain`, a value of any text, and `confirm`, the dialog that confirms
//!   it, `{ "title", "text", "yes", "no" }`.

use jiff::Timestamp;
use lunarlight_chat::{
    ArchiveAfter, Button, Confirm, Error, Limits, Mention, Post, Statuses, Style, Target, Tone,
    Vendor, Visibility,
};
use lunarlight_http::{Headers, IdempotencyKey, Request, Response};
use lunarlight_secret::Secret;
use serde::Deserialize;
use serde_json::{Value as Json, json};

/// A case's `target`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Aimed {
    vendor: String,
    webhook: Option<String>,
    token: Option<String>,
    place: Option<String>,
    base: Option<String>,
    agent: Option<String>,
    priority: Option<u8>,
    user: Option<String>,
    password: Option<String>,
    client: Option<String>,
    urls: Option<Vec<String>>,
    tags: Option<Vec<String>>,
    tone: Option<String>,
    marking: Option<String>,
    team: Option<String>,
    statuses: Option<Writing>,
    limits: Option<Bounds>,
    #[serde(default)]
    single: bool,
    unaddressed: Option<bool>,
    sealed: Option<bool>,
    #[serde(default)]
    forum: bool,
    archive_after: Option<String>,
    #[serde(default)]
    replacing_fragments: bool,
    marking_links: Option<bool>,
    gathering_sections: Option<bool>,
    unplaced: Option<bool>,
    allowing_http: Option<bool>,
    plain_text: Option<bool>,
    threaded: Option<bool>,
}

/// A mention a `post` names.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Named {
    user: Option<String>,
    role: Option<String>,
    name: Option<String>,
}

/// How a Mastodon target writes each status.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Writing {
    visibility: Option<String>,
    language: Option<String>,
    language_unlisted: Option<String>,
    warning: Option<String>,
    warning_written: Option<String>,
    url_length: Option<usize>,
}

/// A target's `limits`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bounds {
    title: Option<usize>,
    first: Option<usize>,
    rest: Option<usize>,
    message: Option<usize>,
    parts: Option<usize>,
    answer_parts: Option<usize>,
    mentions: Option<usize>,
    first_mentions: Option<usize>,
    rest_mentions: Option<usize>,
    markdown_bytes: Option<usize>,
    #[serde(default)]
    lenient: bool,
}

/// A case's `post`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Said {
    title: String,
    markdown: String,
    link: Option<String>,
    color: Option<[u8; 3]>,
    time: Option<String>,
    key: Option<String>,
    marker: Option<String>,
    route: Option<String>,
    footer: Option<String>,
    #[serde(default)]
    mentions: Vec<Named>,
    #[serde(default)]
    buttons: Vec<Pressed>,
}

/// A button a `post` carries: a link with `url`, or an action with `id`,
/// `style` and perhaps `value` or `plain`, and `confirm`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pressed {
    label: Option<String>,
    url: Option<String>,
    id: Option<String>,
    style: Option<String>,
    value: Option<String>,
    plain: Option<String>,
    confirm: Option<Confirming>,
}

/// The dialog a button is confirmed in.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Confirming {
    title: String,
    text: String,
    yes: String,
    no: String,
}

/// The button `pressed` names.
pub(crate) fn button(pressed: &Pressed) -> Result<Button, Error> {
    let label = pressed.label.as_deref();
    let button = match (&pressed.url, &pressed.id) {
        (Some(url), None) => Button::link(label.expect("a link has a label"), url)?,
        (None, Some(id)) if label.is_none() => Button::unlabelled(id)?,
        (None, Some(id)) => {
            let name = pressed.style.as_deref().unwrap_or("secondary");
            let style = Style::ALL
                .into_iter()
                .find(|style| style.name() == name)
                .unwrap_or_else(|| panic!("no style {name}"));
            Button::action(label.unwrap_or_default(), id, style)?
        }
        _ => panic!("a button names a url or an id"),
    };
    let button = match (&pressed.value, &pressed.plain) {
        (Some(value), None) => button.value(value)?,
        (None, Some(value)) => button.plain_value(value)?,
        (None, None) => button,
        _ => panic!("a button carries one value"),
    };
    match &pressed.confirm {
        Some(Confirming {
            title,
            text,
            yes,
            no,
        }) => button.confirm(Confirm::new(title, text, yes, no)?),
        None => Ok(button),
    }
}

/// The vendor `name` names.
pub(crate) fn vendor(name: &str) -> Vendor {
    match name {
        "slack" => Vendor::Slack,
        "discord" => Vendor::Discord,
        "teams" => Vendor::Teams,
        "matrix" => Vendor::Matrix,
        "mastodon" => Vendor::Mastodon,
        "ntfy" => Vendor::Ntfy,
        "gotify" => Vendor::Gotify,
        "apprise" => Vendor::Apprise,
        "webhook" => Vendor::Webhook,
        other => panic!("no vendor {other}"),
    }
}

pub(crate) fn statuses(written: Option<Writing>) -> Result<Statuses, Error> {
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
    if let Some(language) = written.language_unlisted {
        statuses = statuses.language_unlisted(&language)?;
    }
    if let Some(warning) = written.warning {
        statuses = statuses.warning(&warning);
    }
    if let Some(warning) = written.warning_written {
        statuses = statuses.warning_written(&warning);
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
        (bounds.answer_parts, Limits::answer_parts),
        (bounds.mentions, Limits::mentions),
        (bounds.first_mentions, Limits::first_mentions),
        (bounds.rest_mentions, Limits::rest_mentions),
    ];
    for (bound, setter) in set {
        if let Some(bound) = bound {
            limits = setter(limits, bound);
        }
    }
    if let Some(bytes) = bounds.markdown_bytes {
        limits = limits.markdown(lunarlight_markdown::Limits::default().bytes(bytes));
    }
    if bounds.lenient {
        limits = limits.lenient();
    }
    limits
}

/// The place at `vendor` that `aimed` names, whose credentials and whose way
/// of writing a status are taken out of it.
fn place(vendor: Vendor, aimed: &mut Aimed) -> Result<Target, Error> {
    if aimed.unplaced == Some(true) && aimed.token.is_none() {
        return match vendor {
            Vendor::Slack => Ok(Target::slack_unsigned()),
            Vendor::Discord => Ok(Target::discord_unsigned()),
            other => panic!("{other:?} has no app with no token"),
        };
    }
    if aimed.unplaced == Some(true) {
        let token = secret(aimed.token.take());
        let base = aimed.base.as_deref().unwrap_or_default();
        return match vendor {
            Vendor::Slack => Target::slack_unplaced(token),
            Vendor::Discord => Target::discord_unplaced(token),
            Vendor::Matrix => Target::matrix_unplaced(base, token),
            Vendor::Teams => Target::teams_bot_unplaced(base, token),
            other => panic!("{other:?} has no bot in no place"),
        };
    }
    if aimed.allowing_http == Some(true) {
        return over_http(vendor, aimed);
    }
    let target = match (vendor, aimed.webhook.take()) {
        (Vendor::Slack, Some(url)) if aimed.unaddressed == Some(true) => {
            Target::slack_webhook_unaddressed().addressed(secret(Some(url)))?
        }
        (Vendor::Slack, None) if aimed.unaddressed == Some(true) => {
            Target::slack_webhook_unaddressed()
        }
        (Vendor::Slack, Some(url)) => Target::slack_webhook(secret(Some(url)))?,
        (Vendor::Discord, Some(url)) => Target::discord_webhook(secret(Some(url)))?,
        (Vendor::Teams, Some(url)) if aimed.unaddressed == Some(true) => {
            Target::teams_webhook_unaddressed().addressed(secret(Some(url)))?
        }
        (Vendor::Teams, None) if aimed.unaddressed == Some(true) => {
            Target::teams_webhook_unaddressed()
        }
        (Vendor::Teams, Some(url)) => Target::teams_webhook(secret(Some(url)))?,
        (Vendor::Slack, None) => Target::slack(
            secret(aimed.token.take()),
            aimed.place.as_deref().unwrap_or_default(),
        )?,
        (Vendor::Discord, None) => Target::discord(
            secret(aimed.token.take()),
            aimed.place.as_deref().unwrap_or_default(),
        )?,
        (Vendor::Matrix, _) => Target::matrix(
            aimed.base.as_deref().unwrap_or_default(),
            secret(aimed.token.take()),
            aimed.place.as_deref().unwrap_or_default(),
        )?,
        (Vendor::Mastodon, _) => Target::mastodon(
            aimed.base.as_deref().unwrap_or_default(),
            secret(aimed.token.take()),
            statuses(aimed.statuses.take())?,
        )?,
        (Vendor::Teams, None) => {
            let service = aimed.base.as_deref().unwrap_or_default();
            let conversation = aimed.place.as_deref().unwrap_or_default();
            match aimed.token.take() {
                Some(token) => Target::teams_bot(service, Secret::new(token), conversation)?,
                None => Target::teams_bot_unsigned(service, conversation)?,
            }
        }
        (Vendor::Ntfy, None) => Target::ntfy(
            aimed.base.as_deref().unwrap_or_default(),
            secret(aimed.place.take()),
            aimed.token.take().map(Secret::new),
        )?,
        (Vendor::Gotify, None) => Target::gotify(
            aimed.base.as_deref().unwrap_or_default(),
            secret(aimed.token.take()),
        )?,
        (Vendor::Apprise, None) => Target::apprise(
            aimed.base.as_deref().unwrap_or_default(),
            secret(aimed.place.take()),
        )?,
        (Vendor::Apprise, Some(url)) => Target::apprise_at(secret(Some(url)))?,
        (Vendor::Webhook, Some(url)) => Target::json_webhook(secret(Some(url)))?,
        (other, None) => panic!("{other:?} is reached through a webhook alone"),
        (other, Some(_)) => panic!("{other:?} has no webhook"),
    };
    Ok(target)
}

/// The target of `vendor` that `aimed` names, reached over plain `http`
/// wherever it is.
fn over_http(vendor: Vendor, aimed: &mut Aimed) -> Result<Target, Error> {
    let base = aimed.base.as_deref().unwrap_or_default();
    match (vendor, aimed.webhook.take()) {
        (Vendor::Ntfy, None) => Target::ntfy_allowing_http(
            base,
            secret(aimed.place.take()),
            aimed.token.take().map(Secret::new),
        ),
        (Vendor::Gotify, None) => Target::gotify_allowing_http(base, secret(aimed.token.take())),
        (Vendor::Apprise, None) => Target::apprise_allowing_http(base, secret(aimed.place.take())),
        (Vendor::Apprise, Some(url)) => Target::apprise_at_allowing_http(secret(Some(url))),
        (Vendor::Webhook, Some(url)) => Target::json_webhook_allowing_http(secret(Some(url))),
        (other, _) => panic!("{other:?} is reached over https alone"),
    }
}

/// The target `aimed` names.
pub(crate) fn target(mut aimed: Aimed) -> Result<Target, Error> {
    let vendor = vendor(&aimed.vendor);
    let mut target = place(vendor, &mut aimed)?;
    if let (Some(base), Vendor::Slack | Vendor::Discord) = (&aimed.base, vendor) {
        target = target.at(base)?;
    }
    if let Some(team) = &aimed.team {
        target = target.in_team(team)?;
    }
    if let Some(agent) = &aimed.agent {
        target = target.identified(agent);
    }
    if let Some(level) = aimed.priority {
        target = target.priority(level)?;
    }
    target = noted(target, aimed.user.as_deref(), aimed.password, aimed.tone)?;
    if let Some(tags) = &aimed.tags {
        target = target.tags(tags)?;
    }
    if let (Vendor::Webhook, Some(token)) = (vendor, aimed.token.take()) {
        target = target.signed(Secret::new(token))?;
    }
    if let Some(urls) = aimed.urls {
        let urls: Vec<_> = urls.into_iter().map(Secret::new).collect();
        target = target.to_services(&urls)?;
    }
    if let Some(client) = aimed.client {
        target = target.reading_with(Secret::new(client))?;
    }
    if let Some(name) = &aimed.marking {
        target = target.marking(name)?;
    }
    if aimed.single {
        target = target.single();
    }
    if aimed.plain_text == Some(true) {
        target = target.plain_text()?;
    }
    if aimed.sealed == Some(true) {
        target = target.sealed()?;
    }
    if aimed.forum {
        target = target.forum()?;
    }
    if aimed.replacing_fragments {
        target = target.replacing_fragments();
    }
    if aimed.marking_links == Some(true) {
        target = target.marking_links()?;
    }
    if aimed.gathering_sections == Some(true) {
        target = target.gathering_sections()?;
    }
    if aimed.threaded == Some(true) {
        target = target.threaded()?;
    }
    if let Some(name) = &aimed.archive_after {
        let after = ArchiveAfter::ALL
            .into_iter()
            .find(|after| after.name() == name)
            .unwrap_or_else(|| panic!("no archive_after {name}"));
        target = target.archive_after(after)?;
    }
    Ok(target.limits(limits(aimed.limits)))
}

/// `target`, logged in as `user` with `password` and telling of `tone`,
/// each where the case gives it.
fn noted(
    mut target: Target,
    user: Option<&str>,
    password: Option<String>,
    tone: Option<String>,
) -> Result<Target, Error> {
    if let Some(user) = user {
        target = target.logged_in(user, &secret(password))?;
    }
    if let Some(name) = tone {
        let tone = Tone::ALL.into_iter().find(|tone| tone.name() == name);
        target = target.tone(tone.unwrap_or_else(|| panic!("no tone {name}")))?;
    }
    Ok(target)
}

/// `text` as a secret, empty where the case gives none.
pub(crate) fn secret(text: Option<String>) -> Secret<String> {
    Secret::new(text.unwrap_or_default())
}

/// The post `said` names.
pub(crate) fn post(said: &Said) -> Result<Post, Error> {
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
    if let Some(route) = &said.route {
        post = post.route(route)?;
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
    if let Some(footer) = &said.footer {
        post = post.footer(footer);
    }
    for pressed in &said.buttons {
        post = post.button(button(pressed)?);
    }
    Ok(post)
}

/// The answer a case gives: its `status`, its `headers` as pairs, and its
/// `body`, `null` where it is longer than a request reads.
pub(crate) fn response(
    status: u16,
    headers: Vec<(String, String)>,
    body: Option<String>,
) -> Response {
    Response {
        status,
        headers: Headers::received(headers),
        body: body.map(String::into_bytes),
        most: Request::MOST,
    }
}

/// `request` as a vector expects it.
pub(crate) fn written(request: &Request) -> Json {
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
