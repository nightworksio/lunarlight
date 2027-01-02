//! How deep a source may nest.
//!
//! The parser calls itself once for each statement and each expression
//! inside another, and its own bound lets it take about a megabyte of stack,
//! which is all a wasm module has. So the tokens are weighed first, in a
//! loop, and what nests too deep never reaches the parser.
//!
//! Levels are not brackets alone: each cast of `(int) (int) $a` is one, and
//! each `if` of `if ($a) if ($b) c();`. What is open is followed the way the
//! parser follows it, by how tight each operator binds, so a long row of
//! `$a . $b . $c` is no deeper than a short one. Where a source is wrong,
//! what is open is counted for longer, and never for less long, than the
//! parser holds it. What has a body between braces counts as open from its
//! word on until its head is known to come to its `{`, so a right one counts
//! for no longer than the parser holds it.
//!
//! One thing a right source may hold is counted for longer: a word such as
//! `match` or `function` that is a name, as that of an argument, where a
//! closure is before it in its statement, or more than `MOST_STATEMENT`
//! bytes.

mod asked;
mod head;
#[cfg(test)]
mod tests;

use std::ops::Range;

use php_lexer::lexer::interpolation_end;
use php_lexer::{Lexer, TokenKind};

use self::asked::Around;
use self::head::{Head, Read, Start};

/// How much may be open at once. By the parser's own figure it takes about two
/// kilobytes of stack for each, so this is a quarter of a megabyte, and what
/// is left is for the reading of its tree: `tests/stack.rs` reads the deepest
/// sources on a megabyte. Code that people write stays below twenty.
pub(super) const MOST_BRACKETS: usize = 128;
/// What code inside a string weighs, besides what is open in it. The parser
/// reads such a string once more for each string around it, so this bounds
/// the work as well.
const INSERTED: usize = 8;
/// How many bytes of a statement or an attribute the parser is asked to read
/// again to tell whether a word in it is a name. It reads them for each such
/// word, so this bounds the work.
const MOST_STATEMENT: usize = 1_024;

/// How tight an operator before its operand binds. All of them are taken to
/// bind as `!` does, the loosest of them.
const TIGHT: u8 = 41;
/// How tight a word binds that takes a whole expression: `throw`, `print`.
const LOOSE: u8 = 0;
/// How tight `?` binds to what is before it, and what is after its `:`.
const CHOICE: (u8, u8) = (10, 11);

/// The words that are a cast between parentheses, and how tight each binds.
const CASTS: [(&str, u8); 13] = [
    ("array", TIGHT),
    ("binary", TIGHT),
    ("bool", TIGHT),
    ("boolean", TIGHT),
    ("double", TIGHT),
    ("float", TIGHT),
    ("int", TIGHT),
    ("integer", TIGHT),
    ("object", TIGHT),
    ("real", TIGHT),
    ("string", TIGHT),
    ("unset", TIGHT),
    ("void", LOOSE),
];

/// Something that is open.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    /// A bracket, and what is before it.
    Bracket(TokenKind, Before),
    /// The statements of a control structure written without braces, up to
    /// this token: `if ($a): … endif`.
    Block(TokenKind),
    /// The statement a control structure is given, and whether an `else` may
    /// come after it.
    Body(bool),
    /// The operand of an operator that binds this tight.
    Operand(u8),
    /// What is between `?` and `:`.
    Choice,
    /// What is before the `=>` of an arrow function or a `yield`.
    Arrow,
    /// What is before the body of a function.
    Function,
}

/// What is before a bracket, where that says what comes after it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Before {
    Nothing,
    /// The word of a control structure.
    Control(TokenKind),
    /// An arrow or a `$`, so the braces hold a name.
    Name,
    /// The head of a class and its like, so the braces hold members.
    Members,
    /// The head of a `match`, so the braces hold no statements.
    Arms,
}

/// What the last token was.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Last {
    /// Something that an operand follows.
    Start,
    /// An operator before its operand, of those the parser reads a row of in
    /// a loop.
    Unary,
    /// The `(` of an expression, which may be a cast.
    Opened,
    /// The word of a cast that binds this tight.
    Cast(u8),
    /// The word of a control structure.
    Control(TokenKind),
    /// What a control structure has between its parentheses.
    Head(TokenKind),
    /// An arrow or a `$` that a name follows.
    Member,
    /// The end of an operand.
    Operand,
    /// The end of a statement or a block.
    Ended,
}

