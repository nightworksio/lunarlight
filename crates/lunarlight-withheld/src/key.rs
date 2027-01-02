//! What tells a key from a name where it stands in a path, by its letters
//! alone.
//!
//! A key is drawn at random, and a name is written by somebody: a title, a
//! slug, a date and a version are made of words and numbers, parted by what
//! parts words. So a text is read piece by piece, and what is a word or a
//! number says nothing of a key.

use super::escaped::parted;
use super::names::segment_words;

/// The shortest run that reads as a key where it stands as a path segment of
/// its own.
///
/// Longer than any word or version a path is built from, and shorter than the
/// keys and passkeys services put there: thirty-two hexadecimal digits is the
/// usual shape.
pub const KEY_LENGTH: usize = 20;

/// The most characters of a piece that says nothing of what it stands in: `Q4`,
/// `v2` and `3D` are in titles, and a key is cut as short. The words of a name
/// are as long on the average at the least.
pub const MOST_SHORT_CHARS: usize = 3;

/// The most digits of a number that ends words written together,
/// `getUserById2`.
pub const MOST_NUMBER: usize = 4;

/// The length of a commit's hash.
pub const COMMIT: usize = 40;

/// A prefix a vendor's keys open with, and what follows it: what tells a key
/// from a name in a path, and the shape `lunarlight-redact` takes the vendor's
/// keys out of a text by. The two read one table, so a vendor is added once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct KeyPrefix {
    /// Whose keys open so: the name of the shape `lunarlight-redact` takes them
    /// by and reports them under.
    pub vendor: &'static str,
    /// What the keys open with.
    pub prefix: &'static str,
    /// The characters beside letters and digits that may follow, of `_`, `:`,
    /// `.`, `=`, `+` and `-`, with a `-` last, so that a class of a pattern
    /// reads each as itself.
    pub joints: &'static str,
    /// How many letters, digits and joints follow at the least.
    pub least: usize,
    /// What follows, as a pattern, where the vendor writes more than a run of
    /// letters, digits and joints: a digit first, two parts, or capitals alone.
    /// Without it, what follows is that run, after a kind and a version where
    /// the prefix is one of [`KEY_KINDED`].
    pub follows: Option<&'static str>,
}

impl KeyPrefix {
    /// What follows the prefix, as a pattern.
    fn rest(&self) -> String {
        if let Some(follows) = self.follows {
            return follows.to_owned();
        }
        let kind = if KEY_KINDED.contains(&self.prefix) {
            format!("[a-z]{{{LEAST_KIND},{MOST_KIND}}}[0-9]{{{VERSION}}}-")
        } else {
            String::new()
        };
        format!("{kind}[A-Za-z0-9{}]{{{},}}", self.joints, self.least)
    }

    /// The same prefix, with `follows` after it.
    const fn followed_by(self, follows: &'static str) -> Self {
        Self {
            follows: Some(follows),
            ..self
        }
    }
}

/// The prefix `prefix` of the keys of `vendor`, with `least` letters, digits or
/// `joints` after it.
const fn key(
    vendor: &'static str,
    prefix: &'static str,
    joints: &'static str,
    least: usize,
) -> KeyPrefix {
    KeyPrefix {
        vendor,
        prefix,
        joints,
        least,
        follows: None,
    }
}

/// What follows a prefix of Stripe's: base64, whose `/` parts the segment of a
/// path, so the path rule counts letters and digits alone.
const BASE64: &str = r"[A-Za-z0-9+/=]{10,}";

/// What follows a prefix of AWS's: capitals and digits.
const CAPITALS: &str = r"[A-Z0-9]{16,}";

