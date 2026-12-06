//! One way to read the tokens of a source.

use std::borrow::Cow;

/// What a bracket weighs, at about sixty bytes of stack for each one.
const BRACKET: usize = 32;
/// What an operator or a word weighs that an expression follows.
const STEP: usize = 12;

/// What the tokens are in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Inside {
    /// The source itself, or brackets that end with this byte.
    Code(u8),
    /// The parentheses of an `if`, which an expression may follow.
    Condition,
    /// The type arguments of an element.
    Types,
    /// A template literal.
    Template,
    /// A regular expression, and the brackets in one.
    Pattern,
    Set,
    /// A comment up to the end of the line.
    Comment,
    /// `<a b="c">`.
    Opening,
    /// `</a>`.
    Closing,
    /// What is between the two.
    Element,
}

/// What the last token was.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Last {
    /// Something an expression must follow.
    Start,
    /// Something an expression or an operator may follow.
    Either,
    /// The end of an expression.
    Operand,
    /// A name, which no other name follows on the same line.
    Name,
    /// A block.
    Block,
    /// A semicolon.
    End,
    /// The dot before a property.
    Dot,
    /// The `@` of a decorator.
    At,
    /// A word of [`CONDITIONS`].
    Condition,
    /// A comment between the tags of an element. The parser takes what is after
    /// it for code up to the next tag or expression.
    Comment,
    /// The slash of `<a />`, and the `=` of `<a b=`.
    Slash,
    Equals,
}

/// One pair of brackets.
#[derive(Clone)]
struct Frame {
    inside: Inside,
    /// What everything around these brackets weighs.
    outer: usize,
    /// What the expression that is being read weighs.
    expression: usize,
    /// What the statement around it weighs: the `if` and `else` before it.
    statement: usize,
    /// The angle brackets that are open, which may hold commas.
    angles: usize,
    /// What the expression weighed before the last of those.
    held: usize,
    /// Whether the last token may be in the name of a namespace, where each
    /// part is one in another.
    namespace: bool,
}

impl Frame {
    fn weight(&self) -> usize {
        (self
            .outer
            .saturating_add(self.expression)
            .saturating_add(self.statement))
        .saturating_add(self.angles.saturating_mul(BRACKET))
    }
}

/// One way to read the tokens of a source.
#[derive(Clone)]
pub(super) struct Reading<'source> {
    text: &'source str,
    source: &'source [u8],
    jsx: bool,
    types: bool,
    at: usize,
    /// What is open here, and what is around that.
    frame: Frame,
    around: Vec<Frame>,
    last: Last,
    /// Whether a line began since the last token.
    line: bool,
}

impl<'source> Reading<'source> {
    pub(super) fn new(text: &'source str, jsx: bool, types: bool) -> Self {
        let frame = Frame {
            inside: Inside::Code(0),
            outer: 0,
            expression: 0,
            statement: 0,
            angles: 0,
            held: 0,
            namespace: false,
        };
        let mut reading = Self {
            text,
            source: text.as_bytes(),
            jsx,
            types,
            at: 0,
            frame,
            around: Vec::new(),
            last: Last::Start,
            line: true,
        };
        if text.starts_with("#!") {
            reading.open(Inside::Comment);
        }
        reading
    }

    /// The byte the next token starts at.
    pub(super) fn at(&self) -> usize {
        self.at
    }

    /// What is open here weighs.
    pub(super) fn weight(&self) -> usize {
        self.frame.weight()
    }

    /// Whether `other` goes on as this one does. It then counts here for what
    /// it weighs.
    pub(super) fn meets(&mut self, other: &Self) -> bool {
        let same = self.at == other.at
            && self.last == other.last
            && self.line == other.line
            && self.frame.inside == other.frame.inside
            && self.around.len() == other.around.len()
            && (self.around.iter())
                .zip(&other.around)
                .all(|(one, other)| one.inside == other.inside);
        if same {
            let frames = self.around.iter_mut().zip(&other.around);
            for (one, other) in frames.chain([(&mut self.frame, &other.frame)]) {
                one.outer = one.outer.max(other.outer);
                one.expression = one.expression.max(other.expression);
                one.statement = one.statement.max(other.statement);
                one.angles = one.angles.max(other.angles);
                one.held = one.held.max(other.held);
                one.namespace |= other.namespace;
            }
        }
        same
    }

