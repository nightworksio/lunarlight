//! What tells a key from a name where it stands in a path, by its letters alone.
//!
//! A key is drawn at random, and a name is written by somebody: a title, a slug, a date
//! and a version are made of words and numbers, parted by what parts words. So a text is
//! read piece by piece, and what is a word or a number says nothing of a key.

use super::escaped::parted;
use super::names::segment_words;

/// The shortest run that reads as a key where it stands as a path segment of its own.
///
/// Longer than any word or version a path is built from, and shorter than the keys
/// and passkeys services put there: thirty-two hexadecimal digits is the usual shape.
pub(crate) const KEY_LENGTH: usize = 20;

/// The most characters of a piece that says nothing of what it stands in: `Q4`, `v2`
/// and `3D` are in titles, and a key is cut as short. The words of a name are as long
/// on the average at the least.
pub(crate) const SHORT: usize = 3;

/// The most digits of a number that ends words written together, `getUserById2`.
pub(crate) const MOST_NUMBER: usize = 4;

/// The length of a commit's hash.
pub(crate) const COMMIT: usize = 40;

/// What the keys of a vendor open with, the characters beside letters and digits that
/// may follow, and how many follow at the least: those make a key of it, though they
/// read as words. Fewer are the rest of a name, as in `hf_transfer`.
///
/// Each is as the rule named beside it has it, of gitleaks' `config/gitleaks.toml` at
/// 5f6ec56cfa. Where `lunarlight-redact` takes a shorter one, its length stands here, so
/// that no path shows what a redactor would take out, and a test there asks a row for
/// each prefix it knows.
pub const KEY_PREFIXES: &[(&str, &str, usize)] = &[
    // Google: gitleaks' `gcp-api-key` has 35, the redactor 30.
    ("AIza", "_-", 30),
    // AWS: gitleaks' `aws-access-token`, a key that lasts and one that does not.
    ("AKIA", "", 16),
    ("ASIA", "", 16),
    // Google's client secrets, which the redactor names.
    ("GOCSPX-", "_-", 10),
    // SendGrid: the redactor's, an id of 20, a `.` and a secret of 40; gitleaks'
    // `sendgrid-api-token` has 66.
    ("SG.", "._-", 61),
    // Cloudflare: the redactor's, which names Cloudflare's page of its formats.
    ("cfat_", "_-", 40),
    ("cfk_", "_-", 40),
    ("cfoat_", "._-", 20),
    ("cfut_", "_-", 40),
    // DigitalOcean: gitleaks' `digitalocean-access-token`, `digitalocean-pat` and
    // `digitalocean-refresh-token`.
    ("doo_v1_", "", 64),
    ("dop_v1_", "", 64),
    ("dor_v1_", "", 64),
    // GitHub: gitleaks' `github-pat` and its kin have 36, and `github-fine-grained-pat` 82
    // with a `_`; the redactor takes 20 of each.
    ("gho_", "", 20),
    ("ghp_", "", 20),
    ("ghr_", "", 20),
    ("ghs_", "", 20),
    ("ghu_", "", 20),
    ("github_pat_", "_", 20),
    // GitLab: gitleaks' `gitlab-pat`, and `gitlab-pat-routable` for the `.`.
    ("glpat-", "._-", 20),
    // Hugging Face: gitleaks' `huggingface-access-token`, letters alone.
    ("hf_", "", 34),
    // Linear: the redactor's, and gitleaks' `linear-api-key`.
    ("lin_api_", "", 40),
    ("lin_oauth_", "", 40),
    // npm: gitleaks' `npm-access-token`, and GitHub's changelog of 2021-09-23.
    ("npm_", "", 36),
    // PyPI: gitleaks' `pypi-upload-token`, from the first bytes every token opens with.
    ("pypi-AgEI", "_-", 61),
    // Stripe: gitleaks' `stripe-access-token`.
    ("rk_live_", "", 10),
    ("rk_test_", "", 10),
    // Shopify: gitleaks' `shopify-access-token` and `shopify-shared-secret`, and the
    // redactor's for the others.
    ("shpat_", "", 32),
    ("shpca_", "", 32),
    ("shppa_", "", 32),
    ("shprt_", "", 32),
    ("shpss_", "", 32),
    // OpenAI's older keys, and others' of that form: the redactor's, letters and digits
    // alone.
    ("sk-", "", 32),
    // OpenAI, as `sk-proj-` below.
    ("sk-admin-", "_-", 20),
    // Anthropic: the redactor's, which has its source, 20 after a kind and a version, as
    // `KEY_KINDED` says. gitleaks' `anthropic-api-key` has 95 after `api03-`.
    ("sk-ant-", "_-", 20),
    // OpenAI: gitleaks' `openai-api-key` has 124, the redactor 20.
    ("sk-proj-", "_-", 20),
    // OpenAI, as above.
    ("sk-svcacct-", "_-", 20),
    // Stripe, as above.
    ("sk_live_", "", 10),
    ("sk_test_", "", 10),
    // Standard Webhooks, and Stripe's: base64 of 24 bytes at the least; the redactor takes
    // 10. A `/` in it parts the segment.
    ("whsec_", "+=", 10),
    // Slack: gitleaks' `slack-app-token` and its kin, pieces joined by a `-`; the redactor
    // takes 10.
    ("xapp-", "-", 10),
    ("xoxa-", "-", 10),
    ("xoxb-", "-", 10),
    ("xoxe-", "-", 10),
    ("xoxo-", "-", 10),
    ("xoxp-", "-", 10),
    ("xoxr-", "-", 10),
    ("xoxs-", "-", 10),
    // Google's access tokens, which the redactor names.
    ("ya29.", "._-", 10),
];

