//! Text that only a credential is written as.

use std::ops::Range;
use std::sync::LazyLock;

use lunarlight_withheld::key_pattern;
use regex::bytes::{Regex, RegexBuilder};

use crate::block;
use crate::checksum::Checksum;
use crate::error::RuleError;

mod syntax;

/// What parts two segments of a URL's path, written so that a shape writes
/// it once: `/`, and `/` as JSON may write it, `\/`, and as a URL inside a
/// query or a form writes it, `%2F`. PHP's `json_encode` escapes every `/`
/// unless it is told not to, so a URL in a log of JSON is written with the
/// second.
macro_rules! slash {
    () => {
        r"(?:/|\\/|%2[Ff])"
    };
}

/// What parts two segments of a URL's path, as a pattern.
pub(crate) const SLASH: &str = slash!();

/// What stands before a token whose first characters may end a word: the
/// start, an escape, `\n`, `\r`, `\t`, JSON's `\u0022` or a percent-encoded
/// byte, or a character a token is not written with. The escapes are asked
/// for first, as their last characters are a token's own, and it is the rule
/// `lunarlight-secret` asks before a JWT, but for the name a JWT may have
/// glued in front.
macro_rules! before {
    () => {
        r"(?:^|\\(?:[nrt]|u[0-9A-Fa-f]{4})|%[0-9A-Fa-f]{2}|[^A-Za-z0-9_-])"
    };
}