    /// Reads one token. Another way to read it is added to `others`. Answers
    /// whether the source goes on, which it does not where the parser stops.
    pub(super) fn step(&mut self, others: &mut Vec<Self>) -> bool {
        let Some(byte) = self.source.get(self.at).copied() else {
            return false;
        };
        self.at = self.at.saturating_add(1);
        match self.frame.inside {
            Inside::Template => self.template(byte),
            Inside::Pattern | Inside::Set => return self.pattern(byte),
            Inside::Comment => {
                self.at = self.at.saturating_sub(1);
                self.past_line();
                self.close(Inside::Comment);
                self.last = match self.frame.inside {
                    Inside::Element => Last::Comment,
                    _ => Last::Either,
                };
            }
            Inside::Element if self.last != Last::Comment => return self.element(byte),
            inside => {
                if self.blank(byte) {
                    return true;
                }
                if byte == b'/' && self.comment() {
                    return self.at <= self.source.len();
                }
                return match inside {
                    Inside::Element => self.element(byte),
                    Inside::Opening | Inside::Closing => self.tag(byte),
                    _ => {
                        let alive = self.code(byte, others);
                        self.line = false;
                        alive
                    }
                };
            }
        }
        true
    }

    /// Reads past a blank character that starts with `byte`.
    fn blank(&mut self, byte: u8) -> bool {
        let Some(character) = self.character(self.at.saturating_sub(1)) else {
            return false;
        };
        let blank = !byte.is_ascii_graphic() && is_blank(character);
        if blank {
            self.at = self
                .at
                .saturating_add(character.len_utf8().saturating_sub(1));
            self.line |= matches!(character, '\n' | '\r' | '\u{2028}' | '\u{2029}');
        }
        blank
    }

    fn character(&self, at: usize) -> Option<char> {
        self.text.get(at..)?.chars().next()
    }

    /// The bytes from the next token on.
    fn rest(&self) -> &'source [u8] {
        self.source.get(self.at..).unwrap_or_default()
    }

    fn next(&self) -> Option<u8> {
        self.rest().first().copied()
    }

    /// How many bytes there are until `ends` says so, or until the source does.
    fn until(&self, ends: impl Fn(u8) -> bool) -> usize {
        let rest = self.rest();
        let place = rest.iter().position(|byte| ends(*byte));
        place.unwrap_or(rest.len())
    }

    /// Goes to the end of the line.
    fn past_line(&mut self) {
        loop {
            self.at = self
                .at
                .saturating_add(self.until(|byte| matches!(byte, b'\n' | b'\r' | 0xe2)));
            // Two characters that are not ASCII end a line too.
            match self.rest() {
                [0xe2, after @ ..] if !matches!(after, [0x80, 0xa8 | 0xa9, ..]) => {
                    self.at = self.at.saturating_add(1);
                }
                _ => return,
            }
        }
    }

    /// Opens brackets.
    fn open(&mut self, inside: Inside) {
        let frame = Frame {
            inside,
            outer: self.frame.weight().saturating_add(BRACKET),
            expression: 0,
            statement: 0,
            angles: 0,
            held: 0,
            namespace: false,
        };
        self.around.push(std::mem::replace(&mut self.frame, frame));
        self.last = Last::Start;
    }

    /// Closes brackets, if they are the ones that are open.
    fn close(&mut self, inside: Inside) -> bool {
        match self.around.pop() {
            Some(frame) if self.frame.inside == inside => {
                self.frame = frame;
                true
            }
            _ => false,
        }
    }

    /// Reads past a comment, where the slash before it starts one.
    fn comment(&mut self) -> bool {
        match self.next() {
            Some(b'/') => self.past_line(),
            Some(b'*') => {
                self.at = self.at.saturating_add(1);
                let rest = self.rest();
                let length = rest.windows(2).position(|end| end == b"*/");
                let comment = rest.get(..length.unwrap_or(rest.len())).unwrap_or_default();
                // What is not ASCII may end a line too.
                let ends = |byte: &u8| matches!(byte, b'\n' | b'\r' | 0x80..);
                self.line |= comment.iter().any(ends);
                self.at = self.at.saturating_add(comment.len().saturating_add(2));
            }
            _ => return false,
        }
        true
    }
}

