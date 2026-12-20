//! Punycode (RFC 3492), which writes a label in any script in the letters,
//! digits and hyphens DNS takes, after `xn--`.
//!
//! Every sum is checked: a stranger's label can name a code point or a
//! place past any integer, and such a label is refused rather than read.
//!
//! Each character read is put in its place among those before it, and each
//! written is looked for among all of them, so either takes time that
//! grows with the square of the label's length. A caller that reads a
//! stranger's label holds it to a length first, as DNS holds a label to 63
//! bytes and [`crate::to_ascii`] to [`crate::MOST_LABEL_CHARACTERS`].

/// The parameters RFC 3492 (section 5) sets for IDNA.
const BASE: u32 = 36;
const T_MIN: u32 = 1;
const T_MAX: u32 = 26;
const SKEW: u32 = 38;
const DAMP: u32 = 700;
const INITIAL_BIAS: u32 = 72;
const INITIAL_N: u32 = 128;

/// The characters `text` writes, or `None` where it writes none: a digit
/// that is no digit, a number past `u32`, a code point that is none or is
/// ASCII, or a number cut short. `text` is what follows `xn--`.
///
/// ```
/// use lunarlight_idna::punycode::decode;
///
/// assert_eq!(decode("bcher-kva"), Some("bücher".chars().collect()));
/// assert_eq!(decode("bcher-kva!"), None);
/// ```
#[must_use]
pub fn decode(text: &str) -> Option<Vec<char>> {
    let (basic, encoded) = match text.rfind('-') {
        Some(at) => (text.get(..at)?, text.get(at.checked_add(1)?..)?),
        None => ("", text),
    };
    let mut output: Vec<char> = basic.chars().collect();
    if !basic.is_ascii() {
        return None;
    }
    let mut n = INITIAL_N;
    let mut i: u32 = 0;
    let mut bias = INITIAL_BIAS;
    let mut digits = encoded.bytes().peekable();
    while digits.peek().is_some() {
        let old = i;
        let mut weight: u32 = 1;
        let mut k = BASE;
        loop {
            let digit = digit_of(digits.next()?)?;
            i = i.checked_add(digit.checked_mul(weight)?)?;
            let threshold = threshold(k, bias);
            if digit < threshold {
                break;
            }
            weight = weight.checked_mul(BASE.checked_sub(threshold)?)?;
            k = k.checked_add(BASE)?;
        }
        let length = u32::try_from(output.len()).ok()?.checked_add(1)?;
        bias = adapt(i.checked_sub(old)?, length, old == 0)?;
        n = n.checked_add(i.checked_div(length)?)?;
        i = i.checked_rem(length)?;
        let character = char::from_u32(n).filter(|character| !character.is_ascii())?;
        output.insert(usize::try_from(i).ok()?, character);
        i = i.checked_add(1)?;
    }
    Some(output)
}

/// `characters` written in Punycode, its ASCII first as it is, or `None`
/// where a count passes `u32`. What is written goes after `xn--`.
///
/// ```
/// use lunarlight_idna::punycode::encode;
///
/// let label: Vec<char> = "bücher".chars().collect();
/// assert_eq!(encode(&label).as_deref(), Some("bcher-kva"));
/// ```
#[must_use]
pub fn encode(characters: &[char]) -> Option<String> {
    let mut output: String = characters.iter().filter(|c| c.is_ascii()).collect();
    let basic = u32::try_from(output.len()).ok()?;
    let total = u32::try_from(characters.len()).ok()?;
    if basic > 0 {
        output.push('-');
    }
    let mut n = INITIAL_N;
    let mut delta: u32 = 0;
    let mut bias = INITIAL_BIAS;
    let mut handled = basic;
    while handled < total {
        let least = characters
            .iter()
            .map(|character| u32::from(*character))
            .filter(|point| *point >= n)
            .min()?;
        delta = delta.checked_add(least.checked_sub(n)?.checked_mul(handled.checked_add(1)?)?)?;
        n = least;
        for character in characters {
            let point = u32::from(*character);
            if point < n {
                delta = delta.checked_add(1)?;
            }
            if point == n {
                let mut q = delta;
                let mut k = BASE;
                loop {
                    let threshold = threshold(k, bias);
                    if q < threshold {
                        break;
                    }
                    let span = BASE.checked_sub(threshold)?;
                    let rest = q.checked_sub(threshold)?;
                    output.push(digit_for(threshold.checked_add(rest.checked_rem(span)?)?)?);
                    q = rest.checked_div(span)?;
                    k = k.checked_add(BASE)?;
                }
                output.push(digit_for(q)?);
                bias = adapt(delta, handled.checked_add(1)?, handled == basic)?;
                delta = 0;
                handled = handled.checked_add(1)?;
            }
        }
        delta = delta.checked_add(1)?;
        n = n.checked_add(1)?;
    }
    Some(output)
}