/// How a shape that ships is written.
#[derive(Clone, Copy)]
pub(crate) enum Written {
    /// As the pattern it holds.
    As(&'static str),
    /// As `lunarlight-secret`'s table of the prefixes vendors' keys open with
    /// writes the keys of the vendor the shape is named for: each prefix, and
    /// what follows it. A vendor is added there, once, for a path and a text.
    Keys,
    /// The same, as the group that is taken, after what `before!` asks before
    /// a token, where a prefix of the vendor's may end a word.
    KeysAfterAWord,
}

impl Written {
    /// The pattern of the shape `name`, written so: none where it is a vendor's
    /// keys and the table holds none of them.
    fn pattern(self, name: &str) -> Option<String> {
        match self {
            Self::As(pattern) => Some(pattern.to_owned()),
            Self::Keys => key_pattern(name),
            Self::KeysAfterAWord => Some(format!("{}({})", before!(), key_pattern(name)?)),
        }
    }
}

/// A shape that ships: a name, a pattern, for some a proof, and for some a
/// checksum.
pub(crate) type Row = (&'static str, String, Option<&'static str>, Option<Checksum>);

/// The shapes that ship, as [`WRITTEN`] writes them, each as a pattern. A shape
/// of keys whose vendor has no row is none, and a test asks a row of each.
pub(crate) static SHAPES: LazyLock<Vec<Row>> = LazyLock::new(|| {
    WRITTEN
        .iter()
        .filter_map(|&(name, written, proof, checksum)| {
            Some((name, written.pattern(name)?, proof, checksum))
        })
        .collect()
});

/// The shapes that ship, as they are written: a name, how its pattern is
/// written, for some a proof, and for some a checksum.
///
/// Each is anchored on a prefix that only a credential carries, so an ordinary
/// line is never touched. Where the prefix is also written in prose or in a
/// program's own names (`Basic`, `sk_test_` at the end of `task_test_`), the
/// proof is what tells a random value from a word. An IBAN and a BSN have no
/// prefix: what is found is a code or a number of the right length, and the
/// checksum is what tells one from an order number.
///
/// The patterns are published in `tables.json`, as data that a program in any
/// language reads and hands to its own engine, so they are written so that
/// Rust, PCRE and JavaScript read them alike: no flags, no look-around, no
/// `\w`, `\s` or `\b`, whose members differ, and no bounded count over a class
/// that holds more than ASCII. That is why a word in any case is spelled out.
///
/// They read in linear time in all three, also where PCRE and JavaScript go
/// back to try another way and Rust does not. A place where a search may start
/// and fail reads no further than the next such place: a value stops at what
/// begins another, and a proof is asked only where a match begins.
///
/// None of them has a word boundary in front. One would let a token through
/// wherever it follows an escape: in `token%3D…` and in a literal `\n…` the
/// character before the token is a letter. Where a token's own characters could
/// begin another one, as in a run of `eyJ`, or a prefix ends a word, as `sk-`
/// ends `task-`, the escapes are named instead.
///
/// Where a vendor documents a checksum in its tokens, as npm and Cloudflare
/// do, it is not checked: the prefix and the length are specific enough, and a
/// sum whose alphabet is not published could only let a real token through.
pub(crate) const WRITTEN: &[(&str, Written, Option<&str>, Option<Checksum>)] = &[
    // The one shape that goes on past its line. `block` reads it, and this is
    // where it begins.
    (block::NAME, Written::As(block::PATTERN), None, None),
    // The header, as a line and as a pair in JSON or a dumped map. What
    // follows the scheme goes whatever it looks like.
    (
        "authorization",
        Written::As(
            r#"[Aa][Uu][Tt][Hh][Oo][Rr][Ii][Zz][Aa][Tt][Ii][Oo][Nn][\]\\"' \t]*[:=][>\[\\"' \t]*(?:[Bb][Ee][Aa][Rr][Ee][Rr]|[Bb][Aa][Ss][Ii][Cc])[ \t]+([^\x00-\x20"'\\]+)"#,
        ),
        None,
        None,
    ),
    // Without the header's name, `Basic` and `bearer` are English words and
    // what follows is usually another one.
    (
        "scheme",
        Written::As(
            r"(?:[Bb][Ee][Aa][Rr][Ee][Rr]|[Bb][Aa][Ss][Ii][Cc])[ \t]+([A-Za-z0-9._~+/=|-]{8,})",
        ),
        Some(RANDOM),
        None,
    ),
    // A connection string carries its password in front of the host, which no
    // key reaches. Up to the last `@` of the authority, because that is the
    // one every client splits on.
    (
        "login",
        Written::As(r#"://([^\x00-\x20/?#:@"<>]*:[^\x00-\x20/?#"<>]+)@"#),
        None,
        None,
    ),
    // What an OAuth client is given for a token, and what signs a link. Both are
    // ordinary words outside a query or a form, so one of its signs is asked for.
    (
        "query",
        Written::As(r"[?&](?:[Cc]ode|[Ss]ig(?:nature)?)=([A-Za-z0-9._~%+/=*-]{16,})"),
        Some(RANDOM),
        None,
    ),
    (
        "query",
        Written::As(r"(?:code|sig(?:nature)?)=([A-Za-z0-9._~%+/*-]{16,}=*)&"),
        Some(RANDOM),
        None,
    ),
    // A webhook that a URL is the credential of carries its secret in the
    // path, where no key names it. Each is anchored on the service's own
    // host or its own form of path, and takes what only that service puts
    // there; a `/` is also found as JSON and a URL in a query write it.
    //
    // Slack's incoming webhooks, `hooks.slack.com/services/` and the
    // workspace's and the app's ids, and its workflows' and triggers' URLs,
    // with one id more or one fewer, end in the secret. The ids are left,
    // so a log still says which workspace and which app it posted to.
    (
        "slack_webhook",
        Written::As(concat!(
            r"hooks\.slack(?:-gov)?\.com",
            slash!(),
            "(?:services|workflows|triggers)",
            slash!(),
            "(?:[A-Za-z0-9]+",
            slash!(),
            "){1,3}([A-Za-z0-9]{20,})"
        )),
        None,
        None,
    ),
    // Discord's webhooks, `discord.com/api/webhooks/` and the webhook's id,
    // with or without a version of the API, end in its token, and so does
    // the URL an interaction is followed up at, with the application's id and
    // the interaction's token. The URL an interaction is answered at,
    // `interactions/`, the interaction's id and its token, is written so too,
    // with `/callback` after it. The id is left.
    (
        "discord_webhook",
        Written::As(concat!(
            r"discord(?:app)?\.com",
            slash!(),
            "api",
            slash!(),
            "(?:v[0-9]+",
            slash!(),
            ")?(?:webhooks|interactions)",
            slash!(),
            "[0-9]+",
            slash!(),
            "([A-Za-z0-9._-]{20,})"
        )),
        None,
        None,
    ),
    // Microsoft Teams' incoming webhooks, on a tenant's host of
    // `webhook.office.com`: `webhookb2/`, the group's and the tenant's ids
    // with an `@` between them, `IncomingWebhook/`, and then the webhook's
    // own id, its owner's and, in those made later, a signature. What
    // follows `IncomingWebhook/` goes; the group and the tenant are left.
    (
        "teams_webhook",
        Written::As(concat!(
            r"\.webhook\.office\.com",
            slash!(),
            "webhookb2",
            slash!(),
            "[0-9A-Fa-f-]{36}(?:@|%40)[0-9A-Fa-f-]{36}",
            slash!(),
            "IncomingWebhook",
            slash!(),
            "([0-9A-Fa-f]{32}",
            slash!(),
            "[0-9A-Fa-f-]{36}(?:",
            slash!(),
            "[A-Za-z0-9_-]{20,})?)"
        )),
        None,
        None,
    ),
    // Telegram's Bot API is asked at `/bot` and the bot's token, the bot's
    // id, `:` and thirty-five characters, on Telegram's host and on a Bot
    // API server a caller runs, so the token is taken by its own form after
    // `/bot` on any host. The id goes with it: the two are one token.
    (
        "telegram_bot",
        Written::As(concat!(
            slash!(),
            "bot([0-9]+(?::|%3[Aa])[A-Za-z0-9_-]{30,})"
        )),
        None,
        None,
    ),
    // A key in a path, as a query writes it with `=` and a path with `/`:
    // IFTTT's webhooks end in `/with/key/` and the key, and other services
    // put an API key or a token after a segment of that name. `token` and
    // `key` are words of a path too (`/oauth/token/revoke`), so the value is
    // asked to read as a random one.
    (
        "path_key",
        Written::As(concat!(
            slash!(),
            "(?:key|api[_-]?[Kk]ey|token|access[_-]?token)",
            slash!(),
            "([A-Za-z0-9._~-]{16,})"
        )),
        Some(RANDOM),
        None,
    ),
    (
        "netrc",
        Written::As(
            r#"machine[ \t]+[^ \t]+[ \t]+login[ \t]+[^ \t]+[ \t]+password[ \t]+([^ \t"'\\]+)"#,
        ),
        None,
        None,
    ),
    // A JWT, by the one rule every reader of one holds to, which the
    // withholder of `lunarlight-secret` keeps and says the reasons for. A
    // token of `lunarlight-token`'s is one.
    ("jwt", Written::As(lunarlight_withheld::JWT), None, None),
    ("github", Written::Keys, None, None),
    // GitLab's tokens, by the prefixes its documentation of them names: of an
    // agent, a CI/CD job (the `CI_JOB_TOKEN` a pipeline carries), a deploy
    // token, a feed, an incoming mail, an OAuth application's secret, a
    // personal or project access token, a pipeline trigger, a runner and a
    // service account.
    ("gitlab", Written::Keys, None, None),
    // Atlassian's API tokens, `ATATT`, a digit and some 180 characters, and
    // Bitbucket's app passwords, `ATBB` and 32 or more.
    ("atlassian", Written::Keys, None, None),
    ("google", Written::Keys, None, None),
    // Slack's tokens, `xoxc-` and `xoxd-` of a browser's session among them, and
    // `xapp-` for an app's, whose first piece is a version: without it, `xapp-` and a
    // word are the name of a component.
    ("slack", Written::Keys, None, None),
    // A Discord bot's token: the bot's id in Base64, which opens with `M`, `N` or
    // `O` as the id's first digit is written, a `.`, six characters of a time and
    // a `.`, and the secret. It opens as words do, so what is before it is asked
    // for as before an OpenAI key, and it is told from a dotted name by its proof.
    (
        "discord_bot",
        Written::As(concat!(
            before!(),
            r"([MNO][A-Za-z0-9_-]{23,25}\.[A-Za-z0-9_-]{6}\.[A-Za-z0-9_-]{27,})"
        )),
        Some(RANDOM),
        None,
    ),
    // Matrix's access tokens: Synapse's `syt_`, and the Matrix Authentication
    // Service's `mat_`, `mct_` and `mcr_` for an access, a compatibility and a
    // refresh token. `mat_` ends `format_`, so what is before it is asked for,
    // and a name of words is told from a token by its proof.
    ("matrix", Written::KeysAfterAWord, Some(RANDOM), None),
    ("stripe", Written::Keys, Some(RANDOM), None),
    // AWS's access keys, of capitals and digits: a name in capitals holds no
    // digit.
    ("aws", Written::Keys, Some("[0-9]"), None),
    // Anthropic's keys: `sk-ant-`, the kind and version of the key (`api03`,
    // `admin01`, `oat01`), and the key. Its documentation writes those three,
    // at https://platform.claude.com/docs/en/manage-claude/admin-api-keys and
    // the pages of API keys and OAuth; the pattern takes any kind, so a new
    // one is taken too.
    ("anthropic", Written::Keys, None, None),
    // OpenAI's keys: `sk-proj-` for a project, `sk-admin-` for the Admin API
    // and `sk-svcacct-` for a service account, as its API reference at
    // https://developers.openai.com/api/reference writes the first two, and
    // `sk-` and letters and digits for a user's key of the older kind, which
    // other services issue in the same form. `sk-` ends `task-`, `desk-` and
    // `risk-`, so what is before it is asked for, and a name of words such
    // as `sk-admin-panel-component` is told from a key by its proof.
    ("openai", Written::KeysAfterAWord, Some(RANDOM), None),
    // Linear's personal API keys, `lin_api_`, and its OAuth access tokens,
    // `lin_oauth_`, each followed by forty letters and digits or more: the
    // two kinds Linear has GitHub's secret scanning look for.
    ("linear", Written::Keys, None, None),
    // npm's access tokens: `npm_` and 36 letters and digits, of which the
    // last six are a CRC32 of the rest in Base62, as GitHub's changelog of
    // 2021-09-23 says.
    ("npm", Written::Keys, None, None),
    // Shopify's tokens: `shpat_` for an access token, `shppa_` for a
    // delegated one and `shprt_` for a refresh token, as
    // https://shopify.dev/docs/apps/build/authentication-authorization/access-tokens
    // writes them, and `shpca_` and `shpss_` for a custom app's token and an
    // app's shared secret; each with 32 characters.
    ("shopify", Written::Keys, None, None),
    // SendGrid's API keys: `SG.`, the key's id, `.` and its secret, 22 and 43
    // characters long. Twilio's documentation of them says a key may be
    // longer than its 69 characters, so the parts are as long as they come.
    ("sendgrid", Written::Keys, None, None),
    // Cloudflare's keys and tokens: `cfk_` for a global API key, `cfut_` for a
    // user's token and `cfat_` for an account's, each forty characters and a
    // checksum, and `cfoat_` for the OAuth token Wrangler is given, as
    // https://developers.cloudflare.com/fundamentals/api/get-started/token-formats/
    // writes them. Those made before the prefixes are forty characters with
    // nothing to tell them by.
    ("cloudflare", Written::Keys, None, None),
    // DigitalOcean's tokens: `doo_v1_` of an OAuth application, `dop_v1_` of a person
    // and `dor_v1_` that refreshes one, each with 64 digits, as gitleaks' rules at
    // 5f6ec56cfa have them.
    ("digitalocean", Written::Keys, None, None),
    // Hugging Face's tokens: `hf_` and 34 letters, by the same rules. `hf_transfer` is a
    // package of theirs.
    ("huggingface", Written::Keys, None, None),
    // PyPI's tokens: `pypi-` and a macaroon in base64url, whose first bytes, `AgEI`, are
    // those of its version and of the length of the index's name.
    ("pypi", Written::Keys, None, None),
    // An IBAN, electronically or in groups of four, as ISO 13616 writes one,
    // and what is glued to its end, so that its checksum can tell whether it
    // goes on past its length. What is before it is asked for as before a JWT,
    // but that a `-` or a `_` may stand there: a code inside a longer one is
    // none.
    (
        "iban",
        Written::As(
            r"(?:^|\\(?:[nrt]|u[0-9A-Fa-f]{4})|%[0-9A-Fa-f]{2}|[^A-Za-z0-9])([A-Z]{2}[0-9]{2}(?:[A-Za-z0-9]{11,30}|(?: [A-Za-z0-9]{4}){2,7}(?: [A-Za-z0-9]{1,4})?)[A-Za-z0-9]*)",
        ),
        None,
        Some(Checksum::Iban),
    ),
    // A Dutch citizen service number: a number on its own, which the checksum
    // holds to nine digits. A number glued to a letter, or to a `.` or a `,`
    // that makes it part of an amount, is taken whole and is no BSN, and so is
    // one after a `-` or a `_`, which is part of a name. An escape before it
    // is asked for first, as `%20` is followed by digits.
    (
        "bsn",
        Written::As(
            r"(?:^|%[0-9A-Fa-f]{2}|\\(?:[nrt]|u[0-9A-Fa-f]{4})|[^A-Za-z0-9.,_-])([0-9][A-Za-z0-9]*(?:[.,][A-Za-z0-9]+)*)",
        ),
        None,
        Some(Checksum::Bsn),
    ),
];

/// A segment of a URL's path, as RFC 3986's `pchar` writes one, but for the
/// `'`, `(`, `)`, `,`, `;` and `&` that end a URL in a sentence, a line of
/// code or a query more often than they are in a secret, and for `%2F`,
/// which is a [`SLASH`]. A `%` with two other digits is part of it, so a
/// secret that is percent-encoded goes whole.
pub(crate) const SEGMENT: &str =
    r"(?:[A-Za-z0-9._~!$*+=:@-]|%(?:[013-9A-Fa-f][0-9A-Fa-f]|2[0-9A-Ea-e]))+";

/// The characters of a prefix that a pattern reads as signs, written with a
/// `\` before them so that it reads each as itself, as `lunarlight-secret`
/// writes the prefixes of keys. Every other character of a prefix means itself
/// to every engine.
pub(crate) const ESCAPED: &str = lunarlight_withheld::ESCAPED;

/// What a random value has and a word does not: a digit beside a letter, or
/// capitals inside it more than once. Once is how a product is spelled.
pub(crate) const RANDOM: &str = r"[0-9][A-Za-z]|[A-Za-z][0-9]|[a-z][A-Z].*[a-z][A-Z]";

/// The shapes that ship, compiled the first time they are asked for and once
/// for the whole process.
static STANDARD: LazyLock<Result<Vec<Shape>, RuleError>> = LazyLock::new(|| {
    SHAPES
        .iter()
        .map(|(name, pattern, proof, checksum)| {
            let mut shape = Shape::new(name, pattern)?;
            if let Some(proof) = proof {
                shape = shape.proven_by(proof)?;
            }
            if let Some(checksum) = checksum {
                shape = shape.checked_by(*checksum);
            }
            Ok(shape)
        })
        .collect()
});

/// Text that only a credential is written as, as a pattern.
///
/// The pattern is read within one line and never across a line break or a
/// marker, over bytes, with classes that are ASCII. (A private key, which ships,
/// is the one that goes on.) Its first group is what is removed, so that what is
/// around it stays readable; without a group, all of the match is. One search
/// takes time linear in the line, whatever the pattern. One that has to look far past what it removes,
/// such as `a.*b|a`, does so for everything it removes.
///
/// A pattern keeps to what the Rust, PCRE and JavaScript engines read alike,
/// and is refused, as [`RuleError::Pattern`], where it does not:
///
/// - characters, which are matched as their UTF-8 bytes;
/// - `.` for any byte but a line break, and `^` and `$` for the start and the
///   end of the text, with no count after them;
/// - the escapes `\d`, `\w` and `\s` in their ASCII sense, `\t`, `\n`, `\v`,
///   `\f`, `\r`, `\xHH`, and a backslash before an ASCII sign to mean the sign;
/// - classes `[…]` and `[^…]` of ASCII characters, ranges and those escapes,
///   with no `[` within and no `&&`, `--` or `~~`;
/// - groups `(…)` and `(?:…)`, and `|` between alternatives;
/// - `*`, `+`, `?`, `{n}`, `{n,}` and `{n,m}`, each also with `?` after it.
///
/// Refused are flags such as `(?i)`, look-around, back-references, named
/// groups, `\b`, `\D`, `\W`, `\S`, `\x{…}` and other escapes, a count of a
/// count such as `a**`, `{,n}`, POSIX classes, characters past ASCII within a
/// class, groups more than 100 deep, and a pattern that makes more than 1 800
/// steps when its counts are written out, such as `(?:a{900}){3}`. A step is
/// a byte or a class, an anchor, an alternative, and what a count or a
/// group that captures adds.
///
/// A shape is compiled when it is made, and cloning one shares what was
/// compiled.
#[derive(Debug, Clone)]
pub struct Shape {
    name: String,
    pattern: Regex,
    /// What has to be found in what it would remove, all of them.
    proofs: Vec<Regex>,
    checksum: Option<Checksum>,
    /// Whether what it finds may go on past its line.
    block: bool,
}

impl Shape {
    /// The shape `name`, which is what a report calls it, matched by
    /// `pattern`.
    ///
    /// The pattern of the private key that ships is the private key, whatever
    /// the shape is called: what it finds goes on to the key's end.
    ///
    /// # Errors
    ///
    /// [`RuleError::Pattern`] where `pattern` cannot be read.
    pub fn new(name: &str, pattern: &str) -> Result<Self, RuleError> {
        Ok(Self {
            name: name.to_owned(),
            pattern: read(name, pattern)?,
            proofs: Vec::new(),
            checksum: None,
            block: pattern == block::PATTERN,
        })
    }

    /// The same shape, firing only where `proof` is found in what it would
    /// remove.
    ///
    /// The second look a pattern without look-ahead cannot take: `Basic` and
    /// eight letters is a header in one line and `Basic subscription` in the
    /// next. Asked for more than once, every proof has to be found, in any
    /// order, as one pattern says it of none: a digit and a capital.
    ///
    /// # Errors
    ///
    /// [`RuleError::Pattern`] where `proof` cannot be read.
    pub fn proven_by(mut self, proof: &str) -> Result<Self, RuleError> {
        self.proofs.push(read(&self.name, proof)?);
        Ok(self)
    }

    /// The same shape, firing only where what it would remove starts with a
    /// value whose `checksum` holds, and removing that value.
    ///
    /// The look no pattern can take: a number of nine digits is a BSN where
    /// its 11-test holds, and an amount where it does not. A proof, where
    /// there is one too, is asked of the value.
    #[must_use]
    pub fn checked_by(self, checksum: Checksum) -> Self {
        Self {
            checksum: Some(checksum),
            ..self
        }
    }

    /// The shape `name`: the segment of a URL's path that follows `prefix`,
    /// for a secret the caller knows the place of and not the value, such as
    /// the token of a link that resets a password, `/password/reset/`, or
    /// the key a service of its own is asked with.
    ///
    /// The segment begins right after the prefix and is the run of letters,
    /// digits and signs of a path's segment that follows it, so it ends at
    /// the next `/`, `?`, `#`, space or quote: `/hooks/` names the segment
    /// after `/hooks`, and `/bot` what follows `bot` in a segment that begins
    /// with it. A `/` of the prefix is also found as JSON and a URL in a
    /// query write it, `\/` and `%2F`, as the shapes that ship find theirs.
    /// The prefix is matched as it is written, case and all, with no
    /// boundary before it: only one that begins with `/` is never found
    /// inside a longer segment, as `/hooks/` is not in `/webhooks/`, while
    /// `bots.example/bot` is found in `evilbots.example/bot`, which takes
    /// more than was named and never less.
    ///
    /// What follows the prefix goes whatever it reads as: the caller named
    /// the place, and a value there that reads as a word is still the value.
    ///
    /// # Errors
    ///
    /// [`RuleError::Pattern`] where `prefix` is empty, or holds a space, a
    /// control or a character past ASCII, which no URL writes as it is, or
    /// is too long to read as a pattern is.
    pub fn segment_after(name: &str, prefix: &str) -> Result<Self, RuleError> {
        if prefix.is_empty() || !prefix.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(RuleError::Pattern {
                name: name.to_owned(),
                reason: "a prefix is one printable ASCII character or more, and no space"
                    .to_owned(),
            });
        }
        let mut pattern = String::new();
        for character in prefix.chars() {
            if character == '/' {
                pattern.push_str(SLASH);
                continue;
            }
            if ESCAPED.contains(character) {
                pattern.push('\\');
            }
            pattern.push(character);
        }
        Self::new(name, &format!("{pattern}({SEGMENT})"))
    }

    /// The shapes that ship, for a list that adds to them or leaves some out.
    ///
    /// # Errors
    ///
    /// [`RuleError::Pattern`], which none of them is: it is answered rather
    /// than hidden, because a shape left out in silence is a leak.
    pub fn standard() -> Result<Vec<Self>, RuleError> {
        STANDARD.clone()
    }

    /// What a report calls it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn is_block(&self) -> bool {
        self.block
    }