/// What is open where the tokens of a source have been read up to.
pub(super) struct Depth<'source> {
    source: &'source str,
    /// What everything around this source weighs.
    outer: usize,
    open: Vec<Open>,
    last: Last,
    /// The head that goes on, of what has a body between braces.
    head: Option<Head>,
    /// The heads that hold what is not told apart, whose `{` may come. Each
    /// counts as open at its place until then.
    unknown: Vec<Start>,
    /// The byte after the last `;`, `{` or `}`, where a statement may begin.
    statement: usize,
    /// The byte the last attribute begins at.
    attribute: usize,
    /// What the next `{` holds, where a head came to it.
    holds: Before,
    /// The last token.
    before: TokenKind,
    /// Whether a statement may begin with the next token.
    starts: bool,
    /// Whether one may after the attribute that is open.
    attributed: bool,
    /// Whether the last token was the `function` of a method, which the
    /// parser reads a body of only where there is a `{`.
    method: bool,
}

impl<'source> Depth<'source> {
    /// Where `source` is read from `start` on, inside what weighs `outer`.
    pub(super) const fn new(source: &'source str, start: usize, outer: usize) -> Self {
        Self {
            source,
            outer,
            open: Vec::new(),
            last: Last::Ended,
            head: None,
            unknown: Vec::new(),
            statement: start,
            attribute: start,
            holds: Before::Nothing,
            before: TokenKind::Semicolon,
            // The code in a string is an expression.
            starts: outer == 0,
            attributed: false,
            method: false,
        }
    }

    /// Goes past a token, which is at `bytes` of the source. Answers whether
    /// it is read without nesting too deep.
    pub(super) fn take(&mut self, kind: TokenKind, bytes: Range<usize>) -> bool {
        let written = self.source.get(bytes.clone()).unwrap_or_default();
        self.go_on(kind, written, bytes.start);
        if self.last == Last::Ended && !follows(kind) {
            self.statement();
            self.last = Last::Start;
        }
        let named =
            (self.last == Last::Member || self.method) && written.starts_with(char::is_alphabetic);
        if named {
            self.last = Last::Operand;
            self.method = false;
        } else {
            let (begins, within) = (self.begins(), self.open.last().copied());
            self.go_past(kind, written);
            self.begin(kind, bytes.start, begins, within);
        }
        self.starts = !named && self.starts_after(kind, written);
        match kind {
            // A `use` goes on between its braces.
            TokenKind::LeftBrace if self.before == TokenKind::Backslash => {}
            TokenKind::Semicolon
            | TokenKind::LeftBrace
            | TokenKind::RightBrace
            | TokenKind::OpenTag => self.statement = bytes.end,
            TokenKind::HashBracket => self.attribute = bytes.start,
            _ => {}
        }
        self.before = kind;
        self.weight() <= MOST_BRACKETS && self.inserted(kind, written)
    }

    /// Goes past a token in what is open.
    fn go_past(&mut self, kind: TokenKind, written: &str) {
        match kind {
            TokenKind::LeftParen
            | TokenKind::LeftBracket
            | TokenKind::LeftBrace
            | TokenKind::HashBracket => self.opened(kind),
            TokenKind::RightParen | TokenKind::RightBracket | TokenKind::RightBrace => {
                self.closed(kind);
            }
            TokenKind::Comma => {
                self.expression();
                self.last = Last::Start;
            }
            TokenKind::Semicolon | TokenKind::CloseTag => {
                self.expression();
                self.last = Last::Ended;
            }
            // An `else` after these is of no `if` whose body was before them.
            TokenKind::InlineHtml | TokenKind::OpenTag => {
                self.statement();
                self.last = Last::Ended;
            }
            TokenKind::Colon => self.colon(),
            TokenKind::FatArrow => self.arrow(),
            TokenKind::Arrow | TokenKind::NullsafeArrow | TokenKind::DoubleColon => {
                self.last = Last::Member;
            }
            kind => self.word(kind, written),
        }
    }

