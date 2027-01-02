//! The `IdempotencyKey` each client is written with where its contract has
//! an operation asked with one: a type of its own, as a client names no
//! crate and no package, which a caller makes and hands to the function.
//!
//! No client makes a key by itself. It names one attempt at a change, and a
//! caller that sends the request again is to hand over the same one, which
//! it only can where it has it.

use lunarlight_http::Keyed;

use super::Call;
use crate::operation::Operation;

/// The name of the parameter of a key, as words, which each language cases
/// as it names a variable. No other parameter of the operation is named so,
/// as the contract checked.
pub(crate) const NAME: &str = "idempotency key";

/// Whether any of `calls` is asked with a key.
pub(super) fn any(calls: &[Call<'_>]) -> bool {
    calls.iter().any(|call| call.operation.keyed.is_some())
}

/// What the function of `operation` says of its key, where it is asked with
/// one.
pub(super) fn said(operation: &Operation) -> Option<&'static str> {
    operation.keyed.map(|keyed| match keyed {
        Keyed::Required => {
            "The key names the request, so that it is carried out once: keep it, and hand over the same one to send the request again."
        }
        Keyed::Optional => {
            "A key names the request, so that it is carried out once: keep it, and hand over the same one to send the request again. A request without one is carried out each time it is sent."
        }
    })
}

/// The key in Rust. The standard library draws nothing at random, so its
/// caller does.
pub(super) const RUST: &str = r#"/// The name of one request, by which the service carries it out once however
/// often it is sent. Make one for each request, keep it, and hand over the
/// same one to send that request again; another request has another.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IdempotencyKey(String);

impl IdempotencyKey {
    /// The key `text`, or none where no header carries it as it is: it is at
    /// most 255 printable ASCII characters and spaces, with no space at an
    /// end and no `"` first.
    pub fn new(text: impl Into<String>) -> Option<Self> {
        let text = text.into();
        let carried = !text.is_empty()
            && text.len() <= 255
            && text.bytes().all(|byte| matches!(byte, b' '..=b'~'))
            && !text.starts_with([' ', '"'])
            && !text.ends_with(' ');
        carried.then_some(Self(text))
    }

    /// A key of `bytes`, written as a random UUID. Draw them from a source
    /// nobody can guess, anew for each request, and keep the key for the
    /// retry.
    pub fn from_random(bytes: [u8; 16]) -> Self {
        let drawn = u128::from_be_bytes(bytes) & !(0b1111 << 76) & !(0b11 << 62);
        let mut text = String::with_capacity(36);
        for (at, digit) in format!("{:032x}", drawn | (0b0100 << 76) | (0b10 << 62)).char_indices() {
            if matches!(at, 8 | 12 | 16 | 20) {
                text.push('-');
            }
            text.push(digit);
        }
        Self(text)
    }

    /// The key, as its header writes it.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}"#;

/// The field of a request of a client whose contract asks for a key.
pub(super) const RUST_FIELD: &str = r"    /// The key the request is named by, where the caller gave one, which the
    /// transport sends as `idempotency-key`.
    pub idempotency_key: Option<IdempotencyKey>,";

/// The key in TypeScript.
pub(super) const TYPESCRIPT: &str = r#"/**
 * The name of one request, by which the service carries it out once however
 * often it is sent. Make one for each request, keep it, and hand over the
 * same one to send that request again; another request has another.
 */
export class IdempotencyKey {
  /** The key, as its header writes it. */
  readonly value: string;

  /**
   * The key `value`: at most 255 printable ASCII characters and spaces, with
   * no space at an end and no `"` first.
   *
   * @throws {RangeError} where it is none.
   */
  constructor(value: string) {
    if (value.length > 255 || !/^[!#-~](?:[ -~]*[!-~])?$/u.test(value)) {
      throw new RangeError("the text is no idempotency key");
    }
    this.value = value;
  }

  /** A key drawn at random, a UUID. Keep it for the retry. */
  static random(): IdempotencyKey {
    const bytes = globalThis.crypto.getRandomValues(new Uint8Array(16));
    const digits = Array.from(bytes, (byte, at) => {
      const marked = at === 6 ? (byte & 0x0f) | 0x40 : at === 8 ? (byte & 0x3f) | 0x80 : byte;
      return marked.toString(16).padStart(2, "0");
    }).join("");
    return new IdempotencyKey(digits.replace(/^(.{8})(.{4})(.{4})(.{4})/u, "$1-$2-$3-$4-"));
  }
}"#;

/// `IdempotencyKey.php`, after its namespace.
pub(super) const PHP: &str = r#"/**
 * The name of one request, by which the service carries it out once however
 * often it is sent. Make one for each request, keep it, and hand over the
 * same one to send that request again; another request has another.
 */
final readonly class IdempotencyKey
{
    /**
     * @param string $value The key: at most 255 printable ASCII characters and spaces, with no space at an end and no `"` first.
     * @throws \InvalidArgumentException where it is none.
     */
    public function __construct(public string $value)
    {
        if (strlen($value) > 255 || preg_match('/\A[!#-~](?:[ -~]*[!-~])?\z/', $value) !== 1) {
            throw new \InvalidArgumentException('the text is no idempotency key');
        }
    }

    /** A key drawn at random, a UUID. Keep it for the retry. */
    public static function random(): self
    {
        $bytes = random_bytes(16);
        $bytes[6] = chr((ord($bytes[6]) & 0x0F) | 0x40);
        $bytes[8] = chr((ord($bytes[8]) & 0x3F) | 0x80);

        return new self(vsprintf('%s%s-%s-%s-%s-%s%s%s', str_split(bin2hex($bytes), 4)));
    }
}"#;

/// The key in Python.
pub(super) const PYTHON: &str = r#"@_dataclasses.dataclass(frozen=True)
class IdempotencyKey:
    """The name of one request, by which the service carries it out once
    however often it is sent. Make one for each request, keep it, and hand
    over the same one to send that request again; another request has
    another.

    It is at most 255 printable ASCII characters and spaces, with no space
    at an end and no quote first, and any other text is a ValueError."""

    value: str
    """The key, as its header writes it."""

    def __post_init__(self) -> None:
        carried = (
            0 < len(self.value) <= 255
            and all(" " <= character <= "~" for character in self.value)
            and self.value[0] not in ' "'
            and self.value[-1] != " "
        )
        if not carried:
            raise ValueError("the text is no idempotency key")

    @classmethod
    def random(cls) -> IdempotencyKey:
        """A key drawn at random, a UUID. Keep it for the retry."""
        return cls(str(_uuid.uuid4()))"#;