/// Reading the tokens, by what they are in.
impl<'source> Reading<'source> {
    /// Reads a token of code.
    fn code(&mut self, byte: u8, others: &mut Vec<Self>) -> bool {
        let last = self.last;
        // Whether an expression may start here, and whether an operator may
        // stand here.
        let begins = self.line || !matches!(last, Last::Operand | Last::Name);
        let operator = !matches!(last, Last::Start | Last::Dot);
        let namespace = std::mem::take(&mut self.frame.namespace);
        match byte {
            b'\'' | b'"' => return self.string(byte),
            b'`' => {
                self.open(Inside::Template);
            }
            b'(' if last == Last::Condition => self.open(Inside::Condition),
            b'(' => self.open(Inside::Code(b')')),
            b'[' => self.open(Inside::Code(b']')),
            b'{' => self.open(Inside::Code(b'}')),
            b')' if self.frame.inside == Inside::Condition => {
                self.last = Last::Either;
                return self.close(Inside::Condition);
            }
            b')' | b']' => {
                self.last = Last::Operand;
                return self.close(Inside::Code(byte));
            }
            b'}' => {
                self.last = Last::Block;
                return self.close(Inside::Code(byte));
            }
            b'/' if begins => {
                let mut pattern = self.clone();
                pattern.open(Inside::Pattern);
                if !operator {
                    *self = pattern;
                    return true;
                }
                others.push(pattern);
                self.last = Last::Start;
            }
            b'<' => return self.angle(begins, operator, others),
            b'>' if self.frame.angles > 0 => {
                self.frame.angles = self.frame.angles.saturating_sub(1);
                self.last = Last::Either;
            }
            b'>' if self.frame.inside == Inside::Types => return self.close(Inside::Types),
            b'>' => self.last = Last::Either,
            b'+' | b'-' | b'!' | b'=' | b'*' | b'?' | b':' | b'~' => {
                self.operator(byte, operator, others);
            }
            b',' => {
                // It may be between the angle brackets.
                let held = self.frame.angles > 0;
                self.frame.expression = if held { self.frame.held } else { 0 };
                self.last = Last::Start;
            }
            b';' => {
                self.frame.expression = 0;
                self.frame.angles = 0;
                self.last = Last::End;
            }
            b'.' if self.rest().starts_with(b"..") => {
                self.at = self.at.saturating_add(2);
                self.last = Last::Start;
            }
            b'.' | b'#' => {
                if namespace {
                    self.follows(1);
                }
                self.frame.namespace = namespace;
                self.last = Last::Dot;
            }
            b'@' => self.last = Last::At,
            byte if part(byte) => {
                self.frame.namespace = namespace;
                return self.word();
            }
            _ => self.last = Last::Start,
        }
        true
    }

    /// Reads an operator, or the start of one. `after` says whether it may stand
    /// after an expression.
    fn operator(&mut self, byte: u8, after: bool, others: &mut Vec<Self>) {
        match byte {
            b'-' if self.line && self.rest().starts_with(b"->") => {
                let mut comment = self.clone();
                comment.open(Inside::Comment);
                others.push(comment);
                self.last = Last::Either;
                self.at = self.at.saturating_add(1);
            }
            b'+' | b'-' => {
                let ends = matches!(self.last, Last::Operand | Last::Name);
                let twice = self.next() == Some(byte);
                self.at = self.at.saturating_add(usize::from(twice));
                self.frame.expression =
                    self.frame
                        .expression
                        .saturating_add(if ends { 0 } else { STEP });
                self.last = if twice && after {
                    Last::Either
                } else {
                    Last::Start
                };
            }
            b'!' | b'=' if self.next() == Some(b'=') => {
                self.at = self.at.saturating_add(self.until(|byte| byte != b'='));
                self.last = Last::Start;
            }
            // After an expression, it says that there is something.
            b'!' if after => {
                if self.line || !matches!(self.last, Last::Operand | Last::Name) {
                    self.frame.expression = self.frame.expression.saturating_add(STEP);
                    self.last = Last::Either;
                } else {
                    self.last = Last::Operand;
                }
            }
            b'=' if self.next() == Some(b'>') => {
                self.at = self.at.saturating_add(1);
                self.follows(2);
            }
            b'*' if self.next() == Some(b'*') => {
                self.at = self.at.saturating_add(1);
                self.follows(1);
            }
            b'?' if self.next() == Some(b'?') => {
                self.at = self.at.saturating_add(1);
                self.last = Last::Start;
            }
            b'?' if self.next() == Some(b'.') => self.last = Last::Start,
            b'!' | b'=' | b'?' | b':' | b'~' => self.follows(1),
            _ => self.last = Last::Start,
        }
    }