/// The threshold of the digit at `k`, held between `T_MIN` and `T_MAX`.
const fn threshold(k: u32, bias: u32) -> u32 {
    if k <= bias {
        T_MIN
    } else if k >= bias.saturating_add(T_MAX) {
        T_MAX
    } else {
        k.saturating_sub(bias)
    }
}

/// The bias after a code point is written (RFC 3492, section 6.1).
fn adapt(delta: u32, points: u32, first: bool) -> Option<u32> {
    let mut delta = delta.checked_div(if first { DAMP } else { 2 })?;
    delta = delta.checked_add(delta.checked_div(points)?)?;
    let mut k: u32 = 0;
    let span = BASE.checked_sub(T_MIN)?;
    while delta > span.checked_mul(T_MAX)?.checked_div(2)? {
        delta = delta.checked_div(span)?;
        k = k.checked_add(BASE)?;
    }
    let numerator = span.checked_add(1)?.checked_mul(delta)?;
    k.checked_add(numerator.checked_div(delta.checked_add(SKEW)?)?)
}

/// The value of a digit: `a` to `z` in either case, then `0` to `9`.
fn digit_of(byte: u8) -> Option<u32> {
    match byte {
        b'a'..=b'z' => Some(u32::from(byte.checked_sub(b'a')?)),
        b'A'..=b'Z' => Some(u32::from(byte.checked_sub(b'A')?)),
        b'0'..=b'9' => Some(u32::from(byte.checked_sub(b'0')?).checked_add(26)?),
        _ => None,
    }
}

/// The digit of a value below `BASE`, in lower case.
fn digit_for(value: u32) -> Option<char> {
    let byte = u8::try_from(value).ok()?;
    match byte {
        0..=25 => Some(char::from(b'a'.checked_add(byte)?)),
        26..=35 => Some(char::from(b'0'.checked_add(byte.checked_sub(26)?)?)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 3492's samples (section 7.1), and a label of each kind besides.
    /// The last two meet the edges of a step: in `本日어本c` a digit's value
    /// is its threshold, which takes one more digit, and in
    /// `ab\u{f954}c\u{f954}` the delta the bias is adapted from is the most
    /// that takes no further division.
    const SAMPLES: [(&str, &str); 8] = [
        ("bücher", "bcher-kva"),
        ("ليهمابتكلموشعربي؟", "egbpdaj6bu4bxfgehfvwxn"),
        ("他们为什么不说中文", "ihqwcrb4cv8a8dqg056pqjye"),
        ("Pročprostěnemluvíčesky", "Proprostnemluvesky-uyb24dma41a"),
        ("실례", "9n2bp8q"),
        ("abc", "abc-"),
        ("本日어本c", "c-jn6bs1bba3112j"),
        ("ab\u{f954}c\u{f954}", "abc-c91sb"),
    ];

    #[test]
    fn each_sample_is_written_and_read_back() {
        for (characters, written) in SAMPLES {
            let characters: Vec<char> = characters.chars().collect();
            assert_eq!(encode(&characters).as_deref(), Some(written), "{written}");
            assert_eq!(decode(written), Some(characters), "{written}");
        }
        assert_eq!(decode(""), Some(Vec::new()));
        assert_eq!(encode(&[]).as_deref(), Some(""));
    }

    #[test]
    fn what_writes_no_characters_is_refused() {
        for refused in ["x", "a-!", "bcher-kva!", "ü-kva", "99999999999", "-9"] {
            assert_eq!(decode(refused), None, "{refused}");
        }
        assert_eq!(decode("-a"), Some(vec!['\u{80}']));
        assert_eq!(decode("aa"), Some(vec!['\u{80}', '\u{80}']));
        assert_eq!(digit_for(36), None);
        assert_eq!(digit_for(300), None);
        assert_eq!(digit_of(b'Z'), Some(25));
        assert_eq!(threshold(36, 72), T_MIN);
        assert_eq!(threshold(80, 72), 8);
        assert_eq!(threshold(144, 72), T_MAX);
    }
}
