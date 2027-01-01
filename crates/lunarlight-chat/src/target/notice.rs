//! The targets that take a notice and thread none: an ntfy topic, a Gotify
//! server, an Apprise API, by a key or at an address, and a plain webhook,
//! with what each notice is given beside its words.

use lunarlight_http::Plain;
use lunarlight_markdown::chat::Profile;
use lunarlight_secret::Secret;

use super::{Access, MOST_NTFY_TOPIC_BYTES, Notices, Target, Way, base_over, carried};
use crate::error::{Error, Kind};
use crate::vendor::{
    MOST_APPRISE_KEY_BYTES, MOST_APPRISE_TAGS, MOST_APPRISE_URLS, MOST_APPRISE_URLS_BYTES,
    MOST_NTFY_TAGS_BYTES, Vendor,
};

/// What a notice through an Apprise API tells of, which each service it is
/// passed on to shows its own way, as a colour or an icon
/// (<https://github.com/caronc/apprise-api#persistent-stateful-storage-solution>).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Tone {
    /// Something to know, which a notice is where nothing else is said.
    Info,
    /// Something that went well.
    Success,
    /// Something to look at.
    Warning,
    /// Something that failed.
    Failure,
}

impl Tone {
    /// Every tone.
    pub const ALL: [Self; 4] = [Self::Info, Self::Success, Self::Warning, Self::Failure];

    /// The tone as Apprise spells it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Failure => "failure",
        }
    }
}

impl Target {
    /// The topic `topic` on the ntfy server at `server`, such as
    /// `https://ntfy.sh`, published to as JSON, with the access token
    /// `token` where the topic is guarded by one, or
    /// [`logged_in`](Self::logged_in) where it is guarded by a user's name
    /// and password (<https://docs.ntfy.sh/publish/#publish-as-json>). A
    /// message after the first is a notice of its own after it.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `server` is no base, as
    /// [`matrix`](Self::matrix) refuses one; [`Kind::BadPlace`] where
    /// `topic` is not 1 to [`MOST_NTFY_TOPIC_BYTES`] ASCII letters, digits,
    /// `-` and `_`; [`Kind::BadToken`] as [`slack`](Self::slack).
    pub fn ntfy(
        server: &str,
        topic: Secret<String>,
        token: Option<Secret<String>>,
    ) -> Result<Self, Error> {
        Self::ntfy_over(server, topic, token, Plain::Loopback)
    }

    /// The same, on a server that may be reached over plain `http` on any
    /// host, such as `http://ntfy.lan:2586`: for one the caller runs on a
    /// network that serves no TLS. [`ntfy`](Self::ntfy) takes plain `http`
    /// to this machine alone.
    ///
    /// **Whoever is on that network reads what is sent**: the token, or the
    /// name and password, with which they may publish and read as the caller
    /// does, the topic's name, and every notice, and may change a notice on
    /// its way. Nothing else is looser: what a URL may be and what a
    /// credential may hold are as they are over `https`, and a secret bound
    /// to hosts goes out in the clear only where its binding says so
    /// (`Bound::over_plain`).
    ///
    /// It says how the server is reached, and not that it may be: what sends
    /// the request decides that. `lunarlight-egress`'s standard policy
    /// reaches the internet alone, and refuses a private address whatever
    /// the scheme. A caller that means one gives what sends to it a policy of
    /// its own, `Policy::STANDARD.outward(Outward::InternalAllowed)` held
    /// with `only` to that server's host, and keeps the standard one for
    /// every URL somebody else chose; a host of one label, as `ntfy` is, is
    /// named by `one_label` instead.
    ///
    /// ```
    /// use lunarlight_chat::{Kind, Target};
    /// use lunarlight_secret::Secret;
    ///
    /// let topic = || Secret::new("alerts".to_owned());
    /// let at = "http://ntfy.lan:2586";
    /// assert_eq!(Target::ntfy(at, topic(), None).unwrap_err().reason(), Kind::BadUrl);
    /// assert!(Target::ntfy_allowing_http(at, topic(), None).is_ok());
    /// ```
    ///
    /// # Errors
    ///
    /// As [`ntfy`](Self::ntfy), but for plain `http`.
    pub fn ntfy_allowing_http(
        server: &str,
        topic: Secret<String>,
        token: Option<Secret<String>>,
    ) -> Result<Self, Error> {
        Self::ntfy_over(server, topic, token, Plain::Allowed)
    }