    /// Goes past a token, which is at `at`, in the head that goes on. Where
    /// that is not known to be right, its body is open from here on, as if
    /// its `{` had been where the head began.
    fn go_on(&mut self, kind: TokenKind, written: &str, at: usize) {
        let Some(mut head) = self.head.take() else {
            self.settle(kind, at);
            return;
        };
        // The name of an argument, as in `#[A(class: B::class)]`. A class
        // holds nothing open but by its methods, whose braces are counted.
        let argument = kind == TokenKind::Colon
            && self.before == TokenKind::Class
            && self.last == Last::Start
            && matches!(
                self.open.last(),
                Some(Open::Bracket(TokenKind::LeftParen, _))
            );
        if argument {
            return;
        }
        match head.take(kind, written) {
            Read::On => self.head = Some(head),
            Read::Body(holds) => self.holds = holds,
            Read::Done => self.settle(kind, at),
            Read::Unknown => {
                let function = head.start.word == TokenKind::Function;
                if self.is_name(kind, written, at, function) {
                    return;
                }
                let place = head.start.place.min(self.open.len());
                let body = Open::Bracket(TokenKind::LeftBrace, Before::Nothing);
                self.open.insert(place, body);
                self.unknown.push(Start {
                    place,
                    ..head.start
                });
                self.settle(kind, at);
            }
        }
    }

    /// Asks the parser of the last head that is not known, where the token at
    /// `at` may be its `{`. Where the head is right, its body is open from
    /// that on, and not from the head.
    fn settle(&mut self, kind: TokenKind, at: usize) {
        let Some(start) = self.unknown.last().copied() else {
            return;
        };
        let mut inside = self.open.iter().skip(start.place).skip(1);
        if inside.any(|open| matches!(open, Open::Bracket(..) | Open::Block(_))) {
            return;
        }
        let plain = kind == TokenKind::Colon
            && start.word == TokenKind::Switch
            && self.last == Last::Head(TokenKind::Switch);
        if plain || kind == TokenKind::LeftBrace {
            self.unknown.pop();
            let head = self.source.get(start.at..at).unwrap_or_default();
            if asked::head(start, head, plain) {
                self.open.remove(start.place);
                if !plain {
                    self.holds = start.holds();
                }
            }
        } else if matches!(kind, TokenKind::Semicolon | TokenKind::CloseTag) {
            self.unknown.pop();
        }
    }

    /// Whether the last word, which begins a head elsewhere, is a name: that
    /// of an argument, the first part of one, or where a `function` is, that
    /// of an import. The parser is asked to read what is before the token at
    /// `at`, with what is open closed again.
    fn is_name(&self, kind: TokenKind, written: &str, at: usize, function: bool) -> bool {
        let after = match kind {
            TokenKind::Colon => ": 1",
            TokenKind::Backslash => "\\a",
            TokenKind::Comma | TokenKind::RightBrace | TokenKind::As if function => "",
            TokenKind::Identifier if function => written,
            _ => return false,
        };
        let (mut from, mut around) = (self.statement, Around::Statement);
        let mut ends = String::new();
        for open in self.open.iter().rev() {
            match open {
                Open::Choice => ends.push_str(" : 1"),
                Open::Bracket(TokenKind::LeftParen, _) => ends.push(')'),
                Open::Bracket(TokenKind::LeftBracket, _) => ends.push(']'),
                Open::Bracket(TokenKind::HashBracket, _) => {
                    ends.push(']');
                    (from, around) = (self.attribute, Around::Attribute);
                    break;
                }
                Open::Bracket(_, before) => {
                    if function && self.imports() {
                        ends.push('}');
                    } else if *before == Before::Arms {
                        around = Around::Arms;
                    }
                    break;
                }
                _ => {}
            }
        }
        if at.saturating_sub(from) > MOST_STATEMENT {
            return false;
        }
        let code = self.source.get(from..at).unwrap_or_default();
        let code = format!("{code}{after}{ends}");
        asked::name(&code, around, kind == TokenKind::Backslash)
    }

    /// Whether the last statement begins with `use`.
    fn imports(&self) -> bool {
        let mut lexer = Lexer::new_at(self.source, self.statement);
        loop {
            let token = lexer.next_token();
            if !token.kind.is_comment() {
                return token.kind == TokenKind::Use;
            }
        }
    }

