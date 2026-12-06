//! Reading a caller's pattern, and writing it out as one that means the same
//! to every engine.
//!
//! What is read is what the Rust, PCRE and JavaScript engines read alike: no
//! flags, no look-around, and classes that are ASCII. Anything else is refused
//! rather than read as something near it, because each engine reads it its own
//! way: `\<` is a word's start in Rust and a `<` elsewhere, `\v` is one byte in
//! Rust and five in PCRE. What is written out names every byte, so that no
//! engine is left a sign to read its own way, and a character of several bytes
//! is one thing a count applies to.
//!
//! A pattern is also refused for what it would cost: groups more than
//! [`DEEPEST`] deep, and more than [`MOST`] steps once its counts are written
//! out, which is how an engine that follows every way at once holds it.

/// The most steps a pattern may make once its counts are written out. It
/// keeps each engine quick, as `(?:a{1000}){1000}` is a million, and the
/// compiled pattern within the 64 KiB PCRE holds, where a class of bytes is 33.
const MOST: usize = 1_800;

/// The deepest that groups go.
const DEEPEST: usize = 100;

/// `source` written so that every engine reads it alike, or why it cannot be
/// read.
pub(crate) fn written(source: &str) -> Result<String, String> {
    let mut reader = Reader {
        source,
        at: 0,
        depth: 0,
        grouped: false,
    };
    let read = reader.alternatives()?;
    if reader.at < source.len() {
        return reader.refuse("unopened group");
    }
    // The step that is a match, after all the others.
    if read.steps.saturating_add(1) > MOST {
        return reader.refuse("it is too long");
    }
    Ok(read.text)
}

/// A part of a pattern, as it is written out, and the steps it makes.
struct Part {
    text: String,
    steps: usize,
}

impl Part {
    /// A part that reads one byte of `bytes`.
    fn one(bytes: &Bytes) -> Self {
        Self {
            text: bytes.written(),
            steps: 1,
        }
    }
}

/// What one place of a pattern stands for: a byte, or a class of them. A
/// class is a table of every byte, so it is kept apart, and a byte is small.
enum Character {
    Byte(u8),
    Class(Box<Bytes>),
}

/// A set of bytes.
#[derive(Clone, Copy)]
struct Bytes([bool; 256]);

impl Bytes {
    fn like(like: impl Fn(u8) -> bool) -> Self {
        let mut members = [false; 256];
        for (byte, member) in (0..=u8::MAX).zip(&mut members) {
            *member = like(byte);
        }
        Self(members)
    }

    fn none() -> Self {
        Self([false; 256])
    }

    fn only(byte: u8) -> Self {
        Self::like(|other| other == byte)
    }

    fn add(&mut self, other: &Self) {
        for (member, also) in self.0.iter_mut().zip(other.0) {
            *member |= also;
        }
    }

    fn inverted(&self) -> Self {
        Self(self.0.map(|member| !member))
    }

    /// A class of its runs, each byte written as `\xHH`. A set of one byte is
    /// written in a class as well, which leaves it one thing to repeat.
    fn written(&self) -> String {
        let mut runs: Vec<(u8, u8)> = Vec::new();
        for (byte, member) in (0..=u8::MAX).zip(self.0) {
            match runs.last_mut() {
                _ if !member => {}
                Some((_, last)) if u16::from(*last) + 1 == u16::from(byte) => *last = byte,
                _ => runs.push((byte, byte)),
            }
        }
        if runs.is_empty() {
            // A class of no byte, which every engine reads as one.
            return r"[^\x00-\xFF]".to_owned();
        }
        let mut text = String::from("[");
        for (first, last) in runs {
            text.push_str(&hex(first));
            if last != first {
                text.push('-');
                text.push_str(&hex(last));
            }
        }
        text.push(']');
        text
    }
}

fn hex(byte: u8) -> String {
    format!(r"\x{byte:02X}")
}

/// The value of a hexadecimal digit.
fn digit(byte: u8) -> Option<u8> {
    char::from(byte)
        .to_digit(16)
        .and_then(|digit| u8::try_from(digit).ok())
}

/// What a backslash makes a sign: the ASCII signs, and no letter or digit.
fn is_sign(byte: u8) -> bool {
    matches!(byte, b'!'..=b'/' | b':'..=b'@' | b'['..=b'`' | b'{'..=b'~')
}

/// The escapes of a class, in their ASCII sense.
fn class(letter: u8) -> Option<Bytes> {
    match letter {
        b'd' => Some(Bytes::like(|byte| byte.is_ascii_digit())),
        b'w' => Some(Bytes::like(|byte| {
            byte.is_ascii_alphanumeric() || byte == b'_'
        })),
        b's' => Some(Bytes::like(|byte| matches!(byte, b'\t'..=b'\r' | b' '))),
        _ => None,
    }
}