/// What the keys of each vendor open with, the characters beside letters and
/// digits that may follow, and how many follow at the least: those make a key
/// of it, though they read as words. Fewer are the rest of a name, as in
/// `hf_transfer`. They stand in the order of their bytes.
///
/// Each is as the rule named beside it has it, of gitleaks'
/// `config/gitleaks.toml` at 5f6ec56cfa. Where `lunarlight-redact` takes a
/// shorter one, its length stands here, so that no path shows what a redactor
/// would take out: it builds its shape of each vendor from these rows, by
/// [`key_pattern`].
pub const KEY_PREFIXES: &[KeyPrefix] = &[
    // Google: gitleaks' `gcp-api-key` has 35, the redactor 30.
    key("google", "AIza", "_-", 30),
    // AWS: gitleaks' `aws-access-token`, a key that lasts and one that does
    // not.
    key("aws", "AKIA", "", 16).followed_by(CAPITALS),
    key("aws", "ASIA", "", 16).followed_by(CAPITALS),
    // Atlassian: an API token, `ATATT`, a digit and the rest, as gitleaks'
    // `atlassian-api-token` has it, and a Bitbucket app password; the redactor
    // takes 41 and 24. The digit is counted with the rest, or the shortest that
    // is no key would read as one drawn at random.
    key("atlassian", "ATATT", "_=-", 41).followed_by(r"[0-9][A-Za-z0-9_=-]{40,}"),
    key("atlassian", "ATBB", "", 24),
    // Google's client secrets, which the redactor names.
    key("google", "GOCSPX-", "_-", 10),
    // SendGrid: the redactor's, an id of 20, a `.` and a secret of 40;
    // gitleaks' `sendgrid-api-token` has 66.
    key("sendgrid", "SG.", "._-", 61).followed_by(r"[A-Za-z0-9_-]{20,}\.[A-Za-z0-9_-]{40,}"),
    // Cloudflare: the redactor's, which names Cloudflare's page of its formats.
    key("cloudflare", "cfat_", "_-", 40),
    key("cloudflare", "cfk_", "_-", 40),
    key("cloudflare", "cfoat_", "._-", 20),
    key("cloudflare", "cfut_", "_-", 40),
    // DigitalOcean: gitleaks' `digitalocean-access-token`, `digitalocean-pat`
    // and `digitalocean-refresh-token`.
    key("digitalocean", "doo_v1_", "", 64),
    key("digitalocean", "dop_v1_", "", 64),
    key("digitalocean", "dor_v1_", "", 64),
    // GitHub: gitleaks' `github-pat` and its kin have 36, and
    // `github-fine-grained-pat` 82 with a `_`; the redactor takes 20 of each.
    key("github", "gho_", "", 20),
    key("github", "ghp_", "", 20),
    key("github", "ghr_", "", 20),
    key("github", "ghs_", "", 20),
    key("github", "ghu_", "", 20),
    key("github", "github_pat_", "_", 20),
    // GitLab: gitleaks' `gitlab-pat`, and `gitlab-pat-routable` for the `.`,
    // and the other tokens GitLab's documentation of its token prefixes names,
    // as long: of an agent, a CI/CD job, a deploy token, a feed, an incoming
    // mail, an OAuth application, a pipeline trigger, a runner and a service
    // account.
    key("gitlab", "glagent-", "._-", 20),
    key("gitlab", "glcbt-", "._-", 20),
    key("gitlab", "gldt-", "._-", 20),
    key("gitlab", "glft-", "._-", 20),
    key("gitlab", "glimt-", "._-", 20),
    key("gitlab", "gloas-", "._-", 20),
    key("gitlab", "glpat-", "._-", 20),
    key("gitlab", "glptt-", "._-", 20),
    key("gitlab", "glrt-", "._-", 20),
    key("gitlab", "glsoat-", "._-", 20),
    // Hugging Face: gitleaks' `huggingface-access-token`, letters alone.
    key("huggingface", "hf_", "", 34),
    // Linear: the redactor's, and gitleaks' `linear-api-key`.
    key("linear", "lin_api_", "", 40),
    key("linear", "lin_oauth_", "", 40),
    // Matrix: the redactor's, for the access tokens of Synapse, `syt_`, and of
    // the Matrix Authentication Service, `mat_`, `mct_` and `mcr_`.
    key("matrix", "mat_", "_", 20),
    key("matrix", "mcr_", "_", 20),
    key("matrix", "mct_", "_", 20),
    // npm: gitleaks' `npm-access-token`, and GitHub's changelog of 2021-09-23.
    key("npm", "npm_", "", 36),
    // PyPI: gitleaks' `pypi-upload-token`, from the first bytes every token
    // opens with.
    key("pypi", "pypi-AgEI", "_-", 61),
    // Stripe: gitleaks' `stripe-access-token`.
    key("stripe", "rk_live_", "", 10).followed_by(BASE64),
    key("stripe", "rk_test_", "", 10).followed_by(BASE64),
    // Shopify: gitleaks' `shopify-access-token` and `shopify-shared-secret`,
    // and the redactor's for the others.
    key("shopify", "shpat_", "", 32),
    key("shopify", "shpca_", "", 32),
    key("shopify", "shppa_", "", 32),
    key("shopify", "shprt_", "", 32),
    key("shopify", "shpss_", "", 32),
    // OpenAI's older keys, and others' of that form: the redactor's, letters
    // and digits alone.
    key("openai", "sk-", "", 32),
    // OpenAI, as `sk-proj-` below.
    key("openai", "sk-admin-", "_-", 20),
    // Anthropic: the redactor's, which has its source, 20 after a kind and a
    // version, as `KEY_KINDED` says. gitleaks' `anthropic-api-key` has 95 after
    // `api03-`.
    key("anthropic", "sk-ant-", "_-", 20),
    // OpenAI: gitleaks' `openai-api-key` has 124, the redactor 20.
    key("openai", "sk-proj-", "_-", 20),
    // OpenAI, as above.
    key("openai", "sk-svcacct-", "_-", 20),
    // Stripe, as above.
    key("stripe", "sk_live_", "", 10).followed_by(BASE64),
    key("stripe", "sk_test_", "", 10).followed_by(BASE64),
    // Matrix, as above.
    key("matrix", "syt_", "_", 20),
    // Standard Webhooks, and Stripe's: base64 of 24 bytes at the least; the
    // redactor takes
    // 10. A `/` in it parts the segment.
    key("stripe", "whsec_", "+=", 10).followed_by(BASE64),
    // Slack: gitleaks' `slack-app-token` and its kin, pieces joined by a `-`;
    // the redactor takes 10.
    key("slack", "xapp-", "-", 10).followed_by(r"[0-9]-[A-Za-z0-9-]{8,}"),
    key("slack", "xoxa-", "-", 10),
    key("slack", "xoxb-", "-", 10),
    key("slack", "xoxc-", "-", 10),
    key("slack", "xoxd-", "-", 10),
    key("slack", "xoxe-", "-", 10),
    key("slack", "xoxo-", "-", 10),
    key("slack", "xoxp-", "-", 10),
    key("slack", "xoxr-", "-", 10),
    key("slack", "xoxs-", "-", 10),
    // Google's access tokens, which the redactor names.
    key("google", "ya29.", "._-", 10),
];