    /// Notes an operator or a word that an expression follows.
    fn follows(&mut self, steps: usize) {
        self.frame.expression = self
            .frame
            .expression
            .saturating_add(steps.saturating_mul(STEP));
        self.last = Last::Start;
    }

    /// Reads a string literal, which ends on the line it starts on.
    fn string(&mut self, quote: u8) -> bool {
        loop {
            self.at = self.at.saturating_add(
                self.until(|byte| byte == quote || matches!(byte, b'\\' | b'\n' | b'\r')),
            );
            self.at = self.at.saturating_add(1);
            match self.source.get(self.at.saturating_sub(1)) {
                Some(b'\\') => {
                    self.at = self.at.saturating_add(
                        (usize::from(self.rest().starts_with(b"\r\n"))).saturating_add(1),
                    );
                }
                Some(end) => {
                    self.last = Last::Operand;
                    return *end == quote;
                }
                None => return false,
            }
        }
    }

    /// Reads a word, or a number.
    fn word(&mut self) -> bool {
        self.at = self.at.saturating_sub(1);
        let word = self.name();
        let word = word.as_bytes();
        let last = std::mem::replace(&mut self.last, Last::Operand);
        if last == Last::Dot {
            return true;
        }
        // `1.` is a number, and what is after it is no property.
        let number = word.first().is_some_and(u8::is_ascii_digit);
        if number && self.next() == Some(b'.') && decimal(word) {
            self.at = self.at.saturating_add(1);
            self.name();
        }
        self.frame.namespace |= matches!(word, b"module" | b"namespace");
        let word = Word::of(word);
        let after = match last {
            Last::Block | Last::End => true,
            Last::Operand | Last::Name => self.line,
            _ => false,
        };
        if word.begins || after && !word.goes_on {
            self.frame.expression = 0;
            self.frame.statement = 0;
            self.frame.angles = 0;
        }
        self.frame.expression = self.frame.expression.saturating_add(word.expression);
        self.frame.statement = self.frame.statement.saturating_add(word.statement);
        self.last = match last {
            Last::At => Last::Either,
            // The `for` of `for await (`.
            Last::Condition if word.last == Last::Either => Last::Condition,
            _ => word.last,
        };
        self.line || last != Last::Name || word.last != Last::Name
    }