    /// Begins the head of what has a body between braces, where `kind` is its
    /// word, at `at`. It `begins` a statement or not, `within` what was open
    /// last.
    fn begin(&mut self, kind: TokenKind, at: usize, begins: bool, within: Option<Open>) {
        let member = matches!(within, Some(Open::Bracket(_, Before::Members)));
        self.method = match kind {
            TokenKind::Function => member,
            TokenKind::Ampersand => self.method,
            _ => false,
        };
        // A method is read a body of only where it has a `{`. Any other word
        // among members is a name, and so is the one after a `\` and after
        // `use function`.
        let named = member
            || self.before == TokenKind::Backslash
            || (self.before == TokenKind::Use && kind == TokenKind::Function);
        if self.head.is_some() || named {
            return;
        }
        // These two are open themselves, inside their body.
        let opened = matches!(kind, TokenKind::Function | TokenKind::Switch);
        self.head = Head::of(Start {
            word: kind,
            at,
            place: self.open.len().saturating_sub(usize::from(opened)),
            declares: begins,
        });
    }

    /// Whether a statement begins with the next token, where statements are.
    fn begins(&self) -> bool {
        self.starts
            && matches!(
                self.open.last(),
                None | Some(
                    Open::Bracket(TokenKind::LeftBrace, Before::Nothing)
                        | Open::Block(_)
                        | Open::Body(_)
                )
            )
    }

    /// Whether a statement may begin after a token.
    fn starts_after(&mut self, kind: TokenKind, written: &str) -> bool {
        match kind {
            TokenKind::Semicolon
            | TokenKind::Colon
            | TokenKind::LeftBrace
            | TokenKind::RightBrace
            | TokenKind::RightParen
            | TokenKind::Else
            | TokenKind::Do
            | TokenKind::CloseTag
            | TokenKind::InlineHtml
            // The parser passes over these where no member is.
            | TokenKind::Public
            | TokenKind::Protected
            | TokenKind::Private => true,
            TokenKind::OpenTag => written != "<?=",
            TokenKind::Abstract | TokenKind::Final | TokenKind::Readonly => self.starts,
            // It passes over this after another one of them as well. Alone, it
            // begins an expression.
            TokenKind::Static => {
                self.starts
                    && matches!(
                        self.before,
                        TokenKind::Public
                            | TokenKind::Protected
                            | TokenKind::Private
                            | TokenKind::Abstract
                            | TokenKind::Final
                    )
            }
            TokenKind::HashBracket => {
                self.attributed = self.starts;
                false
            }
            // Only the end of an attribute is before an operand.
            TokenKind::RightBracket => self.last == Last::Start && self.attributed,
            _ => false,
        }
    }

    /// What is open weighs.
    fn weight(&self) -> usize {
        self.outer.saturating_add(self.open.len())
    }

    /// Goes past a keyword, an operator or an operand.
    fn word(&mut self, kind: TokenKind, written: &str) {
        if let Some(end) = ends(kind) {
            self.control(kind, end);
        } else if kind == TokenKind::Else {
            self.last = Last::Start;
            if !self.otherwise(TokenKind::EndIf) {
                self.open.push(Open::Body(false));
            }
        } else if kind == TokenKind::Do {
            self.open.push(Open::Body(false));
            self.last = Last::Start;
        } else if finishes(kind) {
            self.statement();
            if self.open.last() == Some(&Open::Block(kind)) {
                self.open.pop();
                self.open.pop();
            }
            self.last = Last::Ended;
        } else if unary(kind) && !self.operates() {
            if self.last != Last::Unary {
                self.open.push(Open::Operand(TIGHT));
            }
            self.last = Last::Unary;
        } else if matches!(kind, TokenKind::PlusPlus | TokenKind::MinusMinus) {
            // After its operand it takes nothing more.
        } else if let Some(open) = opens(kind) {
            self.open.push(open);
            self.last = match kind {
                TokenKind::Dollar => Last::Member,
                _ => Last::Start,
            };
        } else if let Some((before, after)) = infix(kind) {
            self.infix(kind, before, after);
        } else if neutral(kind) || written.eq_ignore_ascii_case("from") {
            self.last = Last::Start;
        } else {
            self.operand(written);
        }
    }

    /// Goes past a part of an expression that stands alone.
    fn operand(&mut self, written: &str) {
        let mut casts = CASTS.iter();
        let cast = casts.find(|(cast, _)| written.eq_ignore_ascii_case(cast));
        if self.last == Last::Operand {
            self.expression();
        }
        self.last = match cast {
            Some((_, tight)) if self.last == Last::Opened => Last::Cast(*tight),
            _ => Last::Operand,
        };
    }

    /// Whether an operator between two operands may follow.
    fn operates(&self) -> bool {
        matches!(self.last, Last::Operand | Last::Cast(_) | Last::Ended)
    }