/// Those of [`KEY_PREFIXES`] after which a key says its kind and version, two
/// to eight small letters, two digits and a `-`, before what is counted:
/// `api03-`, `admin01-` and `oat01-` are three. Without them, `sk-ant-` opens a
/// slug.
pub const KEY_KINDED: &[&str] = &["sk-ant-"];

/// The characters of a prefix that a pattern reads as signs, written with a `\`
/// before them so that it reads each as itself. Every other character of a
/// prefix means itself to every engine.
pub const ESCAPED: &str = r"\.+*?()|[]{}^$";

/// The pattern the keys of `vendor` are written in, as every engine reads
/// alike: each of its prefixes of [`KEY_PREFIXES`] and what follows it. The
/// prefixes followed alike are read together, and what they open with alike is
/// read once, so a search tries one letter at each place it may start. `None`
/// where the table holds no key of `vendor`.
///
/// No two of a vendor's keys open at one place, so which is tried first changes
/// nothing.
#[must_use]
pub fn key_pattern(vendor: &str) -> Option<String> {
    let mut alike: Vec<(String, Vec<&str>)> = Vec::new();
    for key in KEY_PREFIXES.iter().filter(|key| key.vendor == vendor) {
        let follows = key.rest();
        match alike.iter_mut().find(|(same, _)| *same == follows) {
            Some((_, prefixes)) => prefixes.push(key.prefix),
            None => alike.push((follows, vec![key.prefix])),
        }
    }
    let patterns: Vec<String> = alike
        .iter()
        .map(|(follows, prefixes)| format!("{}{follows}", grouped(prefixes)))
        .collect();
    (!patterns.is_empty()).then(|| patterns.join("|"))
}