    fn ntfy_over(
        server: &str,
        topic: Secret<String>,
        token: Option<Secret<String>>,
        http: Plain,
    ) -> Result<Self, Error> {
        let base = base_over(server, Vendor::Ntfy, http)?;
        if !named(topic.expose(), MOST_NTFY_TOPIC_BYTES) {
            return Err(Error::of(Kind::BadPlace, Vendor::Ntfy));
        }
        let access = token
            .map(|token| carried(token, Vendor::Ntfy).map(Access::Token))
            .transpose()?;
        let way = Way::Topic {
            base,
            topic,
            access,
        };
        Ok(Self {
            http,
            ..Self::reached(Vendor::Ntfy, way)
        })
    }

    /// The Gotify server at `server`, posted to as the application whose
    /// token is `token`, through its `/message`
    /// (<https://gotify.net/docs/pushmsg>). A message after the first is a
    /// notice of its own after it. It reads its notices back once it is
    /// [`reading_with`](Self::reading_with) a client's token.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `server` is no base, as
    /// [`matrix`](Self::matrix) refuses one; [`Kind::BadToken`] as
    /// [`slack`](Self::slack).
    pub fn gotify(server: &str, token: Secret<String>) -> Result<Self, Error> {
        Self::gotify_over(server, token, Plain::Loopback)
    }

    /// The same, at a server that may be reached over plain `http` on any
    /// host, as [`ntfy_allowing_http`](Self::ntfy_allowing_http) says, which
    /// says too how a private address is let through. Whoever is on the way
    /// reads the application's token, with which they may post as it, every
    /// notice, and the client's token where it is
    /// [`reading_with`](Self::reading_with) one, which reads and deletes
    /// every notice of its user.
    ///
    /// # Errors
    ///
    /// As [`gotify`](Self::gotify), but for plain `http`.
    pub fn gotify_allowing_http(server: &str, token: Secret<String>) -> Result<Self, Error> {
        Self::gotify_over(server, token, Plain::Allowed)
    }

    fn gotify_over(server: &str, token: Secret<String>, http: Plain) -> Result<Self, Error> {
        let base = base_over(server, Vendor::Gotify, http)?;
        let token = carried(token, Vendor::Gotify)?;
        Ok(Self {
            http,
            ..Self::reached(Vendor::Gotify, Way::Server { base, token })
        })
    }

    /// The same Gotify server, each notice in plain text, each link's target
    /// spelled out, as an ntfy notice is written, and said to be
    /// `text/plain` (<https://gotify.net/docs/msgextras>, `client::display`).
    ///
    /// Otherwise a notice is Markdown, which Gotify's web page and its
    /// Android app show. What a stranger wrote is inert in it either way; in
    /// plain text no client reads it as markup at all, as Gotify advises for
    /// a text from outside, and one that shows no Markdown shows no marks.
    /// A profile of the caller's ([`cut_with`](Self::cut_with)) then starts
    /// from [`Vendor::Ntfy`]'s, and is held to it.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for any target but a Gotify server.
    pub fn plain_text(self) -> Result<Self, Error> {
        if self.vendor != Vendor::Gotify {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        }
        Ok(Self {
            notices: Notices::Plain,
            ..self
        })
    }

    /// Whether a Gotify server's notices are in
    /// [plain text](Self::plain_text).
    #[must_use]
    pub const fn is_plain_text(&self) -> bool {
        matches!(self.notices, Notices::Plain)
    }

