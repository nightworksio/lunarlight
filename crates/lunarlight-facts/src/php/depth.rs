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
//! parser holds it. That was held against each step of the parser over many
//! random sources, and is not proven. What has a body between braces counts as open from its
//! word on until its head is known to come to its `{`, so a right one counts
//! for no longer than the parser holds it.
//!
//! A word or a brace is taken for what holds nothing, as a name does, only
//! where the parser itself finds the statement right up to there. After
//! something wrong it passes over what it cannot read, and begins a statement
//! at a `try` that looks like the name of a method.
//!
//! A level of this weight is mostly one of the parser's own, and up to three
//! where a source is wrong, as it counts a statement and each expression in it
//! apart. So the most that may be open stays below a third of its bound.
//!
//! One thing a right source may hold is counted for longer: a word such as
//! `match` or `function` that is a name, as that of an argument, in a
//! source that has so many of them that the parser would be asked to read
//! more than `MOST_ASKED` bytes again, and `ASKED_OF_EACH` for each of its own.
//! A head is read again apart from that, once for each head around it.

mod asked;
mod head;
mod names;
#[cfg(test)]
mod tests;
mod words;

use std::ops::Range;

use php_lexer::lexer::interpolation_end;
use php_lexer::{Lexer, TokenKind};

use self::head::{Head, Read, Start, declares_class};
use self::words::{
    CASTS, CHOICE, LOOSE, TIGHT, closes, continues, ends, finishes, follows, infix, nests, neutral,
    opens, reads, unary,
};

/// How much may be open at once. By the parser's own figure it takes about two
/// kilobytes of stack for each of its levels, so this is a quarter of a
/// megabyte where one of them is one here, and what is left is for the reading
/// of its tree: `tests/stack.rs` reads the deepest sources on a megabyte. Code
/// that people write stays below twenty.
pub(super) const MOST_BRACKETS: usize = 128;
/// What code inside a string weighs, besides what is open in it. The parser
/// reads such a string once more for each string around it, so this bounds
/// the work as well.
const INSERTED: usize = 8;
/// How many bytes the parser is asked to read again of a source, besides
/// [`ASKED_OF_EACH`], to tell whether words in it are names. It reads a
/// statement up to each such word, so this bounds the work, and is enough for
/// a table of some hundreds.
const MOST_ASKED: usize = 1_048_576;
/// How many more for each byte of the source.
const ASKED_OF_EACH: usize = 16;

/// Something that is open.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    /// A bracket, and what is before it.
    Bracket(TokenKind, Before),
    /// The statements of a control structure written without braces, up to
    /// this token: `if ($a): … endif`. It is the `else` in those of an `if`,
    /// the `switch` before its first `case`, and a `break` where the parser
    /// has left a `switch` that began with something else.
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
    /// An arrow or a `$`, so the braces hold a name, or an operand, so they
    /// hold an index.
    Name,
    /// The head of a function, so the parentheses hold its parameters.
    Parameters,
    /// The head of a class and its like, so the braces hold members.
    Members,
    /// The head of a `match`, so the braces hold no statements.
    Arms,
    /// The head of a `switch`, which the parser leaves at anything but a
    /// `case` that is first in it.
    Switch,
    /// The head of a `switch`, whose first `case` has come.
    Cases,
    /// A property, so the braces hold its hooks.
    Hooks,
    /// A head that is not known to come to its `{`, which this stands for.
    Missing,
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

/// What the last token waits for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Waits {
    Nothing,
    /// The name of a method, which the parser reads a body of only where
    /// there is a `{`.
    Method,
    /// The `(` of a word that the parser reads an operand after without it.
    Parenthesis,
    /// Nothing, as it is a name such as the `class` of `A::class`. Before a
    /// word it may begin a class, which ends with a `}` also where it has no
    /// `{`.
    Class,
}