    /// Goes past an operator between two operands. What binds tighter than
    /// it does is done.
    fn infix(&mut self, kind: TokenKind, before: u8, after: Open) {
        // Before an operand, `?` is of a type and `&` of a reference.
        let between = self.operates();
        if between || !matches!(kind, TokenKind::Question | TokenKind::Ampersand) {
            while let Some(Open::Operand(tight)) = self.open.last()
                && *tight > before
            {
                self.open.pop();
            }
            self.open.push(after);
        }
        self.last = Last::Start;
    }

    /// Goes past a word that a head between parentheses and a statement
    /// follow, or statements up to `end`.
    fn control(&mut self, kind: TokenKind, end: TokenKind) {
        if kind == TokenKind::ElseIf && self.otherwise(end) {
            self.last = Last::Start;
            return;
        }
        // The `while` of a `do` comes after its body.
        if kind == TokenKind::While
            && self.last == Last::Ended
            && let Some(Open::Body(_)) = self.open.last()
        {
            self.open.pop();
        }
        self.open.push(Open::Body(end == TokenKind::EndIf));
        self.last = Last::Control(kind);
    }

    /// Goes back to the `if` that an `else` or an `elseif` is of, whose body
    /// is done: the innermost that is open. Answers whether it is one without
    /// braces, whose statements go on up to the same `end`; an `if` inside
    /// those statements takes the `else` before it does.
    fn otherwise(&mut self, end: TokenKind) -> bool {
        while let Some(Open::Body(false)) = self.open.last() {
            self.open.pop();
        }
        if let Some(Open::Body(true)) = self.open.last() {
            self.open.pop();
            return false;
        }
        self.open.last() == Some(&Open::Block(end))
    }

    /// Goes past a bracket that opens.
    fn opened(&mut self, kind: TokenKind) {
        let before = match self.last {
            Last::Control(control) => Before::Control(control),
            Last::Member => Before::Name,
            // What a class takes of its traits, whose methods it names.
            _ if kind == TokenKind::LeftBrace
                && matches!(self.open.last(), Some(Open::Bracket(_, Before::Members)))
                && self.imports() =>
            {
                Before::Members
            }
            _ => std::mem::replace(&mut self.holds, Before::Nothing),
        };
        // After an operand, the brackets are those of a call.
        let cast = kind == TokenKind::LeftParen && self.last != Last::Operand;
        self.open.push(Open::Bracket(kind, before));
        self.last = if cast { Last::Opened } else { Last::Start };
    }

    /// Goes past a bracket that closes. One that closes nothing leaves
    /// everything open, and a parenthesis closes no block around it.
    fn closed(&mut self, kind: TokenKind) {
        let last = self.last;
        self.last = match kind {
            TokenKind::RightBrace => Last::Ended,
            _ => Last::Operand,
        };
        let place = self.open.iter().rposition(|open| match open {
            Open::Bracket(opening, _) => *opening == TokenKind::LeftBrace || closes(*opening, kind),
            Open::Block(_) => true,
            _ => false,
        });
        let place = place.unwrap_or_default();
        let Some(Open::Bracket(opening, before)) = self.open.get(place).copied() else {
            return;
        };
        if !closes(opening, kind) {
            return;
        }
        self.open.truncate(place);
        self.unknown.retain(|start| start.place < place);
        match (before, last) {
            (Before::Control(control), _) => self.last = Last::Head(control),
            (Before::Name, _) => self.last = Last::Operand,
            (Before::Nothing, Last::Cast(tight)) => {
                self.open.push(Open::Operand(tight));
                self.last = Last::Start;
            }
            (Before::Nothing, _) if opening == TokenKind::HashBracket => self.last = Last::Start,
            (Before::Nothing | Before::Members | Before::Arms, _) => {
                if opening == TokenKind::LeftBrace && self.open.last() == Some(&Open::Function) {
                    self.open.pop();
                }
            }
        }
    }

    /// Goes past a `:`, of a choice, of a control structure without braces,
    /// or of a type, a label or a name.
    fn colon(&mut self) {
        if let Last::Head(control) = self.last {
            self.open.extend(ends(control).map(Open::Block));
        } else {
            while let Some(Open::Operand(_)) = self.open.last() {
                self.open.pop();
            }
            if self.open.last() == Some(&Open::Choice) {
                self.open.pop();
                self.open.push(Open::Operand(CHOICE.1));
            }
        }
        self.last = Last::Start;
    }