/// Those of [`KEY_PREFIXES`] after which a key says its kind and version, two to eight
/// small letters, two digits and a `-`, before what is counted: `api03-`, `admin01-` and
/// `oat01-` are three. Without them, `sk-ant-` opens a slug.
pub const KEY_KINDED: &[&str] = &["sk-ant-"];

/// What parts the pieces of a name or of a key.
pub(crate) const JOINTS: &str = "_:.=+-";

/// The fewest and the most letters of a key's kind, and the digits of its version.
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
    /// The kinds `text`, of ASCII letters and digits, holds.
    fn of(text: &str) -> Self {
        Self {
            digit: text.bytes().any(|byte| byte.is_ascii_digit()),
            capital: text.bytes().any(|byte| byte.is_ascii_uppercase()),
            small: text.bytes().any(|byte| byte.is_ascii_lowercase()),
        }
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
    JOINTS.contains(character)
}

/// Whether `text` reads as a key rather than as a name: it opens a word with what a
/// vendor's keys open with, or a run of ASCII letters and digits in it, with `-`, `_`,
/// `:`, `.`, `=` and `+` between them, is drawn at random, or all its runs together are.
/// Another character, a `!` or an `é`, percent-encoded or not, ends a run, and hides
/// none.
///
/// `after_a_commit_word` is whether forty hexadecimal digits in it are a commit's hash.
pub(super) fn reads_as_key(text: &str, after_a_commit_word: bool) -> bool {
    let text = parted(text);
    let runs: Vec<&str> = text
        .split(|character: char| !character.is_ascii_alphanumeric() && !joins(character))
        .filter(|run| !run.is_empty())
        .collect();
    opens_as_a_key(&text)
        || runs.iter().any(|run| is_drawn(run, after_a_commit_word))
        || is_drawn(&runs.join("_"), after_a_commit_word)
}

/// Whether a word of `text` opens with one of [`KEY_PREFIXES`], and goes on for as long as
/// its keys do.
fn opens_as_a_key(text: &str) -> bool {
    KEY_PREFIXES.iter().any(|&(prefix, joints, least)| {
        text.match_indices(prefix).any(|(at, _)| {
            let (before, from) = text.split_at(at);
            let after = from.strip_prefix(prefix).unwrap_or_default();
            let after = if KEY_KINDED.contains(&prefix) {
                after_a_kind(after).unwrap_or_default()
            } else {
                after
            };
            let body = after.chars().take(least).take_while(|&character| {
                character.is_ascii_alphanumeric() || joints.contains(character)
            });
            !before.ends_with(|character: char| character.is_ascii_alphanumeric())
                && body.count() == least
        })
    })
}

/// What follows the kind and the version of a key that `text` opens with, or nothing
/// where it opens with none.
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

/// Whether `run` is long, and holds
///
/// - a piece that is long on its own, and mixes letters with digits or capitals with
///   small letters, or
/// - a capital, a small letter and a digit, in what is no word.
///
/// A digest after the name of its hash, `sha256:…`, is a name.
fn is_drawn(run: &str, after_a_commit_word: bool) -> bool {
    if run.len() < KEY_LENGTH {
        return false;
    }
    let mut kinds = Kinds::default();
    let (mut worded, mut keyed) = (false, false);
    let mut before = "";
    for piece in run.split(joins) {
        let commit = after_a_commit_word && piece.len() == COMMIT;
        let hashed = commit || names_a_hash(before);
        before = piece;
        if hashed && is_hexadecimal(piece) {
            continue;
        }
        let long = piece.len() > SHORT;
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
    let name = piece.to_ascii_lowercase();
    name == "md5"
        || name
            .strip_prefix("sha")
            .is_some_and(|bits| !bits.is_empty() && bits.bytes().all(|bit| bit.is_ascii_digit()))
}

/// Whether `piece` is written as a digest is, in small hexadecimal digits.
fn is_hexadecimal(piece: &str) -> bool {
    piece
        .bytes()
        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Whether `piece` is a number, a word in one case or with a capital first, or words
/// written together, `getUserById2`: those are three letters long on the average at the
/// least, and what is drawn at random changes case sooner.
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
    let words = segment_words(letters).len();
    let joined = kinds.capital && kinds.small && letters.len() >= SHORT.saturating_mul(words);
    joined && digits <= MOST_NUMBER || digits == 0 && words == 1
}