/// `prefixes`, in the order of their bytes and none twice, as a pattern that
/// can stand before another.
fn grouped(prefixes: &[&str]) -> String {
    match either(prefixes) {
        (pattern, true) => format!("(?:{pattern})"),
        (pattern, false) => pattern,
    }
}

/// `prefixes`, in the order of their bytes and none twice, as a pattern that
/// reads what they open with alike once, and whether it is of several
/// alternatives.
fn either(prefixes: &[&str]) -> (String, bool) {
    let [first, others @ ..] = prefixes else {
        return (String::new(), false);
    };
    if others.is_empty() {
        return (literal(first), false);
    }
    let common = others.iter().fold(first.len(), |common, other| {
        let alike = first
            .bytes()
            .zip(other.bytes())
            .take_while(|(one, two)| one == two);
        alike.count().min(common)
    });
    if let Some(opening) = first.get(..common).filter(|opening| !opening.is_empty()) {
        let rests: Vec<&str> = prefixes
            .iter()
            .filter_map(|prefix| prefix.get(common..))
            .collect();
        return (format!("{}{}", literal(opening), grouped(&rests)), false);
    }
    // As they stand in the order of their bytes, those that open with one byte
    // stand together, and as no byte opens them all, there are two runs of them
    // or more.
    let parts: Vec<String> = prefixes
        .chunk_by(|one, two| one.bytes().next() == two.bytes().next())
        .map(|alike| either(alike).0)
        .collect();
    (parts.join("|"), true)
}

/// `prefix` as a pattern that reads it as written: with a `\` before each of
/// its characters that are [`ESCAPED`].
fn literal(prefix: &str) -> String {
    prefix
        .chars()
        .flat_map(|character| {
            ESCAPED
                .contains(character)
                .then_some('\\')
                .into_iter()
                .chain([character])
        })
        .collect()
}

/// What parts the pieces of a name or of a key.
pub const JOINTS: [char; 6] = ['_', ':', '.', '=', '+', '-'];

/// The fewest and the most letters of a key's kind, and the digits of its
/// version.
const LEAST_KIND: usize = 2;
const MOST_KIND: usize = 8;
const VERSION: usize = 2;

/// The kinds of characters a text holds.
#[derive(Clone, Copy, Default)]
struct Kinds {
    digit: bool,
    capital: bool,
    small: bool,
}

impl Kinds {
    /// The kinds `text` holds.
    fn of(text: &str) -> Self {
        text.bytes().fold(Self::default(), |kinds, byte| Self {
            digit: kinds.digit || byte.is_ascii_digit(),
            capital: kinds.capital || byte.is_ascii_uppercase(),
            small: kinds.small || byte.is_ascii_lowercase(),
        })
    }

    /// Whether there are two of them or three.
    fn are_mixed(self) -> bool {
        self.digit && (self.capital || self.small) || self.capital && self.small
    }

    /// The kinds of either.
    fn and(self, other: Self) -> Self {
        Self {
            digit: self.digit || other.digit,
            capital: self.capital || other.capital,
            small: self.small || other.small,
        }
    }
}

/// Whether `character` parts the pieces of a name or of a key.
fn joins(character: char) -> bool {
    JOINTS.contains(&character)
}