/// The last statement, as far as it was read.
#[derive(Clone, Copy)]
struct Statement {
    /// Its first token, or the `else`, `elseif` or `do` it follows.
    word: TokenKind,
    /// The byte it begins at.
    at: usize,
    /// Whether only the word it follows was read.
    follows: bool,
    /// How much is open around it.
    around: usize,
    /// Whether the parser found it wrong. What comes after that is not right
    /// again, so it is not asked of it once more.
    wrong: bool,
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
    /// What is after the last `;`, `{` or `}`, or the `:` of statements with no
    /// braces, where one may begin.
    statement: Option<Statement>,
    /// The statement around each `{` that is open, and its place.
    around: Vec<(usize, Statement)>,
    /// The one around the `}` that was last, which may go on after it.
    resumes: Option<Statement>,
    /// The byte the last attribute begins at.
    attribute: usize,
    /// How many bytes the parser may still be asked to read again.
    left: usize,
    /// What the `{` that is next holds, where a right head came to it.
    holds: Option<Before>,
    /// The last token.
    before: TokenKind,
    /// Whether a statement may begin with the next token.
    starts: bool,
    /// Whether one may after the attribute that is open.
    attributed: bool,
    waits: Waits,
}

impl<'source> Depth<'source> {
    /// Where nothing of `source` is read.
    pub(super) const fn new(source: &'source str) -> Self {
        let left = source.len().saturating_mul(ASKED_OF_EACH);
        Self::within(source, 0, left.saturating_add(MOST_ASKED))
    }

    /// Where nothing of `source` is read, inside what weighs `outer`, and the
    /// parser may be asked to read the bytes that are `left`.
    const fn within(source: &'source str, outer: usize, left: usize) -> Self {
        Self {
            source,
            outer,
            left,
            open: Vec::new(),
            last: Last::Ended,
            head: None,
            unknown: Vec::new(),
            statement: None,
            around: Vec::new(),
            resumes: None,
            attribute: 0,
            holds: None,
            before: TokenKind::Semicolon,
            // The code in a string is an expression.
            starts: outer == 0,
            attributed: false,
            waits: Waits::Nothing,
        }
    }

    /// Goes past a token, which is at `bytes` of the source. Answers whether
    /// it is read without nesting too deep.
    pub(super) fn take(&mut self, kind: TokenKind, bytes: Range<usize>) -> bool {
        let written = self.source.get(bytes.clone()).unwrap_or_default();
        self.begin_statement(kind, &bytes);
        self.go_on(kind, written, bytes.start);
        if self.last == Last::Ended && !follows(kind) {
            if self.before != TokenKind::RightBrace || !self.beside() {
                self.end_statement();
            }
            self.last = Last::Start;
        }
        self.mend(kind, written, bytes.start);
        let named = self.is_named(kind, written, bytes.end);
        let class = declares_class(kind) && self.waits != Waits::Method;
        if named {
            self.last = Last::Operand;
            self.waits = Waits::Nothing;
        } else {
            let (begins, within) = (self.begins(), self.open.last().copied());
            let waits = reads(kind) && self.before != TokenKind::Const && !self.is_type();
            self.go_past(kind, written, bytes.start);
            self.begin(kind, &bytes, begins, within);
            if waits {
                self.waits = Waits::Parenthesis;
            }
        }
        if class && (named || self.before == TokenKind::Backslash) {
            self.waits = Waits::Class;
        }
        self.starts = !named && self.starts_after(kind, written);
        match kind {
            // A `use` goes on between its braces.
            TokenKind::LeftBrace if self.before == TokenKind::Backslash => {}
            TokenKind::Semicolon
            | TokenKind::LeftBrace
            | TokenKind::RightBrace
            | TokenKind::OpenTag => self.statement = None,
            TokenKind::HashBracket => self.attribute = bytes.start,
            _ => {}
        }
        self.before = kind;
        self.weight() <= MOST_BRACKETS && self.inserted(kind, written)
    }