    /// Reads a word or a number, and answers it without escapes.
    fn name(&mut self) -> Cow<'source, str> {
        let start = self.at;
        self.at = self
            .at
            .saturating_add(self.until(|byte| !part(byte) || matches!(byte, b'\\' | 0x80..)));
        let mut name = Cow::Borrowed(self.text.get(start..self.at).unwrap_or_default());
        if !matches!(self.next(), Some(b'\\' | 0x80..)) {
            return name;
        }
        while let Some(next) = self.character(self.at) {
            if next == '\\' {
                self.at = self.at.saturating_add(1);
                name.to_mut().extend(self.escape());
            } else if matches!(next, '$' | '_')
                || next.is_alphanumeric()
                || !next.is_ascii() && !is_blank(next)
            {
                self.at = self.at.saturating_add(next.len_utf8());
                name.to_mut().push(next);
            } else {
                break;
            }
        }
        name
    }

    /// Reads an escape in a name, and answers what it writes. The parser goes
    /// on after one that is wrong, from where it finds out.
    fn escape(&mut self) -> Option<char> {
        let first = self.character(self.at)?;
        self.at = self.at.saturating_add(first.len_utf8());
        if first != 'u' {
            return None;
        }
        let braces = self.next() == Some(b'{');
        self.at = self.at.saturating_add(usize::from(braces));
        let digits = self.until(|byte| !byte.is_ascii_hexdigit());
        let digits = if braces { digits } else { digits.min(4) };
        let end = self.at.saturating_add(digits);
        let code = u32::from_str_radix(self.text.get(self.at..end)?, 16).ok();
        let code = code.filter(|code| *code <= 0x10_ffff)?;
        self.at = end;
        if braces {
            if self.next() != Some(b'}') {
                return None;
            }
            self.at = self.at.saturating_add(1);
        }
        char::from_u32(code)
    }

    /// Reads a `<`.
    fn angle(&mut self, begins: bool, operator: bool, others: &mut Vec<Self>) -> bool {
        if self.rest().starts_with(b"!--") {
            let mut comment = self.clone();
            comment.open(Inside::Comment);
            others.push(comment);
        }
        if operator && self.next() == Some(b'<') {
            let mut shift = self.clone();
            shift.at = shift.at.saturating_add(1);
            shift.last = Last::Start;
            if !self.types {
                *self = shift;
                return true;
            }
            others.push(shift);
        }
        let element = self.jsx && begins;
        if element {
            let mut element = self.clone();
            element.open(Inside::Opening);
            element.line = false;
            // After a word such as `else`, it may be in a type that the parser
            // gets over.
            let before = self
                .source
                .get(..self.at.saturating_sub(1))
                .unwrap_or_default();
            let word = before.trim_ascii_end().last().copied().is_some_and(part);
            if !(operator || self.types && (word || self.parameters())) {
                *self = element;
                return true;
            }
            others.push(element);
        }
        if self.types {
            // `<A>b` says what type an expression has.
            self.frame.expression =
                self.frame
                    .expression
                    .saturating_add(if begins { STEP } else { 0 });
            self.frame.angles = self.frame.angles.saturating_add(1);
            self.frame.held = self.frame.expression;
        }
        self.last = Last::Start;
        operator || self.types
    }

    /// Whether type parameters may start here, where an element may too. The
    /// parser asks for a sign of them: `<T,`, `<T extends`, `<T =` or `<T>(`.
    fn parameters(&self) -> bool {
        let mut rest = self.rest();
        loop {
            rest = rest.trim_ascii_start();
            let end = rest.iter().position(|byte| !part(*byte));
            let (word, after) = rest.split_at(end.unwrap_or(rest.len()));
            if word.iter().any(|byte| matches!(byte, b'\\' | 0x80..)) {
                return true;
            }
            match after.trim_ascii_start() {
                [b'>', after @ ..] => return matches!(after.trim_ascii_start(), [b'(' | b'/', ..]),
                // A comment may hide the sign, and so may an escape.
                [b',' | b'=' | b'/', ..] => return true,
                after if after.starts_with(b"extends") => return true,
                after if matches!(word, b"const" | b"in" | b"out") => rest = after,
                _ => return false,
            }
        }
    }

    /// Reads text of a template literal.
    fn template(&mut self, byte: u8) {
        match byte {
            b'`' => {
                self.close(Inside::Template);
                self.last = Last::Operand;
            }
            b'$' if self.next() == Some(b'{') => {
                self.at = self.at.saturating_add(1);
                self.open(Inside::Code(b'}'));
            }
            b'\\' => self.at = self.at.saturating_add(1),
            _ => {
                self.at = self
                    .at
                    .saturating_add(self.until(|byte| matches!(byte, b'`' | b'$' | b'\\')));
            }
        }
    }

    /// Reads a part of a regular expression, which ends on the line it starts
    /// on.
    fn pattern(&mut self, byte: u8) -> bool {
        match byte {
            b'\\' => self.at = self.at.saturating_add(1),
            b'[' => self.frame.inside = Inside::Set,
            b']' => self.frame.inside = Inside::Pattern,
            b'/' if self.frame.inside == Inside::Pattern => {
                self.at = self.at.saturating_add(self.until(|byte| !part(byte)));
                self.close(Inside::Pattern);
                self.last = Last::Operand;
                self.line = false;
            }
            byte if byte == b'\n' || byte == b'\r' => return false,
            _ => {}
        }
        true
    }

    /// Reads what is between the tags of an element.
    fn element(&mut self, byte: u8) -> bool {
        let rest = self.rest();
        let comment = match byte {
            b'<' => rest.starts_with(b"!--"),
            b'-' => self.last == Last::Comment && rest.starts_with(b"->"),
            _ => false,
        };
        self.last = Last::Start;
        match byte {
            _ if comment => self.open(Inside::Comment),
            b'<' => self.open(Inside::Opening),
            b'{' => self.open(Inside::Code(b'}')),
            b'}' | b'>' => return false,
            _ => {
                self.at = self
                    .at
                    .saturating_add(self.until(|byte| matches!(byte, b'<' | b'{' | b'}' | b'>')));
            }
        }
        true
    }

    /// Reads a token of a tag.
    fn tag(&mut self, byte: u8) -> bool {
        let last = std::mem::replace(&mut self.last, Last::Either);
        match byte {
            b'>' if self.frame.inside == Inside::Closing => {
                self.close(Inside::Closing);
                self.close(Inside::Element);
                self.last = Last::Either;
                self.line = false;
            }
            b'>' if last == Last::Slash => {
                self.close(Inside::Opening);
                self.last = Last::Either;
                self.line = false;
            }
            b'>' => self.frame.inside = Inside::Element,
            b'/' if last == Last::Start => self.frame.inside = Inside::Closing,
            b'/' => self.last = Last::Slash,
            b'=' => self.last = Last::Equals,
            b'"' | b'\'' => {
                self.at = self
                    .at
                    .saturating_add(self.until(|end| end == byte).saturating_add(1));
                return last == Last::Equals && self.at <= self.source.len();
            }
            b'{' => self.open(Inside::Code(b'}')),
            b'<' if last == Last::Equals => self.open(Inside::Opening),
            b'<' => {
                self.open(Inside::Types);
                return self.types;
            }
            b'.' | b':' | b'-' | b'$' | b'_' | b'\\' | 0x80.. => {}
            byte => return byte.is_ascii_alphanumeric(),
        }
        true
    }
}

