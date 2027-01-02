//! A target and its credential: one made before it has it, one given
//! another, and a webhook whose requests show none of its URL.
//!
//! What cuts a post needs no credential: the vendor, the way it is
//! reached and its limits say how a post is cut. So a target is made
//! without one where the credential comes later, a bot's token from a
//! sign-in over the network or a webhook's URL from whoever sends, and is
//! given it then, keeping all else it was told.

use lunarlight_http::Authorization;
use lunarlight_secret::Secret;

use super::{Access, Shown, Target, Way, base, carried, printable};
use crate::error::{Error, Kind};
use crate::vendor::Vendor;

impl Target {
    /// A Teams bot posting to `conversation` through `service`, as
    /// [`teams_bot`](Self::teams_bot) names them, that is not signed in.
    ///
    /// A bot signs in over the network, and what it posts is decided
    /// before that: this target cuts a post, writes each request and reads
    /// each answer as a signed one does. Its requests carry no
    /// `Authorization`, so the caller that holds the token adds it to
    /// each as it is sent, with [`Request::bearer`](lunarlight_http::Request::bearer),
    /// or makes the target [`signed`](Self::signed) once the bot is.
    ///
    /// ```
    /// use lunarlight_chat::{Cloud, Post, Target};
    /// use lunarlight_secret::Secret;
    ///
    /// let service = Cloud::Public.service();
    /// let target = Target::teams_bot_unsigned(service, "19:abc@thread.tacv2")?;
    /// assert!(!target.is_signed());
    /// let thread = target.cut(&Post::new("Release 2.0", "It is out.")?)?;
    /// let request = target.request(&thread, 0, &[])?;
    /// assert!(request.headers.get("Authorization").is_none());
    ///
    /// let signed = target.signed(Secret::new("a-token".to_owned()))?;
    /// let request = signed.request(&thread, 0, &[])?;
    /// assert!(request.headers.get("Authorization").is_some());
    /// # Ok::<(), lunarlight_chat::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] and [`Kind::BadPlace`] as
    /// [`teams_bot`](Self::teams_bot).
    pub fn teams_bot_unsigned(service: &str, conversation: &str) -> Result<Self, Error> {
        let service = base(service, Vendor::Teams)?;
        Self::api(Vendor::Teams, &service, None, conversation, printable)
    }

    /// The same target, each request carrying `token` in place of the one
    /// it carried, or of none: a bot that was not signed in, a token that
    /// ran out and was asked for again. Everything else the target was
    /// told is kept, so a thread it cut is one it sends. A target that
    /// [takes JSON](Self::json_webhook) carries it beside its URL, as a
    /// bearer's.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a chat's webhook, whose URL is its
    /// credential,
    /// and for an Apprise API, which takes a [login](Self::logged_in);
    /// [`Kind::BadToken`] as [`slack`](Self::slack).
    pub fn signed(self, token: Secret<String>) -> Result<Self, Error> {
        let vendor = self.vendor;
        if vendor == Vendor::Apprise {
            return Err(Error::of(Kind::Unsupported, vendor));
        }
        if vendor == Vendor::Webhook {
            let guard = Some(Access::Token(carried(token, vendor)?));
            return Ok(Self { guard, ..self });
        }
        // A chat's webhook takes no token, whatever is given as one.
        let way = match (self.way, carried(token, vendor)) {
            (Way::Webhook { .. }, _) => return Err(Error::of(Kind::Unsupported, vendor)),
            (_, Err(refused)) => return Err(refused),
            (Way::Api { base, place, .. }, Ok(token)) => Way::Api {
                base,
                token: Some(token),
                place,
            },
            (Way::Unplaced { base, .. }, Ok(token)) => Way::Unplaced {
                base,
                token: Some(token),
            },
            (Way::Server { base, .. }, Ok(token)) => Way::Server { base, token },
            (Way::Topic { base, topic, .. }, Ok(token)) => Way::Topic {
                base,
                topic,
                access: Some(Access::Token(token)),
            },
        };
        Ok(Self { way, ..self })
    }

    /// The same target, each request logged in as `user` with `password`,
    /// in place of the token or the login it carried, or of none: an ntfy
    /// server takes a user's own name and password as it takes a token
    /// (<https://docs.ntfy.sh/publish/#username-password>), and an Apprise
    /// API that asks for a login takes nothing else. A target that
    /// [takes JSON](Self::json_webhook) takes either.
    ///
    /// ```
    /// use lunarlight_chat::Target;
    /// use lunarlight_secret::Secret;
    ///
    /// let topic = Secret::new("deploys".to_owned());
    /// let password = Secret::new("a-password".to_owned());
    /// let target = Target::ntfy("https://ntfy.example", topic, None)?
    ///     .logged_in("ann", &password)?;
    /// assert!(!format!("{target:?}").contains("a-password"));
    /// # Ok::<(), lunarlight_chat::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target of any other vendor;
    /// [`Kind::BadToken`] where `user` holds a `:`, which would end the
    /// name there, or either holds a control character.
    pub fn logged_in(self, user: &str, password: &Secret<String>) -> Result<Self, Error> {
        let vendor = self.vendor;
        if !matches!(vendor, Vendor::Ntfy | Vendor::Apprise | Vendor::Webhook) {
            return Err(Error::of(Kind::Unsupported, vendor));
        }
        let login = Authorization::basic_header(user, password)
            .ok_or_else(|| Error::of(Kind::BadToken, vendor))?;
        let access = Some(Access::Login(login));
        Ok(match self.way {
            Way::Topic { base, topic, .. } => Self {
                way: Way::Topic {
                    base,
                    topic,
                    access,
                },
                ..self
            },
            way => Self {
                way,
                guard: access,
                ..self
            },
        })
    }

