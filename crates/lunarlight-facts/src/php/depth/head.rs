//! The head of what has a body between braces: what is from its word up to
//! its `{`, as in `function f(int $a): A {`.
//!
//! Where the parser comes to something else than that `{`, it reads the body
//! without it, up to the next `}`. Where that is depends on all that is in
//! the head, so a head is known to be right only where each of its tokens is
//! one that may follow the last. What is told apart here is what most heads
//! are written with. Of one that holds more, as a closure in a default value,
//! the parser is asked once its `{` is there.

use php_lexer::TokenKind;

use super::{Before, infix};

/// Where a head begins, and with what.
#[derive(Clone, Copy)]
pub(super) struct Start {
    /// The word it begins with.
    pub(super) word: TokenKind,
    /// The byte it begins at.
    pub(super) at: usize,
    /// Where what it opens is among all that is open.
    pub(super) place: usize,
    /// Whether it may be of a declaration, which has a name.
    pub(super) declares: bool,
}

impl Start {
    /// What the braces of its body hold.
    pub(super) const fn holds(self) -> Before {
        match self.word {
            TokenKind::Match_ => Before::Arms,
            word if declares_class(word) => Before::Members,
            _ => Before::Nothing,
        }
    }
}

/// Whether `word` is that of a class or its like.
pub(super) const fn declares_class(word: TokenKind) -> bool {
    matches!(
        word,
        TokenKind::Class | TokenKind::Interface | TokenKind::Trait | TokenKind::Enum_
    )
}

/// A head that is right as far as it was read.
pub(super) struct Head {
    pub(super) start: Start,
    /// Whether it is of a closure, which may have a `use`.
    closure: bool,
    next: Next,
    /// What is open in its parentheses, those included.
    within: Vec<Within>,
}

/// What a token makes of a head.
pub(super) enum Read {
    /// It goes on.
    On,
    /// It ends with this `{`, and what that holds.
    Body(Before),
    /// It was none, or has no braces.
    Done,
    /// It is not known to be right, so a body may have begun with no `{`.
    Unknown,
}

/// What may come next.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Next {
    /// The `{` alone.
    Body,
    /// The `(` around what a `switch`, a `match` or a `catch` is given.
    Subject,
    /// The name of a function or the `(` of a closure, after an `&` or not.
    Function { referenced: bool },
    /// The `(` of the parameters of a function with a name.
    Parameters,
    /// A parameter, or the end of them.
    Parameter,
    /// The `...` or the variable of a parameter, after its `&`.
    Referenced,
    /// A variable, after `...`.
    Spread,
    /// What is after the variable of a parameter.
    Taken,
    /// What is after the parameters.
    Returns,
    /// The `(` of a `use`.
    Uses,
    /// A variable a closure uses, or the end of them where there is one.
    Use { last: bool },
    /// A variable a closure uses, after its `&`.
    UsedReferenced,
    /// What is after a variable that a closure uses.
    Used,
    /// What is after all of them.
    AfterUses,
    /// A type, which may have a `?`.
    Type(Names),
    /// A name, which more may follow unless it is `alone`.
    Name { names: Names, alone: bool },
    /// The part of a name after a `\`.
    Part { names: Names, alone: bool },
    /// What is after a name.
    Named { names: Names, alone: bool },
    /// The `)` after the variable of a `catch`.
    Caught,
    /// The name of a class and its like.
    Class,
    /// What is after the `class` of one without a name.
    Anonymous,
    /// What is after the name or the arguments of a class.
    Parents,
    /// An operand, or the end of a list where that may be.
    Operand { ends: bool },
    /// The part of a name in an expression after a `\`.
    Segment,
    /// What is after an operand, which may be a name that goes on.
    Operator { named: bool },
    /// The name after an arrow or a `::`.
    Member,
    /// The `(` of an `array(`.
    Array,
}

/// What names are of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Names {
    Parameter,
    Return,
    Backing,
    Catch,
    Extends,
    Implements,
}