/// Whether `byte` may be in a word, a number, or the flags of a pattern.
fn part(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'$' | b'_' | b'\\' | 0x80..)
}

/// Whether the parser reads past `character` between two tokens.
fn is_blank(character: char) -> bool {
    character.is_whitespace() || matches!(character, '\u{200b}' | '\u{feff}')
}

/// Whether a dot right after `number` is in it. One that starts with a zero is
/// decimal only where its digits say so.
fn decimal(number: &[u8]) -> bool {
    let digits = number.iter().all(|byte| matches!(byte, b'0'..=b'9' | b'_'));
    digits
        && (!number.starts_with(b"0")
            || number == b"0"
            || number.iter().any(|byte| matches!(byte, b'8' | b'9')))
}

/// What a word means to the parser.
struct Word {
    /// What may follow it.
    last: Last,
    /// Whether nothing before it goes on.
    begins: bool,
    /// Whether it goes on with what is before it, where another word at the
    /// start of a line begins a new statement.
    goes_on: bool,
    /// What it weighs, where an expression or a type is inside it, and where a
    /// statement is.
    expression: usize,
    statement: usize,
}

impl Word {
    fn of(word: &[u8]) -> Self {
        let last = match word {
            b"any"
            | b"bigint"
            | b"boolean"
            | b"constructor"
            | b"false"
            | b"never"
            | b"null"
            | b"number"
            | b"object"
            | b"require"
            | b"string"
            | b"super"
            | b"symbol"
            | b"this"
            | b"true"
            | b"undefined"
            | b"unknown"
            | [b'0'..=b'9', ..] => Last::Operand,
            b"for" | b"if" | b"while" | b"with" => Last::Condition,
            b"case" | b"default" | b"delete" | b"do" | b"else" | b"extends" | b"in"
            | b"instanceof" | b"new" | b"return" | b"throw" | b"typeof" | b"void" => Last::Start,
            b"abstract" | b"accessor" | b"as" | b"assert" | b"asserts" | b"async" | b"await"
            | b"break" | b"catch" | b"class" | b"const" | b"continue" | b"debugger"
            | b"declare" | b"defer" | b"enum" | b"export" | b"finally" | b"from" | b"function"
            | b"get" | b"global" | b"implements" | b"import" | b"infer" | b"interface"
            | b"intrinsic" | b"is" | b"keyof" | b"let" | b"meta" | b"module" | b"namespace"
            | b"of" | b"out" | b"override" | b"package" | b"private" | b"protected" | b"public"
            | b"readonly" | b"satisfies" | b"set" | b"source" | b"static" | b"switch"
            | b"target" | b"try" | b"type" | b"unique" | b"using" | b"var" | b"yield" => {
                Last::Either
            }
            _ => Last::Name,
        };
        let prefix = matches!(
            word,
            b"function"
                | b"await"
                | b"class"
                | b"delete"
                | b"extends"
                | b"keyof"
                | b"new"
                | b"readonly"
                | b"typeof"
                | b"void"
                | b"yield"
        );
        let statement = last == Last::Condition || matches!(word, b"do" | b"else");
        Self {
            last,
            begins: matches!(word, b"case" | b"default"),
            goes_on: matches!(
                word,
                b"as"
                    | b"else"
                    | b"extends"
                    | b"implements"
                    | b"in"
                    | b"instanceof"
                    | b"is"
                    | b"of"
                    | b"satisfies"
            ),
            expression: if prefix { STEP } else { 0 },
            statement: if statement { STEP } else { 0 },
        }
    }
}