    /// Goes past a `=>`, of an arrow function or a `yield`, or after a key.
    fn arrow(&mut self) {
        while let Some(Open::Operand(_) | Open::Choice | Open::Function) = self.open.last() {
            self.open.pop();
        }
        if self.open.last() == Some(&Open::Arrow) {
            self.open.pop();
            self.open.push(Open::Operand(LOOSE));
        }
        self.last = Last::Start;
    }

    /// Ends the expression that is open.
    fn expression(&mut self) {
        while let Some(Open::Operand(_) | Open::Choice | Open::Arrow | Open::Function) =
            self.open.last()
        {
            self.open.pop();
        }
    }

    /// Ends the statement that is open.
    fn statement(&mut self) {
        while let Some(open) = self.open.last()
            && !matches!(open, Open::Bracket(..) | Open::Block(_))
        {
            self.open.pop();
        }
    }

    /// Whether the code inside a string, which is a source of its own to the
    /// parser, nests no deeper than it may.
    fn inserted(&self, kind: TokenKind, written: &str) -> bool {
        if !matches!(
            kind,
            TokenKind::DoubleQuotedString | TokenKind::BacktickString | TokenKind::Heredoc
        ) {
            return true;
        }
        let outer = self.weight().saturating_add(INSERTED);
        let mut from = 0;
        while let Some(start) = code(written.as_bytes(), from) {
            let end = interpolation_end(written.as_bytes(), start, true);
            let end = end.map_or(written.len(), |after| after.saturating_sub(1));
            let inner = written.get(..end).unwrap_or_default();
            if !fits(inner, start.saturating_add(1), outer) {
                return false;
            }
            from = end;
        }
        true
    }
}

/// Whether `source`, read as PHP from `start` on, nests no deeper than it may
/// inside what weighs `outer`.
fn fits(source: &str, start: usize, outer: usize) -> bool {
    // Before the tokens, as a string among them makes this call itself.
    if outer > MOST_BRACKETS {
        return false;
    }
    let mut depth = Depth::new(source, start, outer);
    let mut lexer = Lexer::new_at(source, start);
    loop {
        let token = lexer.next_token();
        if token.kind == TokenKind::Eof {
            return true;
        }
        let bytes = token.span.start as usize..token.span.end as usize;
        if !token.kind.is_comment() && !depth.take(token.kind, bytes) {
            return false;
        }
    }
}

/// Where the next brace from `from` on is that opens code inside a string:
/// that of `{$` or of `${`.
fn code(written: &[u8], from: usize) -> Option<usize> {
    let mut at = from;
    loop {
        at = match written.get(at..)? {
            [] => return None,
            [b'{', b'$', ..] => return Some(at),
            [b'$', b'{', ..] => return Some(at.saturating_add(1)),
            [b'\\', ..] => at.saturating_add(2),
            _ => at.saturating_add(1),
        };
    }
}

/// Whether `closing` closes what `opening` opens.
fn closes(opening: TokenKind, closing: TokenKind) -> bool {
    match closing {
        TokenKind::RightParen => opening == TokenKind::LeftParen,
        TokenKind::RightBrace => opening == TokenKind::LeftBrace,
        _ => matches!(opening, TokenKind::LeftBracket | TokenKind::HashBracket),
    }
}

/// Whether a token may go on with the statement or the expression that a
/// `}` or a `;` seems to have ended.
fn follows(kind: TokenKind) -> bool {
    infix(kind).is_some()
        || matches!(
            kind,
            TokenKind::LeftParen
                | TokenKind::RightParen
                | TokenKind::LeftBracket
                | TokenKind::RightBracket
                | TokenKind::RightBrace
                | TokenKind::Comma
                | TokenKind::Semicolon
                | TokenKind::Colon
                | TokenKind::FatArrow
                | TokenKind::Arrow
                | TokenKind::NullsafeArrow
                | TokenKind::DoubleColon
                | TokenKind::CloseTag
                | TokenKind::InlineHtml
                | TokenKind::OpenTag
                | TokenKind::Else
                | TokenKind::ElseIf
                | TokenKind::While
                | TokenKind::Catch
                | TokenKind::Finally
        )
}