/// Whether `text` reads as a key rather than as a name: it opens a word with
/// what a vendor's keys open with, or a run of ASCII letters and digits in it,
/// with `-`, `_`, `:`, `.`, `=` and `+` between them, is drawn at random, or
/// all its runs together are. Another character, a `!` or an `é`,
/// percent-encoded or not, ends a run, and hides none.
///
/// `after_a_commit_word` is whether forty hexadecimal digits in it are a
/// commit's hash.
pub(super) fn reads_as_key(text: &str, after_a_commit_word: bool) -> bool {
    // Most segments are a word or two, and are let go by their length.
    if text.len() < SHORTEST {
        return false;
    }
    let text = parted(text);
    opens_as_a_key(&text) || holds_a_drawn_run(&text, after_a_commit_word)
}

/// The fewest bytes of a text that reads as a key: those of the shortest of
/// [`KEY_PREFIXES`] with what follows it, which a run drawn at random is longer
/// than.
const SHORTEST: usize = 15;

/// Whether a run of `text` is drawn at random, or all its runs together are.
fn holds_a_drawn_run(text: &str, after_a_commit_word: bool) -> bool {
    // Of one kind of characters, each piece is a word or a number.
    if !Kinds::of(text).are_mixed() {
        return false;
    }
    let runs = || {
        text.split(|character: char| !character.is_ascii_alphanumeric() && !joins(character))
            .filter(|run| !run.is_empty())
    };
    if runs().any(|run| is_drawn(run.len(), run.split(joins), after_a_commit_word)) {
        return true;
    }
    // Two and more are one run together, with a joint between each two.
    let together = runs().fold(0_usize, |length, run| {
        length.saturating_add(run.len()).saturating_add(1)
    });
    let pieces = runs().flat_map(|run| run.split(joins));
    runs().nth(1).is_some() && is_drawn(together.saturating_sub(1), pieces, after_a_commit_word)
}

/// Whether a word of `text` opens with one of [`KEY_PREFIXES`], and goes on for
/// as long as its keys do.
fn opens_as_a_key(text: &str) -> bool {
    let mut within = false;
    text.bytes().enumerate().any(|(at, byte)| {
        let starts = !std::mem::replace(&mut within, byte.is_ascii_alphanumeric());
        // A text may open a word at every other byte, so the first letter is
        // asked before a prefix is compared.
        starts
            && KEY_PREFIXES
                .iter()
                .filter(|key| key.prefix.as_bytes().first() == Some(&byte))
                .any(|key| {
                    text.get(at..)
                        .is_some_and(|from| opens_with(from, key.prefix, key.joints, key.least))
                })
    })
}

/// Whether `text` opens with `prefix` and `least` letters, digits or `joints`
/// after it.
fn opens_with(text: &str, prefix: &str, joints: &str, least: usize) -> bool {
    text.strip_prefix(prefix)
        .and_then(|after| {
            if KEY_KINDED.contains(&prefix) {
                after_a_kind(after)
            } else {
                Some(after)
            }
        })
        .and_then(|after| after.as_bytes().get(..least))
        .is_some_and(|body| {
            body.iter()
                .all(|byte| byte.is_ascii_alphanumeric() || joints.as_bytes().contains(byte))
        })
}

/// What follows the kind and the version of a key that `text` opens with, or
/// nothing where it opens with none.
fn after_a_kind(text: &str) -> Option<&str> {
    let letters = text
        .bytes()
        .take(MOST_KIND)
        .take_while(u8::is_ascii_lowercase)
        .count();
    let version = text.get(letters..).filter(|_| letters >= LEAST_KIND)?;
    let digits = version.get(..VERSION)?;
    digits
        .bytes()
        .all(|digit| digit.is_ascii_digit())
        .then(|| version.strip_prefix(digits))
        .flatten()?
        .strip_prefix('-')
}

