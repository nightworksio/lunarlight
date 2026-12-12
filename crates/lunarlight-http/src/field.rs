//! The pieces RFC 9110 builds a field's grammar from (section 5.6): space,
//! tokens and quoted strings, read the same way for every field that is
//! made of them.

/// What is left of a field being read.
pub(crate) struct Reading<'t>(pub(crate) &'t str);

impl Reading<'_> {
    /// Past any spaces and tabs.
    pub(crate) fn space(&mut self) {
        self.0 = self.0.trim_start_matches([' ', '\t']);
    }

    /// Past `c`, where it is next.
    pub(crate) fn eat(&mut self, c: char) -> bool {
        self.0.strip_prefix(c).map(|rest| self.0 = rest).is_some()
    }

    /// Whether nothing is left.
    pub(crate) const fn done(&self) -> bool {
        self.0.is_empty()
    }

    /// The token next, where one is (section 5.6.2).
    pub(crate) fn token(&mut self) -> Option<&str> {
        let length = self.0.find(|c: char| !tchar(c)).unwrap_or(self.0.len());
        let (token, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        Some(token).filter(|token| !token.is_empty())
    }

    /// The rest of a quoted string, after its opening quote, with each
    /// escaped character taken as itself (section 5.6.4). Nothing where it
    /// is not closed, or holds a control character other than a tab: what
    /// is not whole is not read.
    pub(crate) fn quoted(&mut self) -> Option<String> {
        let mut value = String::new();
        let mut chars = self.0.chars();
        while let Some(c) = chars.next() {
            let c = match c {
                '"' => {
                    self.0 = chars.as_str();
                    return Some(value);
                }
                '\\' => chars.next()?,
                c => c,
            };
            if c.is_control() && c != '\t' {
                return None;
            }
            value.push(c);
        }
        None
    }
}

/// The value of the parameter `name` among `parameters`, each a name and
/// its value, whatever the case of the name, as the first that names it
/// holds it: a parameter's name carries no case in any field that has them.
pub(crate) fn parameter<'p, V>(parameters: &'p [(String, V)], name: &str) -> Option<&'p V> {
    parameters
        .iter()
        .find(|(held, _)| held.eq_ignore_ascii_case(name))
        .map(|(_, value)| value)
}

/// Whether `text` is a token (RFC 9110, section 5.6.2), whole: one character
/// at least, each a letter, a digit or one of ``!#$%&'*+-.^_`|~``. It is what
/// a method, a field name, a scheme, a parameter's name and a cookie's name
/// are, so whatever writes one checks it here.
#[must_use]
pub fn is_token(text: &str) -> bool {
    !text.is_empty() && text.chars().all(tchar)
}

/// The first byte of `value` at which a header cannot carry it as it is
/// written, or nothing where it can: a byte that is not printable ASCII or
/// a space, or a space at either end. A control character would end the
/// header early and start another, a byte past ASCII is read differently
/// by each stack, and a space at an end is trimmed by some and kept by
/// others, so whatever this crate writes into a header as it was given is
/// held to this.
pub(crate) fn unwritten(value: &str) -> Option<usize> {
    outside(value, |byte| byte.is_ascii_graphic(), |byte| byte == b' ')
}

/// The first byte of `value` that `anywhere` does not take, and that
/// `inner` does not take away from either end: the one rule of a header's
/// value, received or written, and of a credential written into one, which
/// differ in whether a byte past ASCII is taken, and a tab between the
/// rest.
pub(crate) fn outside(
    value: &str,
    anywhere: impl Fn(u8) -> bool,
    inner: impl Fn(u8) -> bool,
) -> Option<usize> {
    let last = value.len().saturating_sub(1);
    value
        .bytes()
        .enumerate()
        .find(|&(at, byte)| {
            let edge = at == 0 || at == last;
            !(anywhere(byte) || (inner(byte) && !edge))
        })
        .map(|(at, _)| at)
}

/// Whether `c` may stand in a token.
pub(crate) fn tchar(c: char) -> bool {
    c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c)
}