    /// The profile a post to it is written with, and a caller's is held to:
    /// its vendor's own, and ntfy's, which is plain text, for a Gotify
    /// notice in plain text.
    pub(crate) const fn own_profile(&self) -> Profile<'static> {
        if self.is_plain_text() {
            Vendor::Ntfy.profile()
        } else {
            self.vendor.profile()
        }
    }

    /// The same target, each notice of the priority `level`: on ntfy 1, the
    /// least, to 5, the most urgent, and 3 where none is given
    /// (<https://docs.ntfy.sh/publish/#message-priority>); on Gotify 0 to
    /// 10, and the application's own where none is given
    /// (<https://gotify.net/docs/pushmsg>).
    ///
    /// # Errors
    ///
    /// [`Kind::BadPriority`] where `level` is not one the vendor takes;
    /// [`Kind::Unsupported`] for a vendor that orders no notices.
    pub fn priority(self, level: u8) -> Result<Self, Error> {
        let levels = match self.vendor {
            Vendor::Ntfy => 1..=5,
            Vendor::Gotify => 0..=10,
            vendor => return Err(Error::of(Kind::Unsupported, vendor)),
        };
        if !levels.contains(&level) {
            return Err(Error::of(Kind::BadPriority, self.vendor));
        }
        Ok(Self {
            priority: Some(level),
            ..self
        })
    }

    /// The configuration kept under `key` by the Apprise API at `server`,
    /// notified through its `/notify/{key}`
    /// (<https://github.com/caronc/apprise-api#persistent-stateful-storage-solution>),
    /// which passes each notice on to the services that configuration
    /// names. The text is sent as Markdown, which Apprise writes as each
    /// service shows it. A server that asks for a login is given one by
    /// [`logged_in`](Self::logged_in). A message after the first is a
    /// notice of its own after it.
    ///
    /// Whoever knows the key of a configuration no login guards notifies
    /// through it, so the key is a secret.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `server` is no base, as
    /// [`matrix`](Self::matrix) refuses one; [`Kind::BadPlace`] where `key`
    /// is not 1 to [`MOST_APPRISE_KEY_BYTES`] ASCII letters, digits, `-`
    /// and `_`.
    pub fn apprise(server: &str, key: Secret<String>) -> Result<Self, Error> {
        Self::apprise_over(server, key, Plain::Loopback)
    }

    /// The same, at a server that may be reached over plain `http` on any
    /// host, as [`ntfy_allowing_http`](Self::ntfy_allowing_http) says, which
    /// says too how a private address is let through. Whoever is on the way
    /// reads the key and the login, with which they may notify as the caller
    /// does, and every notice.
    ///
    /// # Errors
    ///
    /// As [`apprise`](Self::apprise), but for plain `http`.
    pub fn apprise_allowing_http(server: &str, key: Secret<String>) -> Result<Self, Error> {
        Self::apprise_over(server, key, Plain::Allowed)
    }

    fn apprise_over(server: &str, key: Secret<String>, http: Plain) -> Result<Self, Error> {
        let base = base_over(server, Vendor::Apprise, http)?;
        if !named(key.expose(), MOST_APPRISE_KEY_BYTES) {
            return Err(Error::of(Kind::BadPlace, Vendor::Apprise));
        }
        let way = Way::Topic {
            base,
            topic: key,
            access: None,
        };
        Ok(Self {
            http,
            ..Self::reached(Vendor::Apprise, way)
        })
    }

    /// The Apprise API at `url`, posted to as it is given: its stateless
    /// `/notify`, which keeps no configuration and has no key, or the path a
    /// proxy gives it (<https://github.com/caronc/apprise-api#stateless-solution>).
    /// It notifies the services it is given [`to_services`](Self::to_services),
    /// or those the server names itself, and a server that asks for a login
    /// is given one by [`logged_in`](Self::logged_in).
    ///
    /// Each notice is the `title` of the first, the `body`, the `type` where
    /// it has a [`tone`](Self::tone), which the server takes as `info`
    /// where it has none, and no `format`: Apprise then passes the text on
    /// untouched, unless the server's `APPRISE_DEFAULT_FORMAT` names one.
    /// So the post's text, its link and its footer go out as they stand,
    /// whatever marks are in them.
    ///
    /// Nothing is escaped, so a text a stranger wrote is read by each
    /// service as its own markup: it may mention people, or show a link
    /// under another name. [`apprise`](Self::apprise) writes one inert.
    ///
    /// The URL may hold a key, so it is a secret, and a request shows its
    /// origin alone. Each answer is read as [`apprise`](Self::apprise)'s is:
    /// a `204`, which a server up to version 1.2 gives where it has no
    /// service to notify, says nobody was told.
    ///
    /// ```
    /// use lunarlight_chat::{Post, Target, Tone};
    /// use lunarlight_secret::Secret;
    ///
    /// let url = Secret::new("https://apprise.example/notify".to_owned());
    /// let service = Secret::new("slack://a/b/c".to_owned());
    /// let target = Target::apprise_at(url)?
    ///     .to_services(&[service])?
    ///     .tone(Tone::Warning)?;
    /// let thread = target.cut(&Post::new("Disk", "**91%** of /var_log")?)?;
    /// let request = target.request(&thread, 0, &[])?;
    /// assert_eq!(
    ///     request.body,
    ///     br#"{"title":"Disk","body":"**91%** of /var_log","type":"warning","urls":["slack://a/b/c"]}"#
    /// );
    /// assert!(!format!("{target:?}{request:?}").contains("slack://"));
    /// # Ok::<(), lunarlight_chat::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// As [`slack_webhook`](Self::slack_webhook).
    pub fn apprise_at(url: Secret<String>) -> Result<Self, Error> {
        Self::webhook(Vendor::Apprise, url)
    }

    /// The same, at a URL that may be plain `http` to any host, as
    /// [`ntfy_allowing_http`](Self::ntfy_allowing_http) says, which says too
    /// how a private address is let through. Whoever is on the way reads the
    /// URL's path, the login, every notice, and the URL of each service it
    /// is given [`to_services`](Self::to_services), which is that service's
    /// credential.
    ///
    /// # Errors
    ///
    /// As [`apprise_at`](Self::apprise_at), but for plain `http`.
    pub fn apprise_at_allowing_http(url: Secret<String>) -> Result<Self, Error> {
        Self::webhook_over(Vendor::Apprise, url, Plain::Allowed)
    }

    /// The same Apprise API, each notice naming `urls` as the services it is
    /// passed on to, in place of those it had; with none, the server
    /// notifies those its own `APPRISE_STATELESS_URLS` names
    /// (<https://github.com/caronc/apprise-api#stateless-solution>). A
    /// service's URL holds its credential, so no `Debug` shows one, and the
    /// body that carries them is sealed.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for any target but an Apprise API
    /// [at an address](Self::apprise_at): a kept configuration names its
    /// own; [`Kind::BadPlace`] where a URL is empty or holds white space or
    /// a control character, which would end it, where there are more than
    /// [`MOST_APPRISE_URLS`], or they are longer together than
    /// [`MOST_APPRISE_URLS_BYTES`].
    pub fn to_services(self, urls: &[Secret<String>]) -> Result<Self, Error> {
        if !self.verbatim() {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        }
        let mut each = urls.iter().map(Secret::expose);
        let size = each.clone().map(String::len).fold(0, usize::saturating_add);
        let taken = urls.len() <= MOST_APPRISE_URLS
            && size <= MOST_APPRISE_URLS_BYTES
            && each.all(|url| {
                !url.is_empty() && !url.contains(|at: char| at.is_whitespace() || at.is_control())
            });
        if !taken {
            return Err(Error::of(Kind::BadPlace, self.vendor));
        }
        Ok(Self {
            services: urls.to_vec(),
            ..self
        })
    }

    /// Whatever takes a `POST` of JSON at `url`, such as an automation of
    /// the reader's own, sent a post as this crate's own object:
    ///
    /// - `title` and `text`, in plain text, each link's target spelled out,
    ///   the footer after the text;
    /// - `link`, `time` in RFC 3339, `marker` and `route`, each where the
    ///   post has one.
    ///
    /// No bound is known, so a text is one message unless the
    /// [`limits`](Self::limits) set one, and each message after the first
    /// has a `text` alone. Any `2xx` says it was taken.
    ///
    /// A receiver that asks for a body of another shape is sent one the
    /// caller writes, a [`Payload`](crate::Payload), by
    /// [`request_json`](Self::request_json).
    ///
    /// A receiver that asks for a credential beside its URL is given a
    /// bearer's token by [`signed`](Self::signed), or a login by
    /// [`logged_in`](Self::logged_in). It is a secret in the request's
    /// `Authorization`, which goes over `https`, or plain `http` to this
    /// machine alone, as the URL may, unless the caller allows it elsewhere
    /// ([`json_webhook_allowing_http`](Self::json_webhook_allowing_http)). A redirect is an answer that refuses,
    /// [`Kind::Refused`]: `lunarlight-egress` follows none from a `POST`,
    /// whatever its policy, so neither the credential nor the body goes
    /// where one leads, and a client that follows one by itself is not to.
    ///
    /// Nothing signs what is sent: whoever holds the URL, and the
    /// credential where it asks for one, can post there.
    /// Events a receiver has to verify are `lunarlight-webhook-sender`'s.
    ///
    /// # Errors
    ///
    /// As [`slack_webhook`](Self::slack_webhook).
    pub fn json_webhook(url: Secret<String>) -> Result<Self, Error> {
        Self::webhook(Vendor::Webhook, url)
    }

    /// The same, at a URL that may be plain `http` to any host, as
    /// [`ntfy_allowing_http`](Self::ntfy_allowing_http) says, which says too
    /// how a private address is let through. Whoever is on the way reads the
    /// URL, the token or the login beside it, with which they may post there,
    /// and every body, a [`Payload`](crate::Payload)'s too.
    ///
    /// # Errors
    ///
    /// As [`json_webhook`](Self::json_webhook), but for plain `http`.
    pub fn json_webhook_allowing_http(url: Secret<String>) -> Result<Self, Error> {
        Self::webhook_over(Vendor::Webhook, url, Plain::Allowed)
    }

    /// The same target, each notice with `tags`, in place of those it had.
    ///
    /// On ntfy each notice shows them, one that names an emoji as that
    /// emoji before the title (<https://docs.ntfy.sh/publish/#tags-emojis>).
    /// On an Apprise API they pick who is notified: the services of the
    /// configuration tagged with any of them, where a notice with none goes
    /// to those that have no tag
    /// (<https://github.com/caronc/apprise-api#tagging>).
    ///
    /// # Errors
    ///
    /// [`Kind::BadTag`] where ntfy would read a tag otherwise than it is
    /// written, one that is empty, holds a `,` or a control character or
    /// has white space at an end, or where all of them are more than
    /// [`MOST_NTFY_TAGS_BYTES`]; and where one is no tag of Apprise's,
    /// ASCII letters, digits, `-` and `_` that begin with a letter or a
    /// digit, or they are more than [`MOST_APPRISE_TAGS`];
    /// [`Kind::Unsupported`] for a vendor that tags no notice.
    pub fn tags<T: AsRef<str>>(self, tags: &[T]) -> Result<Self, Error> {
        let mut each = tags.iter().map(<T as AsRef<str>>::as_ref);
        let taken = match self.vendor {
            Vendor::Ntfy => {
                let size = each.clone().map(str::len).fold(0, usize::saturating_add);
                size <= MOST_NTFY_TAGS_BYTES && each.all(ntfy_tag)
            }
            Vendor::Apprise => tags.len() <= MOST_APPRISE_TAGS && each.all(apprise_tag),
            vendor => return Err(Error::of(Kind::Unsupported, vendor)),
        };
        if !taken {
            return Err(Error::of(Kind::BadTag, self.vendor));
        }
        Ok(Self {
            tags: tags.iter().map(|tag| tag.as_ref().to_owned()).collect(),
            ..self
        })
    }

    /// The same target, each notice telling of what `tone` says.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for any target but an Apprise API, by a key or
    /// at an address.
    pub fn tone(self, tone: Tone) -> Result<Self, Error> {
        if self.vendor != Vendor::Apprise {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        }
        Ok(Self {
            tone: Some(tone),
            ..self
        })
    }

    /// What each notice is tagged with, in the order given.
    #[must_use]
    pub fn notice_tags(&self) -> &[String] {
        &self.tags
    }

    /// What each notice tells of, where the caller says.
    #[must_use]
    pub const fn notice_tone(&self) -> Option<Tone> {
        self.tone
    }
}

/// Whether `name` is 1 to `most` ASCII letters, digits, `-` and `_`.
fn named(name: &str, most: usize) -> bool {
    (1..=most).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// Whether ntfy keeps `tag` as it is written: it parts a notice's tags at
/// each `,` and takes the white space around each away.
fn ntfy_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.trim() == tag
        && !tag.contains(|each: char| each == ',' || each.is_control())
}

/// Whether `tag` is one Apprise reads as a tag, and not as two or as one
/// with a priority.
fn apprise_tag(tag: &str) -> bool {
    named(tag, usize::MAX) && tag.starts_with(|first: char| first.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests;