/// Whether a run of `length` bytes is long, and holds, of its `pieces`,
///
/// - a piece that is long on its own, and mixes letters with digits or capitals
///   with small letters, or
/// - a capital, a small letter and a digit, in what is no word.
///
/// A digest after the name of its hash, `sha256:…`, is a name.
fn is_drawn<'r>(
    length: usize,
    pieces: impl Iterator<Item = &'r str>,
    after_a_commit_word: bool,
) -> bool {
    if length < KEY_LENGTH {
        return false;
    }
    let mut kinds = Kinds::default();
    let (mut worded, mut keyed) = (false, false);
    let mut before = "";
    for piece in pieces {
        let commit = after_a_commit_word && piece.len() == COMMIT;
        let hashed = (commit || names_a_hash(before)) && is_hexadecimal(piece);
        before = piece;
        if hashed {
            continue;
        }
        let long = piece.len() > MOST_SHORT_CHARS;
        if is_words(piece) {
            worded |= long;
            continue;
        }
        if piece.len() >= KEY_LENGTH {
            return true;
        }
        keyed |= long;
        kinds = kinds.and(Kinds::of(piece));
    }
    kinds.digit && kinds.capital && kinds.small && (keyed || !worded)
}

/// Whether `piece` is the name of a hash, after which its digest stands.
fn names_a_hash(piece: &str) -> bool {
    piece.eq_ignore_ascii_case("md5")
        || piece
            .split_at_checked("sha".len())
            .is_some_and(|(sha, bits)| {
                sha.eq_ignore_ascii_case("sha")
                    && !bits.is_empty()
                    && bits.bytes().all(|bit| bit.is_ascii_digit())
            })
}

/// The runs of `text`, in order, each of ASCII letters and digits alone or of
/// anything else.
pub(super) fn runs(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let kind = rest.chars().next()?.is_ascii_alphanumeric();
        let end = rest
            .find(|character: char| character.is_ascii_alphanumeric() != kind)
            .unwrap_or(rest.len());
        let (run, after) = rest.split_at(end);
        rest = after;
        Some(run)
    })
}

/// Whether `run`, one of [`runs`], is as long as a key and holds both letters
/// and digits. What a strict reading takes for one, whoever wrote it.
pub(super) fn is_a_run(run: &str) -> bool {
    run.len() >= KEY_LENGTH
        && run.bytes().all(|byte| byte.is_ascii_alphanumeric())
        && run.bytes().any(|byte| byte.is_ascii_digit())
        && run.bytes().any(|byte| byte.is_ascii_alphabetic())
}

/// Whether `text` holds a run that [`is_a_run`] takes for a key.
pub(super) fn holds_a_run(text: &str) -> bool {
    runs(text).any(is_a_run)
}

/// Whether `text` is, whole, written as a commit's hash is.
pub(super) fn is_a_commit(text: &str) -> bool {
    text.len() == COMMIT && is_hexadecimal(text)
}