/// What is open in the parentheses of a head.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Within {
    /// What a `switch` or a `match` is given.
    Subject,
    /// The default of a parameter, in the parentheses of them all.
    Default,
    /// The arguments of a class without a name.
    Arguments,
    /// The arguments of a call.
    Call,
    /// A list that a `]` ends, and whether its element has a key.
    List { keyed: bool },
    /// A list that is written `array(…)`.
    Array { keyed: bool },
    /// The index of an element.
    Index,
}

impl Head {
    /// The head that begins at `start`, where its word begins one.
    pub(super) const fn of(start: Start) -> Option<Self> {
        let next = match start.word {
            TokenKind::Try | TokenKind::Finally => Next::Body,
            TokenKind::Switch | TokenKind::Match_ | TokenKind::Catch => Next::Subject,
            TokenKind::Function => Next::Function { referenced: false },
            TokenKind::Class if !start.declares => Next::Anonymous,
            word if declares_class(word) => Next::Class,
            _ => return None,
        };
        Some(Self {
            start,
            closure: false,
            next,
            within: Vec::new(),
        })
    }

    /// Goes past a token, which is `written` in the source.
    pub(super) fn take(&mut self, kind: TokenKind, written: &str) -> Read {
        if kind == TokenKind::LeftBrace && self.is_whole() {
            return Read::Body(self.start.holds());
        }
        // The statements of a `switch` up to its `endswitch`.
        let statements = self.start.word == TokenKind::Switch
            && self.next == Next::Body
            && kind == TokenKind::Colon;
        // `enum` is a name itself, unless a word is after it but one of these.
        let name = self.start.word == TokenKind::Enum_
            && self.next == Next::Class
            && (!is_word(written) || matches!(kind, TokenKind::Extends | TokenKind::Implements));
        if statements || name {
            return Read::Done;
        }
        let Some(next) = self.after(kind, written) else {
            return Read::Unknown;
        };
        self.next = next;
        Read::On
    }

    /// Whether the `{` may come.
    const fn is_whole(&self) -> bool {
        match self.next {
            Next::Body | Next::Returns | Next::AfterUses | Next::Anonymous | Next::Parents => true,
            Next::Named { names, .. } => !matches!(names, Names::Parameter | Names::Catch),
            _ => false,
        }
    }

    /// What may come after a token, or nothing where it may not come itself.
    fn after(&mut self, kind: TokenKind, written: &str) -> Option<Next> {
        match self.next {
            Next::Body => None,
            Next::Subject => self.subject(kind),
            Next::Function { .. }
            | Next::Parameters
            | Next::Parameter
            | Next::Referenced
            | Next::Spread
            | Next::Taken
            | Next::Returns => self.function(kind, written),
            Next::Uses | Next::Use { .. } | Next::UsedReferenced | Next::Used | Next::AfterUses => {
                self.uses(kind)
            }
            Next::Type(names) => match kind {
                TokenKind::Question => Some(Next::Name { names, alone: true }),
                _ => name(kind, names, false),
            },
            Next::Name { names, alone } => name(kind, names, alone),
            Next::Part { names, alone } => is_word(written).then_some(Next::Named { names, alone }),
            Next::Named { names, alone } => self.named(kind, names, alone),
            Next::Caught => (kind == TokenKind::RightParen).then_some(Next::Body),
            Next::Class => is_word(written).then_some(Next::Parents),
            Next::Anonymous if kind == TokenKind::LeftParen => {
                Some(self.opens(Within::Arguments, true))
            }
            Next::Anonymous | Next::Parents => self.parents(kind),
            Next::Operand { ends } => self.operand(kind, ends),
            Next::Segment => is_word(written).then_some(Next::Operator { named: true }),
            Next::Operator { named } => self.operator(kind, named),
            Next::Member => matches!(
                kind,
                TokenKind::Identifier | TokenKind::Variable | TokenKind::Class
            )
            .then_some(Next::Operator { named: false }),
            Next::Array => {
                let opens = kind == TokenKind::LeftParen;
                opens.then(|| self.opens(Within::Array { keyed: false }, true))
            }
        }
    }

    /// After the word of a `switch`, a `match` or a `catch`.
    fn subject(&mut self, kind: TokenKind) -> Option<Next> {
        if kind != TokenKind::LeftParen {
            return None;
        }
        Some(if self.start.word == TokenKind::Catch {
            Next::Name {
                names: Names::Catch,
                alone: false,
            }
        } else {
            self.opens(Within::Subject, false)
        })
    }