    /// Begins a statement with a token, where none is open, or goes on with
    /// the one around the `}` before it.
    fn begin_statement(&mut self, kind: TokenKind, bytes: &Range<usize>) {
        let resumed = self.resumes.take().filter(|_| continues(kind));
        self.statement = self.statement.or(resumed);
        if let Some(last) = &mut self.statement {
            if last.follows {
                (last.at, last.follows) = (bytes.start, false);
            }
            return;
        }
        let first = matches!(kind, TokenKind::Case | TokenKind::Default);
        let passed = matches!(
            kind,
            TokenKind::Semicolon | TokenKind::CloseTag | TokenKind::OpenTag | TokenKind::RightBrace
        );
        match self.open.last_mut() {
            Some(Open::Bracket(_, before @ Before::Switch)) if !passed => {
                *before = if first {
                    Before::Cases
                } else {
                    Before::Nothing
                };
            }
            Some(Open::Block(end @ TokenKind::Switch)) if !passed => {
                *end = if first || kind == TokenKind::EndSwitch {
                    TokenKind::EndSwitch
                } else {
                    TokenKind::Break
                };
            }
            _ => {}
        }
        let alternative = matches!(kind, TokenKind::Else | TokenKind::ElseIf);
        let mut open = self.open.iter();
        let within = open.rposition(|open| matches!(open, Open::Bracket(..) | Open::Block(_)));
        self.statement = Some(Statement {
            word: kind,
            at: bytes.start,
            follows: alternative || kind == TokenKind::Do,
            around: within.map_or(0, |place| place.saturating_add(1)),
            wrong: alternative && !self.takes_else(),
        });
    }

    /// Opens what the parser goes on in, where the last word is not followed
    /// by the `(` it has in a right source. The token at `at` is the next.
    fn mend(&mut self, kind: TokenKind, written: &str, at: usize) {
        if self.waits == Waits::Parenthesis {
            self.waits = Waits::Nothing;
            // It is a cast, or the name of an argument.
            let whole = match kind {
                TokenKind::LeftParen | TokenKind::Colon => true,
                TokenKind::RightParen => matches!(self.last, Last::Cast(_)),
                _ => false,
            };
            if !whole && !self.is_name(kind, at) {
                // It takes the next `)` for its own.
                self.miss(Open::Bracket(TokenKind::LeftParen, Before::Missing));
            }
        }
        if self.waits == Waits::Class {
            self.waits = Waits::Nothing;
            if written.starts_with(char::is_alphabetic) && !self.is_name(kind, at) {
                self.miss(Open::Bracket(TokenKind::LeftBrace, Before::Missing));
            }
        }
        if let Last::Control(control) = self.last
            && kind != TokenKind::LeftParen
            && !self.is_in_members()
        {
            if self.is_name(kind, at) {
                if let Some(Open::Body(_)) = self.open.last() {
                    self.open.pop();
                }
                self.last = Last::Operand;
            } else if let Some(block) = block(control) {
                self.miss(block);
            }
        }
    }

    /// Opens something that only a wrong source has.
    fn miss(&mut self, open: Open) {
        self.leave_members();
        self.open.push(open);
        self.last = Last::Start;
    }

    /// Takes the members of every class that is open for statements. The
    /// source is wrong, so the parser may have left them.
    fn leave_members(&mut self) {
        for open in &mut self.open {
            if let Open::Bracket(_, before @ Before::Members) = open {
                *before = Before::Nothing;
            }
        }
    }

