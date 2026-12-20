//! Reading a field, as RFC 9651, section 4.2, reads one.

use std::collections::HashMap;

use base64::Engine as _;
use base64::alphabet::STANDARD;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};

use super::{
    Bare, Decimal, Dictionary, InnerList, Item, List, Member, Parameters, StructuredError,
    key_byte, key_start, token_byte,
};

/// Base64 as RFC 9651 asks a reader to take it: with or without its `=`
/// padding, and with bits after the last byte that are not zero, since
/// writers differ on both and the bytes are the same.
const LENIENT: GeneralPurpose = GeneralPurpose::new(
    &STANDARD,
    GeneralPurposeConfig::new()
        .with_decode_padding_mode(DecodePaddingMode::Indifferent)
        .with_decode_allow_trailing_bits(true),
);

/// The most digits of an integer.
const INTEGER_DIGITS: usize = 15;
/// The most digits of a decimal before its point.
const WHOLE_DIGITS: usize = 12;
/// The most digits of a decimal after its point.
const FRACTION_DIGITS: usize = 3;

/// The field `text` as a list.
///
/// # Errors
///
/// [`StructuredError::Malformed`] where the text is not a list.
pub fn parse_list(text: &str) -> Result<List, StructuredError> {
    let mut reader = Reader::new(text);
    let mut members = Vec::new();
    while !reader.done() {
        members.push(reader.member()?);
        if reader.list_ends()? {
            break;
        }
    }
    Ok(members)
}

/// The field `text` as a dictionary. A key written again replaces the value
/// it had where it first stood.
///
/// # Errors
///
/// [`StructuredError::Malformed`] where the text is not a dictionary.
pub fn parse_dictionary(text: &str) -> Result<Dictionary, StructuredError> {
    let mut reader = Reader::new(text);
    let mut members: Dictionary = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    while !reader.done() {
        let key = reader.key()?;
        let member = if reader.eat(b'=') {
            reader.member()?
        } else {
            Member::Item(Item {
                bare: Bare::Boolean(true),
                parameters: reader.parameters()?,
            })
        };
        put(&mut members, &mut index, key, member);
        if reader.list_ends()? {
            break;
        }
    }
    Ok(members)
}

/// The field `text` as an item.
///
/// # Errors
///
/// [`StructuredError::Malformed`] where the text is not one item.
pub fn parse_item(text: &str) -> Result<Item, StructuredError> {
    let mut reader = Reader::new(text);
    let item = reader.item()?;
    if reader.done() {
        Ok(item)
    } else {
        Err(reader.malformed())
    }
}

/// `value` under `key` in `members`: in the place of the value it had, or
/// after the rest.
fn put<V>(
    members: &mut Vec<(String, V)>,
    index: &mut HashMap<String, usize>,
    key: String,
    value: V,
) {
    if let Some((_, held)) = index.get(&key).and_then(|at| members.get_mut(*at)) {
        *held = value;
    } else {
        index.insert(key.clone(), members.len());
        members.push((key, value));
    }
}

/// What is left of a field being read, and how long it was.
struct Reader<'t> {
    rest: &'t [u8],
    length: usize,
}

impl<'t> Reader<'t> {
    /// A field's text without the spaces around it, which RFC 9651 reads
    /// past; tabs are not passed over.
    fn new(text: &'t str) -> Self {
        let bytes = text.as_bytes();
        let start = bytes.iter().take_while(|byte| **byte == b' ').count();
        let trimmed = bytes.get(start..).unwrap_or_default();
        let end = trimmed.len().saturating_sub(
            trimmed
                .iter()
                .rev()
                .take_while(|byte| **byte == b' ')
                .count(),
        );
        Self {
            rest: trimmed.get(..end).unwrap_or_default(),
            length: start.saturating_add(end),
        }
    }

    fn malformed(&self) -> StructuredError {
        StructuredError::Malformed {
            at: self.length.saturating_sub(self.rest.len()),
        }
    }

    const fn done(&self) -> bool {
        self.rest.is_empty()
    }

    fn peek(&self) -> Option<u8> {
        self.rest.first().copied()
    }

    fn advance(&mut self, count: usize) {
        self.rest = self.rest.get(count..).unwrap_or_default();
    }