    /// In the head of a function, but for its types and its defaults.
    fn function(&mut self, kind: TokenKind, written: &str) -> Option<Next> {
        match (self.next, kind) {
            (Next::Function { referenced: false }, TokenKind::Ampersand) => {
                Some(Next::Function { referenced: true })
            }
            (Next::Function { .. }, TokenKind::LeftParen) => {
                self.closure = true;
                Some(Next::Parameter)
            }
            (Next::Function { .. }, _) => {
                (self.start.declares && is_word(written)).then_some(Next::Parameters)
            }
            (Next::Parameters, TokenKind::LeftParen) | (Next::Taken, TokenKind::Comma) => {
                Some(Next::Parameter)
            }
            (Next::Parameter | Next::Taken, TokenKind::RightParen) => Some(Next::Returns),
            (Next::Parameter, TokenKind::Ampersand) => Some(Next::Referenced),
            (Next::Parameter | Next::Referenced, TokenKind::Ellipsis) => Some(Next::Spread),
            (Next::Parameter | Next::Referenced | Next::Spread, TokenKind::Variable) => {
                Some(Next::Taken)
            }
            (Next::Parameter, TokenKind::Question) => Some(Next::Name {
                names: Names::Parameter,
                alone: true,
            }),
            (Next::Parameter, _) => name(kind, Names::Parameter, false),
            (Next::Taken, TokenKind::Equals) => Some(self.opens(Within::Default, false)),
            (Next::Returns, TokenKind::Colon) => Some(Next::Type(Names::Return)),
            (Next::Returns, TokenKind::Use) if self.closure => Some(Next::Uses),
            _ => None,
        }
    }

    /// In what a closure uses.
    const fn uses(&self, kind: TokenKind) -> Option<Next> {
        Some(match (self.next, kind) {
            (Next::Uses, TokenKind::LeftParen) => Next::Use { last: false },
            (Next::Used, TokenKind::Comma) => Next::Use { last: true },
            (Next::Use { .. }, TokenKind::Ampersand) => Next::UsedReferenced,
            (Next::Use { .. } | Next::UsedReferenced, TokenKind::Variable) => Next::Used,
            (Next::Use { last: true } | Next::Used, TokenKind::RightParen) => Next::AfterUses,
            (Next::AfterUses, TokenKind::Colon) => Next::Type(Names::Return),
            _ => return None,
        })
    }

    /// After a name of `names`.
    fn named(&self, kind: TokenKind, names: Names, alone: bool) -> Option<Next> {
        Some(match (kind, names) {
            (TokenKind::Backslash, _) => Next::Part { names, alone },
            (TokenKind::Pipe, Names::Parameter | Names::Return | Names::Backing | Names::Catch)
                if !alone =>
            {
                Next::Name { names, alone }
            }
            (TokenKind::Comma, Names::Implements) => Next::Name { names, alone },
            (TokenKind::Comma, Names::Extends) if self.start.word == TokenKind::Interface => {
                Next::Name { names, alone }
            }
            (TokenKind::Variable, Names::Parameter) => Next::Taken,
            (TokenKind::Ampersand, Names::Parameter) => Next::Referenced,
            (TokenKind::Ellipsis, Names::Parameter) => Next::Spread,
            (TokenKind::Variable, Names::Catch) => Next::Caught,
            (TokenKind::RightParen, Names::Catch) => Next::Body,
            (TokenKind::Implements, Names::Extends | Names::Backing) => {
                return self.parents(kind);
            }
            _ => return None,
        })
    }

    /// What a class and its like go on with after their name.
    const fn parents(&self, kind: TokenKind) -> Option<Next> {
        let names = match (kind, self.start.word) {
            (TokenKind::Extends, TokenKind::Class | TokenKind::Interface) => Names::Extends,
            (TokenKind::Implements, TokenKind::Class | TokenKind::Enum_) => Names::Implements,
            (TokenKind::Colon, TokenKind::Enum_) => return Some(Next::Type(Names::Backing)),
            _ => return None,
        };
        Some(Next::Name {
            names,
            alone: false,
        })
    }