/// Where the statements of a control structure without braces end, for a word
/// that starts one.
const fn ends(kind: TokenKind) -> Option<TokenKind> {
    Some(match kind {
        TokenKind::If | TokenKind::ElseIf => TokenKind::EndIf,
        TokenKind::While => TokenKind::EndWhile,
        TokenKind::For => TokenKind::EndFor,
        TokenKind::Foreach => TokenKind::EndForeach,
        TokenKind::Switch => TokenKind::EndSwitch,
        TokenKind::Declare => TokenKind::EndDeclare,
        _ => return None,
    })
}

/// Whether `kind` is an operator that may stand before its operand, of those
/// the parser reads a row of in a loop.
const fn unary(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Bang
            | TokenKind::Tilde
            | TokenKind::Plus
            | TokenKind::Minus
            | TokenKind::PlusPlus
            | TokenKind::MinusMinus
    )
}

/// Whether `kind` ends the statements of a control structure without braces.
const fn finishes(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::EndIf
            | TokenKind::EndWhile
            | TokenKind::EndFor
            | TokenKind::EndForeach
            | TokenKind::EndSwitch
            | TokenKind::EndDeclare
    )
}

/// What a word or a mark opens that an operand follows.
const fn opens(kind: TokenKind) -> Option<Open> {
    Some(match kind {
        TokenKind::At | TokenKind::Dollar | TokenKind::Clone | TokenKind::New => {
            Open::Operand(TIGHT)
        }
        TokenKind::Print
        | TokenKind::Throw
        | TokenKind::Include
        | TokenKind::IncludeOnce
        | TokenKind::Require
        | TokenKind::RequireOnce => Open::Operand(LOOSE),
        TokenKind::Fn_ | TokenKind::Yield_ => Open::Arrow,
        TokenKind::Function => Open::Function,
        _ => return None,
    })
}

/// How tight an operator between two operands binds to the one before it,
/// and what it opens for the one after it. These are the parser's own
/// numbers, which follow PHP's table of precedence.
fn infix(kind: TokenKind) -> Option<(u8, Open)> {
    // An assignment takes what is before it from whatever is open.
    if kind.is_assignment_op() {
        return Some((u8::MAX, Open::Operand(8)));
    }
    let (before, after) = match kind {
        TokenKind::Question => return Some((CHOICE.0, Open::Choice)),
        TokenKind::QuestionQuestion => (14, CHOICE.1),
        TokenKind::Or => (1, 2),
        TokenKind::Xor => (3, 4),
        TokenKind::And => (5, 6),
        TokenKind::PipePipe => (15, 16),
        TokenKind::AmpersandAmpersand => (17, 18),
        TokenKind::Pipe => (19, 20),
        TokenKind::Caret => (21, 22),
        TokenKind::Ampersand => (23, 24),
        TokenKind::EqualsEquals
        | TokenKind::BangEquals
        | TokenKind::EqualsEqualsEquals
        | TokenKind::BangEqualsEquals
        | TokenKind::Spaceship => (25, 26),
        TokenKind::LessThan
        | TokenKind::GreaterThan
        | TokenKind::LessThanEquals
        | TokenKind::GreaterThanEquals => (27, 28),
        TokenKind::PipeArrow => (29, 30),
        TokenKind::Dot => (31, 32),
        TokenKind::ShiftLeft | TokenKind::ShiftRight => (33, 34),
        TokenKind::Plus | TokenKind::Minus => (35, 36),
        TokenKind::Star | TokenKind::Slash | TokenKind::Percent => (37, 38),
        TokenKind::Instanceof => (45, 61),
        TokenKind::StarStar => (60, 59),
        _ => return None,
    };
    Some((before, Open::Operand(after)))
}

/// Whether `kind` is a word of a statement, or a mark of a name, that opens
/// nothing and is no operand.
const fn neutral(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Abstract
            | TokenKind::As
            | TokenKind::Backslash
            | TokenKind::Break
            | TokenKind::Case
            | TokenKind::Catch
            | TokenKind::Class
            | TokenKind::Const
            | TokenKind::Continue
            | TokenKind::Default
            | TokenKind::Echo
            | TokenKind::Ellipsis
            | TokenKind::Enum_
            | TokenKind::Extends
            | TokenKind::Final
            | TokenKind::Finally
            | TokenKind::Global
            | TokenKind::Goto
            | TokenKind::Implements
            | TokenKind::Interface
            | TokenKind::Namespace
            | TokenKind::Private
            | TokenKind::Protected
            | TokenKind::Public
            | TokenKind::Readonly
            | TokenKind::Return
            | TokenKind::Trait
            | TokenKind::Try
            | TokenKind::Use
    )
}