    fn eat(&mut self, byte: u8) -> bool {
        let found = self.peek() == Some(byte);
        if found {
            self.advance(1);
        }
        found
    }

    /// The next byte, taken.
    fn take(&mut self) -> Result<u8, StructuredError> {
        let byte = self.peek().ok_or_else(|| self.malformed())?;
        self.advance(1);
        Ok(byte)
    }

    fn take_while(&mut self, keep: impl Fn(u8) -> bool) -> &'t [u8] {
        let length = self.rest.iter().take_while(|byte| keep(**byte)).count();
        let (taken, rest) = self.rest.split_at(length);
        self.rest = rest;
        taken
    }

    /// Past spaces and tabs.
    fn whitespace(&mut self) {
        self.take_while(|byte| byte == b' ' || byte == b'\t');
    }

    /// Past the comma between two members of a list or a dictionary, with
    /// the space around it. Whether the text ended instead; a comma with
    /// nothing after it is refused.
    fn list_ends(&mut self) -> Result<bool, StructuredError> {
        self.whitespace();
        if self.done() {
            return Ok(true);
        }
        if !self.eat(b',') {
            return Err(self.malformed());
        }
        self.whitespace();
        if self.done() {
            return Err(self.malformed());
        }
        Ok(false)
    }

    /// An item or an inner list.
    fn member(&mut self) -> Result<Member, StructuredError> {
        if self.eat(b'(') {
            self.inner_list().map(Member::InnerList)
        } else {
            self.item().map(Member::Item)
        }
    }

    /// An inner list, after its `(`.
    fn inner_list(&mut self) -> Result<InnerList, StructuredError> {
        let mut items = Vec::new();
        loop {
            self.take_while(|byte| byte == b' ');
            if self.eat(b')') {
                return Ok(InnerList {
                    items,
                    parameters: self.parameters()?,
                });
            }
            items.push(self.item()?);
            if !matches!(self.peek(), Some(b' ' | b')')) {
                return Err(self.malformed());
            }
        }
    }

    fn item(&mut self) -> Result<Item, StructuredError> {
        Ok(Item {
            bare: self.bare()?,
            parameters: self.parameters()?,
        })
    }

    /// Parameters, each after a `;`. A key written again replaces the value
    /// it had where it first stood.
    fn parameters(&mut self) -> Result<Parameters, StructuredError> {
        let mut parameters: Parameters = Vec::new();
        let mut index: HashMap<String, usize> = HashMap::new();
        while self.eat(b';') {
            self.take_while(|byte| byte == b' ');
            let key = self.key()?;
            let value = if self.eat(b'=') {
                self.bare()?
            } else {
                Bare::Boolean(true)
            };
            put(&mut parameters, &mut index, key, value);
        }
        Ok(parameters)
    }

    fn key(&mut self) -> Result<String, StructuredError> {
        if !self.peek().is_some_and(key_start) {
            return Err(self.malformed());
        }
        let key = self.take_while(key_byte);
        Ok(String::from_utf8_lossy(key).into_owned())
    }

    fn bare(&mut self) -> Result<Bare, StructuredError> {
        match self.peek() {
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(b'"') => self.string().map(Bare::String),
            Some(b'*' | b'A'..=b'Z' | b'a'..=b'z') => Ok(self.token()),
            Some(b':') => self.bytes(),
            Some(b'?') => self.boolean(),
            Some(b'@') => self.date(),
            Some(b'%') => self.display_string(),
            _ => Err(self.malformed()),
        }
    }

    /// An integer or a decimal.
    fn number(&mut self) -> Result<Bare, StructuredError> {
        let negative = self.eat(b'-');
        if !self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            return Err(self.malformed());
        }
        let whole = self.take_while(|byte| byte.is_ascii_digit());
        let fraction = if self.eat(b'.') {
            if whole.len() > WHOLE_DIGITS {
                return Err(self.malformed());
            }
            Some(self.take_while(|byte| byte.is_ascii_digit()))
        } else {
            None
        };
        let digits = |bytes: &[u8]| {
            bytes.iter().fold(0_i64, |sum, digit| {
                sum.saturating_mul(10)
                    .saturating_add(i64::from(digit.saturating_sub(b'0')))
            })
        };
        let sign: i64 = if negative { -1 } else { 1 };
        match fraction {
            None if whole.len() <= INTEGER_DIGITS => {
                Ok(Bare::Integer(sign.saturating_mul(digits(whole))))
            }
            Some(fraction) if !fraction.is_empty() && fraction.len() <= FRACTION_DIGITS => {
                let missing =
                    u32::try_from(FRACTION_DIGITS.saturating_sub(fraction.len())).unwrap_or(0);
                let thousandths = digits(whole)
                    .saturating_mul(1000)
                    .saturating_add(digits(fraction).saturating_mul(10_i64.pow(missing)));
                // Twelve digits and three hold no more than a decimal does,
                // so the refusal is there for the type and is made as cheaply.
                Decimal::from_thousandths(sign.saturating_mul(thousandths))
                    .map(Bare::Decimal)
                    .ok_or(self.malformed())
            }
            _ => Err(self.malformed()),
        }
    }

    /// A string, from its opening quote.
    fn string(&mut self) -> Result<String, StructuredError> {
        self.advance(1);
        let mut text = String::new();
        loop {
            match self.take()? {
                b'"' => return Ok(text),
                b'\\' => match self.take()? {
                    escaped @ (b'"' | b'\\') => text.push(char::from(escaped)),
                    _ => return Err(self.malformed()),
                },
                byte @ b' '..=b'~' => text.push(char::from(byte)),
                _ => return Err(self.malformed()),
            }
        }
    }

    /// A token, whose first byte is a letter or `*`.
    fn token(&mut self) -> Bare {
        let length = 1_usize.saturating_add(
            self.rest
                .iter()
                .skip(1)
                .take_while(|byte| token_byte(**byte))
                .count(),
        );
        let (token, rest) = self
            .rest
            .split_at_checked(length)
            .unwrap_or((self.rest, &[]));
        self.rest = rest;
        Bare::Token(String::from_utf8_lossy(token).into_owned())
    }

    /// A byte sequence, from its opening colon.
    fn bytes(&mut self) -> Result<Bare, StructuredError> {
        self.advance(1);
        let written = self
            .take_while(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'='));
        if !self.eat(b':') {
            return Err(self.malformed());
        }
        LENIENT
            .decode(written)
            .map(Bare::Bytes)
            .map_err(|_| self.malformed())
    }

    fn boolean(&mut self) -> Result<Bare, StructuredError> {
        self.advance(1);
        match self.take()? {
            b'0' => Ok(Bare::Boolean(false)),
            b'1' => Ok(Bare::Boolean(true)),
            _ => Err(self.malformed()),
        }
    }

    /// A date, from its `@`: an integer, and never a decimal.
    fn date(&mut self) -> Result<Bare, StructuredError> {
        self.advance(1);
        match self.number()? {
            Bare::Integer(seconds) => Ok(Bare::Date(seconds)),
            _ => Err(self.malformed()),
        }
    }

    /// A display string, from its `%`: printable ASCII, and each other
    /// byte of its UTF-8 as `%` and two lower-case hex digits.
    fn display_string(&mut self) -> Result<Bare, StructuredError> {
        self.advance(1);
        if !self.eat(b'"') {
            return Err(self.malformed());
        }
        let mut bytes = Vec::new();
        loop {
            match self.take()? {
                b'"' => {
                    return String::from_utf8(bytes)
                        .map(Bare::DisplayString)
                        .map_err(|_| self.malformed());
                }
                b'%' => {
                    let high = self.take().ok().and_then(lower_hex);
                    let low = self.take().ok().and_then(lower_hex);
                    let (Some(high), Some(low)) = (high, low) else {
                        return Err(self.malformed());
                    };
                    // The high digit shifted has its low four bits
                    // clear, so adding the low one joins the two.
                    bytes.push((high << 4).wrapping_add(low));
                }
                byte @ b' '..=b'~' => bytes.push(byte),
                _ => return Err(self.malformed()),
            }
        }
    }
}

/// The value of a lower-case hex digit. RFC 9651 refuses upper case, so a
/// display string has one spelling.
const fn lower_hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte.saturating_sub(b'0')),
        b'a'..=b'f' => Some(byte.saturating_sub(b'a').saturating_add(10)),
        _ => None,
    }
}