    /// Goes past a token, which is at `at`, in what is open.
    fn go_past(&mut self, kind: TokenKind, written: &str, at: usize) {
        match kind {
            TokenKind::LeftParen
            | TokenKind::LeftBracket
            | TokenKind::LeftBrace
            | TokenKind::HashBracket => self.opened(kind, at),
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
                self.end_statement();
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
        match head.take(kind, written) {
            Read::On => self.head = Some(head),
            Read::Body(holds) => self.comes(head.start, holds, at),
            // After an attribute, the parser takes an `enum` for no name.
            Read::Done if !(head.start.declares && self.is_attributed(head.start.word)) => {
                self.settle(kind, at);
            }
            Read::Done | Read::Unknown => {
                let function = head.start.word == TokenKind::Function;
                if self.is_word(kind, written, at, function) {
                    return;
                }
                let place = head.start.place.min(self.open.len());
                let body = Open::Bracket(TokenKind::LeftBrace, Before::Missing);
                self.open.insert(place, body);
                self.unknown.push(Start {
                    place,
                    ..head.start
                });
                // What comes next may be the first of its statements.
                if self.last == Last::Operand {
                    self.last = Last::Start;
                }
                self.settle(kind, at);
            }
        }
    }

    /// Goes to the `{` at `at` that the right head which began at `start` has
    /// come to, and that holds what `holds` says.
    fn comes(&mut self, start: Start, holds: Before, at: usize) {
        // Where the parser passes over an expression it knows no `match`, and
        // takes a `new class` for a class with no name. It may begin a
        // statement anywhere inside them.
        let inside = holds == Before::Arms || (holds == Before::Members && !start.declares);
        self.holds = Some(if inside && !self.is_right(at) {
            Before::Nothing
        } else {
            holds
        });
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
                    self.comes(start, start.holds(), at);
                }
            }
        } else if matches!(kind, TokenKind::Semicolon | TokenKind::CloseTag) {
            self.unknown.pop();
        } else if kind == TokenKind::LeftParen && self.last == Last::Operand {
            // Its parentheses are closed, so this is in its body.
            self.last = Last::Start;
        }
    }

    /// Begins the head of what has a body between braces, where `kind` is its
    /// word, at `bytes`. It `begins` a statement or not, `within` what was
    /// open last.
    fn begin(&mut self, kind: TokenKind, bytes: &Range<usize>, begins: bool, within: Option<Open>) {
        let member = matches!(within, Some(Open::Bracket(_, Before::Members)));
        self.waits = match kind {
            TokenKind::Function if member => Waits::Method,
            TokenKind::Ampersand => self.waits,
            _ => Waits::Nothing,
        };
        if self.head.is_some() {
            return;
        }
        // A method is read a body of only where it has a `{`. Any other word
        // among members is a name, and so is the one after a `\`.
        let named = (member && self.is_member(kind, bytes.end))
            || (self.before == TokenKind::Backslash && !nests(kind));
        if named {
            return;
        }
        // These two are open themselves, inside their body.
        let opened = matches!(kind, TokenKind::Function | TokenKind::Switch);
        self.head = Head::of(Start {
            word: kind,
            at: bytes.start,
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
                    Open::Bracket(
                        TokenKind::LeftBrace,
                        Before::Nothing | Before::Missing | Before::Switch | Before::Cases
                    ) | Open::Block(_)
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
            | TokenKind::InlineHtml => true,
            // The parser passes over these where no member is, but for one
            // that it takes for the name of a constant.
            TokenKind::Public | TokenKind::Protected | TokenKind::Private => {
                self.before != TokenKind::Const
            }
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
            self.finish(kind);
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
            self.beside();
        }
        self.last = match cast {
            Some((_, tight)) if self.last == Last::Opened => Last::Cast(*tight),
            _ => Last::Operand,
        };
    }

    /// Goes past the end of an operand where another one is next. Where a `:`
    /// or a `=>` is missing between them, the parser goes on as if it were
    /// there, and this answers so.
    fn beside(&mut self) -> bool {
        while let Some(Open::Operand(_) | Open::Function) = self.open.last() {
            self.open.pop();
        }
        let after = match self.open.last() {
            Some(Open::Choice) => CHOICE.1,
            Some(Open::Arrow) => LOOSE,
            _ => return false,
        };
        self.open.pop();
        self.open.push(Open::Operand(after));
        true
    }

    /// Goes past the word that ends the statements of a control structure
    /// with no braces. It is a name to the parser where it is in a statement.
    fn finish(&mut self, kind: TokenKind) {
        let ended = matches!(
            self.before,
            TokenKind::Semicolon | TokenKind::RightBrace | TokenKind::OpenTag
        );
        if ended {
            self.end_statement();
        }
        let begins = ended || self.before == TokenKind::Colon;
        let ends = match self.open.last() {
            Some(Open::Block(TokenKind::Else)) => kind == TokenKind::EndIf,
            last => last == Some(&Open::Block(kind)),
        };
        self.last = if begins && ends {
            self.open.pop();
            self.open.pop();
            Last::Ended
        } else {
            Last::Start
        };
    }

    /// Whether an operator between two operands may follow.
    fn operates(&self) -> bool {
        matches!(self.last, Last::Operand | Last::Cast(_) | Last::Ended)
    }

    /// Goes past an operator between two operands. What binds tighter than
    /// it does is done.
    fn infix(&mut self, kind: TokenKind, before: u8, after: Open) {
        // Before an operand, `&` is of a reference, and `?` of a type or of a
        // choice between what is not there.
        let marks = match kind {
            TokenKind::Ampersand => true,
            TokenKind::Question => {
                !matches!(self.before, TokenKind::Question | TokenKind::Pipe) && self.is_type()
            }
            _ => false,
        };
        if self.operates() || !marks {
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
            self.last = Last::Control(kind);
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

    /// Whether an `else` may come here.
    fn takes_else(&self) -> bool {
        let mut open = self.open.iter().rev();
        matches!(
            open.find(|open| **open != Open::Body(false)),
            Some(Open::Body(true) | Open::Block(TokenKind::EndIf))
        )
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

    /// Goes past a bracket that opens, which is at `at`.
    fn opened(&mut self, kind: TokenKind, at: usize) {
        let holds = self.holds.take();
        let brace = kind == TokenKind::LeftBrace;
        let adapts = brace && self.adapts(at);
        let before = match self.last {
            Last::Control(control) => Before::Control(control),
            Last::Member => Before::Name,
            Last::Head(TokenKind::Switch) if brace => Before::Switch,
            // What a class takes of its traits, whose methods it names.
            _ if adapts => Before::Members,
            _ if brace && holds.is_none() && self.is_property() => Before::Hooks,
            _ if brace && holds.is_none() && self.indexes() => Before::Name,
            _ if kind == TokenKind::LeftParen && self.is_declared() => Before::Parameters,
            _ => holds.unwrap_or(Before::Nothing),
        };
        if brace && let Some(around) = self.statement {
            self.around.push((self.open.len(), around));
        }
        // After an operand, the brackets are those of a call, but for the
        // parameters of a function, which is not called there.
        let declared = self.before == TokenKind::RightParen
            && matches!(self.open.last(), Some(Open::Function | Open::Arrow));
        let cast = kind == TokenKind::LeftParen && (declared || self.last != Last::Operand);
        self.open.push(Open::Bracket(kind, before));
        self.last = if cast { Last::Opened } else { Last::Start };
    }

    /// Goes past a bracket that closes. One that closes nothing leaves
    /// everything open, and a parenthesis closes no block around it.
    fn closed(&mut self, kind: TokenKind) {
        let last = self.last;
        // What is after one that closes nothing may be anything.
        self.last = match kind {
            TokenKind::RightBrace => Last::Ended,
            _ => Last::Start,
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
        // Where the header of a `for` goes wrong, the parser passes over a `}`.
        let mut inside = self.open.iter().skip(place);
        let header =
            |open: &Open| matches!(open, Open::Bracket(_, Before::Control(TokenKind::For)));
        if !closes(opening, kind) || (kind == TokenKind::RightBrace && inside.any(header)) {
            return;
        }
        if kind != TokenKind::RightBrace {
            self.last = Last::Operand;
        }
        self.open.truncate(place);
        while let Some((_, around)) = self.around.pop_if(|(open, _)| *open >= place) {
            self.resumes = Some(around);
        }
        self.unknown.retain(|start| start.place < place);
        let before = if before == Before::Missing {
            self.leave_members();
            Before::Nothing
        } else {
            before
        };
        match (before, last) {
            (Before::Control(control), _) => self.last = Last::Head(control),
            (Before::Name, _) => self.last = Last::Operand,
            (Before::Nothing, Last::Cast(tight)) => {
                self.open.push(Open::Operand(tight));
                self.last = Last::Start;
            }
            (Before::Nothing, _) if opening == TokenKind::HashBracket => self.last = Last::Start,
            _ => {
                if opening == TokenKind::LeftBrace && self.open.last() == Some(&Open::Function) {
                    self.open.pop();
                }
            }
        }
    }

    /// Goes past a `:`, of a choice, of a control structure without braces,
    /// or of a type, a label or a name.
    fn colon(&mut self) {
        // Whether a statement begins after it.
        let begins = if let Last::Head(control) = self.last {
            // An `elseif` goes on with the block that is open.
            let goes_on = control == TokenKind::ElseIf
                && self.open.last() == Some(&Open::Block(TokenKind::EndIf));
            if !goes_on {
                self.open.extend(block(control));
            }
            true
        } else {
            self.parts()
        };
        if begins {
            self.statement = None;
        }
        self.last = Last::Start;
    }

    /// Goes past a `:` that is after no head. Answers whether a statement
    /// begins after it.
    fn parts(&mut self) -> bool {
        while let Some(Open::Operand(_)) = self.open.last() {
            self.open.pop();
        }
        let word = self.statement.map(|last| last.word);
        let alternative = word == Some(TokenKind::Else) && self.before == TokenKind::Else;
        match self.open.last_mut() {
            Some(Open::Choice) => {
                self.open.pop();
                self.open.push(Open::Operand(CHOICE.1));
                false
            }
            // The `)` is missing, and the statements begin.
            Some(Open::Bracket(TokenKind::LeftParen, Before::Control(control))) => {
                let block = block(*control);
                self.open.pop();
                if let Some(block) = block {
                    self.miss(block);
                }
                true
            }
            Some(Open::Block(end @ TokenKind::EndIf)) if alternative => {
                *end = TokenKind::Else;
                true
            }
            Some(Open::Block(TokenKind::EndSwitch) | Open::Bracket(_, Before::Cases)) => {
                is_case(word)
            }
            _ => false,
        }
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
    fn end_statement(&mut self) {
        while let Some(open) = self.open.last()
            && !matches!(open, Open::Bracket(..) | Open::Block(_))
        {
            self.open.pop();
        }
    }

    /// Whether the code inside a string, which is a source of its own to the
    /// parser, nests no deeper than it may.
    fn inserted(&mut self, kind: TokenKind, written: &str) -> bool {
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
            let Some(left) = fits(inner, start.saturating_add(1), outer, self.left) else {
                return false;
            };
            self.left = left;
            from = end;
        }
        true
    }
}

/// Reads `source` as PHP from `start` on, inside what weighs `outer`. Answers
/// how many bytes the parser may be asked to read after it, of those that are
/// `left`, or nothing where it nests deeper than it may.
fn fits(source: &str, start: usize, outer: usize, left: usize) -> Option<usize> {
    // Before the tokens, as a string among them makes this call itself.
    if outer > MOST_BRACKETS {
        return None;
    }
    let mut depth = Depth::within(source, outer, left);
    let mut lexer = Lexer::new_at(source, start);
    loop {
        let token = lexer.next_token();
        if token.kind == TokenKind::Eof {
            return Some(depth.left);
        }
        let bytes = token.span.start as usize..token.span.end as usize;
        if !token.kind.is_comment() && !depth.take(token.kind, bytes) {
            return None;
        }
    }
}

/// What a control structure opens that is written without braces.
fn block(control: TokenKind) -> Option<Open> {
    match control {
        TokenKind::Switch => Some(Open::Block(control)),
        _ => ends(control).map(Open::Block),
    }
}

/// Whether a statement begins with the word of a `case`.
const fn is_case(word: Option<TokenKind>) -> bool {
    matches!(word, Some(TokenKind::Case | TokenKind::Default))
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