/// The escapes of one byte that every engine reads alike.
fn control(letter: u8) -> Option<u8> {
    match letter {
        b't' => Some(b'\t'),
        b'n' => Some(b'\n'),
        b'v' => Some(0x0B),
        b'f' => Some(0x0C),
        b'r' => Some(b'\r'),
        _ => None,
    }
}

struct Reader<'s> {
    source: &'s str,
    at: usize,
    depth: usize,
    /// Whether the group that captures has been read: only the first does.
    grouped: bool,
}

impl Reader<'_> {
    fn refuse<T>(&self, reason: &str) -> Result<T, String> {
        Err(format!("{reason} at {}", self.at))
    }

    fn rest(&self) -> &[u8] {
        self.source.as_bytes().get(self.at..).unwrap_or_default()
    }

    /// Whether `text` is next, and then past it.
    fn eat(&mut self, text: &str) -> bool {
        let found = self.rest().starts_with(text.as_bytes());
        if found {
            self.at = self.at.saturating_add(text.len());
        }
        found
    }

    fn alternatives(&mut self) -> Result<Part, String> {
        let mut texts = Vec::new();
        let mut steps: usize = 0;
        loop {
            let sequence = self.sequence()?;
            // Each alternative is a way to go, and the step that chooses it.
            steps = steps.saturating_add(sequence.steps).saturating_add(1);
            texts.push(sequence.text);
            if !self.eat("|") {
                break;
            }
        }
        Ok(Part {
            text: texts.join("|"),
            steps,
        })
    }

    fn sequence(&mut self) -> Result<Part, String> {
        let mut text = String::new();
        let mut steps: usize = 0;
        while let Some(&next) = self
            .rest()
            .first()
            .filter(|next| !matches!(next, b'|' | b')'))
        {
            let part = if matches!(next, b'^' | b'$') {
                // Only Rust lets an anchor be repeated, so no count may follow one.
                self.at = self.at.saturating_add(1);
                Part {
                    text: char::from(next).to_string(),
                    steps: 1,
                }
            } else {
                let single = self.single()?;
                self.repeated(single)?
            };
            text.push_str(&part.text);
            steps = steps.saturating_add(part.steps);
        }
        Ok(Part { text, steps })
    }

    fn single(&mut self) -> Result<Part, String> {
        if self.eat("(") {
            return self.group();
        }
        if self.eat("[") {
            return Ok(Part::one(&self.set()?));
        }
        if self.eat(".") {
            return Ok(Part::one(&Bytes::like(|byte| byte != b'\n')));
        }
        if self
            .rest()
            .first()
            .is_some_and(|next| matches!(next, b'*' | b'+' | b'?' | b'{'))
        {
            return self.refuse("there is nothing to repeat");
        }
        // Outside of a class, a character that is several bytes is all of them.
        let wide: String = self
            .source
            .get(self.at..)
            .unwrap_or_default()
            .chars()
            .take(1)
            .filter(|character| !character.is_ascii())
            .collect();
        if !wide.is_empty() {
            self.at = self.at.saturating_add(wide.len());
            let bytes: String = wide.bytes().map(hex).collect();
            return Ok(Part {
                text: format!("(?:{bytes})"),
                steps: wide.len(),
            });
        }
        Ok(Part::one(&match self.character()? {
            Character::Byte(byte) => Bytes::only(byte),
            Character::Class(bytes) => *bytes,
        }))
    }

    fn group(&mut self) -> Result<Part, String> {
        let captures = !self.eat("?:") && !self.grouped;
        self.grouped |= captures;
        self.depth = self.depth.saturating_add(1);
        if self.depth > DEEPEST {
            return self.refuse("it is too deep");
        }
        let inner = self.alternatives()?;
        self.depth = self.depth.saturating_sub(1);
        if !self.eat(")") {
            return self.refuse("unclosed group");
        }
        Ok(if captures {
            Part {
                text: format!("({})", inner.text),
                // The steps that open and close it.
                steps: inner.steps.saturating_add(2),
            }
        } else {
            Part {
                text: format!("(?:{})", inner.text),
                steps: inner.steps,
            }
        })
    }

    /// `part` with the count that follows it, if one does.
    fn repeated(&mut self, part: Part) -> Result<Part, String> {
        let (least, most, written) = if self.eat("*") {
            (0, None, "*".to_owned())
        } else if self.eat("+") {
            (1, None, "+".to_owned())
        } else if self.eat("?") {
            (0, Some(1), "?".to_owned())
        } else if let Some((least, most)) = self.counted()? {
            let written = match most {
                Some(most) if most == least => format!("{{{least}}}"),
                Some(most) => format!("{{{least},{most}}}"),
                None => format!("{{{least},}}"),
            };
            (least, most, written)
        } else {
            return Ok(part);
        };
        let lazy = if self.eat("?") { "?" } else { "" };
        // As an engine that follows every way at once holds it: each copy that
        // has to be there is the part and a step, each that may be is the part
        // and two, and where there is no most, one copy loops.
        let required = least.saturating_mul(part.steps.saturating_add(1));
        let optional = match most {
            Some(most) => most
                .saturating_sub(least)
                .saturating_mul(part.steps.saturating_add(2)),
            None => part.steps.saturating_add(1),
        };
        Ok(Part {
            text: format!("{}{written}{lazy}", part.text),
            // A part counted no times is still held, by PCRE, so it costs what
            // it is once.
            steps: required.saturating_add(optional).max(part.steps),
        })
    }

    /// The least and the most of a count in braces, where one is next. What
    /// is not one is left, to be refused as a brace with nothing to repeat.
    fn counted(&mut self) -> Result<Option<(usize, Option<usize>)>, String> {
        let start = self.at;
        if !self.eat("{") {
            return Ok(None);
        }
        let least = self.number();
        let comma = self.eat(",");
        let most = self.number();
        if least.is_none() || !self.eat("}") {
            self.at = start;
            return Ok(None);
        }
        let least = least.unwrap_or_default();
        let most = if comma { most } else { Some(least) };
        if most.is_some_and(|most| most < least) {
            return self.refuse("the most is fewer than the least");
        }
        Ok(Some((least, most)))
    }

    /// The number written next, or nothing where no digit is next. A number
    /// above [`MOST`] is read as that, which is too many steps whatever it
    /// counts.
    fn number(&mut self) -> Option<usize> {
        let digits = self
            .rest()
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        let number = self
            .rest()
            .iter()
            .take(digits)
            .fold(0, |number: usize, byte| {
                number
                    .saturating_mul(10)
                    .saturating_add(usize::from(byte.saturating_sub(b'0')))
                    .min(MOST)
            });
        self.at = self.at.saturating_add(digits);
        (digits > 0).then_some(number)
    }

    /// The bytes between brackets.
    fn set(&mut self) -> Result<Bytes, String> {
        let inverted = self.eat("^");
        let mut bytes = Bytes::none();
        loop {
            // A bracket and a doubled sign within a class are an operation to
            // some engines.
            if self.rest().is_empty()
                || ["[", "]", "&&", "--", "~~"]
                    .iter()
                    .any(|sign| self.eat(sign))
            {
                return self
                    .refuse("a class that is empty, unclosed or read differently elsewhere");
            }
            self.range(&mut bytes)?;
            if self.eat("]") {
                break;
            }
        }
        Ok(if inverted { bytes.inverted() } else { bytes })
    }

    /// Adds the range or the character next to `bytes`.
    fn range(&mut self, bytes: &mut Bytes) -> Result<(), String> {
        let first = match self.character()? {
            Character::Class(class) => {
                bytes.add(&class);
                return Ok(());
            }
            Character::Byte(first) => first,
        };
        // A dash before the closing bracket is a dash.
        if !self.rest().starts_with(b"-") || self.rest().starts_with(b"-]") {
            bytes.add(&Bytes::only(first));
            return Ok(());
        }
        self.at = self.at.saturating_add(1);
        match self.character()? {
            Character::Byte(last) if last >= first => {
                bytes.add(&Bytes::like(|byte| (first..=last).contains(&byte)));
                Ok(())
            }
            _ => self.refuse("a range that goes nowhere"),
        }
    }

    /// The byte that is written next, or the class of bytes.
    fn character(&mut self) -> Result<Character, String> {
        let rest = self.rest();
        let escaped = rest.strip_prefix(b"\\");
        let found = match escaped {
            Some([b'x', high, low, ..]) => digit(*high).zip(digit(*low)).map(|(high, low)| {
                (
                    Character::Byte(high.saturating_mul(16).saturating_add(low)),
                    4,
                )
            }),
            Some([letter, ..]) => class(*letter)
                .map(|bytes| Character::Class(Box::new(bytes)))
                .or_else(|| control(*letter).map(Character::Byte))
                .or_else(|| is_sign(*letter).then_some(Character::Byte(*letter)))
                .map(|character| (character, 2)),
            Some([]) => None,
            None => rest
                .first()
                .filter(|plain| plain.is_ascii())
                .map(|plain| (Character::Byte(*plain), 1)),
        };
        let Some((character, length)) = found else {
            return self.refuse(if escaped.is_some() {
                "an escape that is not known"
            } else {
                "a character that is not ASCII"
            });
        };
        self.at = self.at.saturating_add(length);
        Ok(character)
    }
}

#[cfg(test)]
mod tests;