    /// Where in `line` there is something to remove.
    ///
    /// Each search goes on from where the last one ended, so together they are
    /// linear as long as none looks further than it removes. No shape that ships
    /// does, and their tests count it.
    pub(crate) fn found(&self, line: &[u8]) -> impl Iterator<Item = Range<usize>> {
        // Most lines hold none, which is told without room for its groups.
        let held = self.pattern.is_match(line);
        held.then(|| self.pattern.captures_iter(line))
            .into_iter()
            .flatten()
            .filter_map(|found| found.get(1).or_else(|| found.get(0)))
            .filter_map(|found| {
                let kept = match self.checksum {
                    Some(checksum) => checksum.kept(found.as_bytes())?,
                    None => found.len(),
                };
                let range = found.start()..found.start().saturating_add(kept);
                let value = line.get(range.clone()).unwrap_or_default();
                (!value.is_empty() && self.proves(value)).then_some(range)
            })
    }

    fn proves(&self, found: &[u8]) -> bool {
        self.proofs.iter().all(|proof| proof.is_match(found))
    }
}

/// A shape's `pattern`, read as every engine reads it, and compiled.
fn read(name: &str, pattern: &str) -> Result<Regex, RuleError> {
    let written = syntax::written(pattern).map_err(|reason| RuleError::Pattern {
        name: name.to_owned(),
        reason,
    })?;
    compiled(name, &written)
}

/// The bytes a pattern keeps of the machine it is searched with, where the
/// build draws one up as it reads: for each direction, and for each thread
/// that searches at once. The rules that ship fill a part of it, and a text
/// that asks for more is read by the machine that keeps nothing.
const MOST_KEPT: usize = 262_144;

/// `pattern` compiled without Unicode, so a class means the same here as it
/// does in PCRE and in JavaScript without their `u` flags, and no table of
/// Unicode's is carried to a Worker.
pub(crate) fn compiled(name: &str, pattern: &str) -> Result<Regex, RuleError> {
    RegexBuilder::new(pattern)
        .unicode(false)
        .dfa_size_limit(MOST_KEPT)
        .build()
        .map_err(|error| RuleError::Pattern {
            name: name.to_owned(),
            reason: error.to_string(),
        })
}

#[cfg(test)]
mod tests;