    /// Whether every request it writes carries the credential its vendor
    /// asks for: any target but a bot that is
    /// [not signed in](Self::teams_bot_unsigned), or an app that holds no
    /// token ([`discord_unsigned`](Self::discord_unsigned),
    /// [`slack_unsigned`](Self::slack_unsigned)).
    #[must_use]
    pub const fn is_signed(&self) -> bool {
        !matches!(
            self.way,
            Way::Api { token: None, .. } | Way::Unplaced { token: None, .. }
        )
    }

    /// A Teams Workflows webhook that is not addressed: it cuts a post as
    /// [`teams_webhook`](Self::teams_webhook) does, and reads an answer,
    /// and writes no request until it is [`addressed`](Self::addressed).
    ///
    /// A webhook's URL is a credential, and how a post is cut does not
    /// depend on it: what cuts a post, to show it or to count its
    /// messages, then holds no credential at all, and only what sends it
    /// is given the URL.
    ///
    /// ```
    /// use lunarlight_chat::{Kind, Post, Target};
    /// use lunarlight_secret::Secret;
    ///
    /// let target = Target::teams_webhook_unaddressed();
    /// let thread = target.cut(&Post::new("Release 2.0", "It is out.")?)?;
    /// let unsent = target.request(&thread, 0, &[]).unwrap_err();
    /// assert_eq!(unsent.reason(), Kind::BadUrl);
    ///
    /// let url = Secret::new("https://example.webhook.office.com/workflows/abc".to_owned());
    /// let request = target.addressed(url)?.sealed()?.request(&thread, 0, &[])?;
    /// assert_eq!(request.url.redacted(), "[REDACTED]");
    /// # Ok::<(), lunarlight_chat::Error>(())
    /// ```
    #[must_use]
    pub fn teams_webhook_unaddressed() -> Self {
        Self::reached(Vendor::Teams, Way::Webhook { url: None })
    }

    /// A Slack incoming webhook that is not addressed: it cuts a post as
    /// [`slack_webhook`](Self::slack_webhook) does, and is otherwise as a
    /// [Teams webhook with no URL](Self::teams_webhook_unaddressed) is,
    /// given its URL by [`addressed`](Self::addressed).
    #[must_use]
    pub fn slack_webhook_unaddressed() -> Self {
        Self::reached(Vendor::Slack, Way::Webhook { url: None })
    }

    /// The same webhook, at `url` in place of the URL it had, or of none:
    /// one that was not addressed
    /// ([`teams_webhook_unaddressed`](Self::teams_webhook_unaddressed),
    /// [`slack_webhook_unaddressed`](Self::slack_webhook_unaddressed)), or
    /// one its chat issued anew. Everything else the target was told is
    /// kept, so a thread it cut is one it sends, and a token or a login it
    /// carries beside its URL goes to the new one: a secret bound to hosts
    /// goes to no other.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is no webhook, and for a
    /// Discord [`forum`](Self::forum) given a URL that names a thread;
    /// [`Kind::BadUrl`] as [`slack_webhook`](Self::slack_webhook).
    pub fn addressed(self, url: Secret<String>) -> Result<Self, Error> {
        let vendor = self.vendor;
        let threaded = self.forum && crate::answer::names_thread(url.expose());
        if !self.is_webhook() || threaded {
            return Err(Error::of(Kind::Unsupported, vendor));
        }
        let Self { way, .. } = Self::webhook_over(vendor, url, self.http)?;
        Ok(Self { way, ..self })
    }

    /// Whether a request can be written to it: any target but a webhook
    /// that is not [`addressed`](Self::addressed).
    #[must_use]
    pub const fn is_addressed(&self) -> bool {
        !matches!(self.way, Way::Webhook { url: None })
    }

    /// The same webhook, each request showing nothing of its URL.
    ///
    /// A request shows a webhook's URL by its origin, `https://` and its
    /// host, and holds the rest, so that a log says where a request went
    /// and not the credential it went with. Where the host says too much,
    /// as the host of a Teams workflow names the region and the
    /// environment it runs in, a sealed target holds all of it: the
    /// request's `Debug` and `Display` show the URL as one secret, under
    /// the name the caller gave it, bound to the hosts it was bound to.
    /// What this crate adds to it, as Discord's `wait=true`, is no secret
    /// and is shown.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is no webhook: its URL is
    /// no credential.
    pub fn sealed(self) -> Result<Self, Error> {
        if !self.is_webhook() {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        }
        Ok(Self {
            shown: Shown::Nothing,
            ..self
        })
    }

    /// Whether each request shows nothing of its webhook's URL.
    #[must_use]
    pub const fn is_sealed(&self) -> bool {
        matches!(self.shown, Shown::Nothing)
    }
}