/// Whether `piece` is written as a digest is, in small hexadecimal digits.
fn is_hexadecimal(piece: &str) -> bool {
    piece
        .bytes()
        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Whether `piece` is a number, a word in one case or with a capital first, or
/// words written together, `getUserById2`: those are three letters long on the
/// average at the least, and what is drawn at random changes case sooner.
fn is_words(piece: &str) -> bool {
    let letters = piece.trim_end_matches(|character: char| character.is_ascii_digit());
    let digits = piece.len().saturating_sub(letters.len());
    if letters.is_empty() {
        return true;
    }
    let kinds = Kinds::of(letters);
    if kinds.digit {
        return false;
    }
    let words = segment_words(letters).count();
    let joined =
        kinds.capital && kinds.small && letters.len() >= MOST_SHORT_CHARS.saturating_mul(words);
    joined && digits <= MOST_NUMBER || digits == 0 && words == 1
}

#[cfg(test)]
mod tests {
    use super::{
        JOINTS, KEY_LENGTH, KEY_PREFIXES, KeyPrefix, Kinds, SHORTEST, either, grouped, key,
        key_pattern, literal,
    };

    #[test]
    fn the_prefixes_stand_in_the_order_of_their_bytes_and_none_twice() {
        for (one, two) in KEY_PREFIXES.iter().zip(KEY_PREFIXES.iter().skip(1)) {
            assert!(
                one.prefix < two.prefix,
                "{} before {}",
                one.prefix,
                two.prefix
            );
        }
    }

    #[test]
    fn a_prefix_has_a_run_after_it_but_where_what_follows_is_said() {
        let run = key("acme", "ac_", "_-", 24);
        assert_eq!((run.vendor, run.prefix), ("acme", "ac_"));
        assert_eq!(run.rest(), "[A-Za-z0-9_-]{24,}");
        let digits = run.followed_by("[0-9]{9}");
        assert_eq!(digits.rest(), "[0-9]{9}");
        assert_eq!(
            digits,
            KeyPrefix {
                follows: Some("[0-9]{9}"),
                ..run
            }
        );
    }

    #[test]
    fn the_joints_of_a_prefix_read_as_themselves_in_a_class() {
        for key in KEY_PREFIXES {
            assert!(
                key.joints.chars().all(|joint| JOINTS.contains(&joint)),
                "{}",
                key.prefix
            );
            let dash = key.joints.find('-');
            assert!(
                dash.is_none_or(|at| at + 1 == key.joints.len()),
                "{}",
                key.prefix
            );
        }
    }

    #[test]
    fn a_vendor_s_prefixes_are_read_together_where_they_are_followed_alike() {
        let written = [
            ("aws", r"A(?:KIA|SIA)[A-Z0-9]{16,}"),
            (
                "openai",
                r"sk-[A-Za-z0-9]{32,}|sk-(?:admin-|proj-|svcacct-)[A-Za-z0-9_-]{20,}",
            ),
            ("anthropic", r"sk-ant-[a-z]{2,8}[0-9]{2}-[A-Za-z0-9_-]{20,}"),
            ("matrix", r"(?:m(?:at_|c(?:r_|t_))|syt_)[A-Za-z0-9_]{20,}"),
            (
                "google",
                r"AIza[A-Za-z0-9_-]{30,}|GOCSPX-[A-Za-z0-9_-]{10,}|ya29\.[A-Za-z0-9._-]{10,}",
            ),
            ("npm", r"npm_[A-Za-z0-9]{36,}"),
        ];
        for (vendor, pattern) in written {
            assert_eq!(key_pattern(vendor).as_deref(), Some(pattern), "{vendor}");
        }
        assert_eq!(key_pattern("nobody"), None);
    }

    #[test]
    fn prefixes_are_read_as_one_pattern_whatever_they_open_with() {
        assert_eq!(either(&[]), (String::new(), false));
        assert_eq!(either(&["a.b"]), (r"a\.b".to_owned(), false));
        assert_eq!(either(&["ab", "ac"]), ("a(?:b|c)".to_owned(), false));
        assert_eq!(either(&["a", "ab"]), ("a(?:|b)".to_owned(), false));
        assert_eq!(either(&["ab", "b", "c"]), ("ab|b|c".to_owned(), true));
        assert_eq!(grouped(&["ab", "b"]), "(?:ab|b)");
        assert_eq!(grouped(&["ab"]), "ab");
        assert_eq!(
            literal(r"\.+*?()|[]{}^$a-_"),
            r"\\\.\+\*\?\(\)\|\[\]\{\}\^\$a-_"
        );
    }

    #[test]
    fn a_text_of_one_kind_of_characters_is_not_mixed() {
        for text in ["", "docs-guide", "DOCS", "2026-12", "é"] {
            assert!(!Kinds::of(text).are_mixed(), "{text}");
        }
        for text in ["Docs", "docs2", "DOCS2", "Docs2"] {
            assert!(Kinds::of(text).are_mixed(), "{text}");
        }
    }

    #[test]
    fn no_key_is_shorter_than_the_shortest() {
        let opened = KEY_PREFIXES.iter().map(|key| key.prefix.len() + key.least);
        assert_eq!(opened.chain([KEY_LENGTH]).min(), Some(SHORTEST));
    }
}