    /// Opens `within`, which may be empty or not.
    fn opens(&mut self, within: Within, empty: bool) -> Next {
        self.within.push(within);
        Next::Operand { ends: empty }
    }

    /// Where an operand may be, or the end of a list where it `ends` there.
    fn operand(&mut self, kind: TokenKind, ends: bool) -> Option<Next> {
        match kind {
            TokenKind::Variable
            | TokenKind::IntLiteral
            | TokenKind::FloatLiteralSimple
            | TokenKind::SingleQuotedString
            | TokenKind::DoubleQuotedString
            | TokenKind::True
            | TokenKind::False
            | TokenKind::Null
            | TokenKind::Self_
            | TokenKind::Parent_
            | TokenKind::Static => Some(Next::Operator { named: false }),
            TokenKind::Identifier => Some(Next::Operator { named: true }),
            TokenKind::Backslash => Some(Next::Segment),
            TokenKind::Bang | TokenKind::Minus => Some(Next::Operand { ends: false }),
            TokenKind::Array => Some(Next::Array),
            TokenKind::LeftBracket => Some(self.opens(Within::List { keyed: false }, true)),
            TokenKind::RightParen | TokenKind::RightBracket if ends => self.closes(kind),
            _ => None,
        }
    }

    /// After an operand, which may be a name that goes on where it is `named`.
    fn operator(&mut self, kind: TokenKind, named: bool) -> Option<Next> {
        match kind {
            TokenKind::Backslash if named => Some(Next::Segment),
            TokenKind::Arrow | TokenKind::NullsafeArrow | TokenKind::DoubleColon => {
                Some(Next::Member)
            }
            TokenKind::LeftParen => Some(self.opens(Within::Call, true)),
            TokenKind::LeftBracket => Some(self.opens(Within::Index, false)),
            TokenKind::RightParen | TokenKind::RightBracket => self.closes(kind),
            TokenKind::Comma => self.comma(),
            TokenKind::FatArrow => match self.within.last_mut() {
                Some(Within::List { keyed } | Within::Array { keyed }) if !*keyed => {
                    *keyed = true;
                    Some(Next::Operand { ends: false })
                }
                _ => None,
            },
            TokenKind::Question => None,
            kind => infix(kind).map(|_| Next::Operand { ends: false }),
        }
    }

    /// After an operand and a comma.
    fn comma(&mut self) -> Option<Next> {
        match self.within.last_mut()? {
            Within::Default => {
                self.within.pop();
                return Some(Next::Parameter);
            }
            Within::List { keyed } | Within::Array { keyed } => *keyed = false,
            Within::Call | Within::Arguments => {}
            Within::Subject | Within::Index => return None,
        }
        Some(Next::Operand { ends: true })
    }

    /// What may come after a bracket that closes, where it closes the last.
    fn closes(&mut self, kind: TokenKind) -> Option<Next> {
        let within = self.within.pop()?;
        let square = matches!(within, Within::List { .. } | Within::Index);
        (square == (kind == TokenKind::RightBracket)).then_some(match within {
            Within::Subject => Next::Body,
            Within::Default => Next::Returns,
            Within::Arguments => Next::Parents,
            _ => Next::Operator { named: false },
        })
    }
}

/// Where a name of `names` may begin, `alone` or not.
const fn name(kind: TokenKind, names: Names, alone: bool) -> Option<Next> {
    match (kind, names) {
        (TokenKind::Backslash, _) => Some(Next::Part { names, alone }),
        (
            TokenKind::Identifier
            | TokenKind::Array
            | TokenKind::True
            | TokenKind::False
            | TokenKind::Null
            | TokenKind::Self_
            | TokenKind::Parent_,
            _,
        )
        | (TokenKind::Static, Names::Return) => Some(Next::Named { names, alone }),
        _ => None,
    }
}

/// Whether a token is a word, which may be a name where one is looked for.
fn is_word(written: &str) -> bool {
    !written.starts_with(|first: char| first.is_ascii_digit())
        && written
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || !byte.is_ascii())
}
