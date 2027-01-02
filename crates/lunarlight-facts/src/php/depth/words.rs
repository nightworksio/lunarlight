//! What each word and each mark is to what weighs a source.

use php_lexer::TokenKind;

use super::Open;

/// How tight an operator before its operand binds. All of them are taken to
/// bind as `!` does, the loosest of them.
pub(super) const TIGHT: u8 = 41;
/// How tight a word binds that takes a whole expression: `throw`, `print`.
pub(super) const LOOSE: u8 = 0;
/// How tight `?` binds to what is before it, and what is after its `:`.
pub(super) const CHOICE: (u8, u8) = (10, 11);

/// The words that are a cast between parentheses, and how tight each binds.
pub(super) const CASTS: [(&str, u8); 13] = [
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
/// How tight `|` binds to what is after it, which may be a type.
pub(super) const UNION: u8 = 20;

/// Whether `closing` closes what `opening` opens.
pub(super) fn closes(opening: TokenKind, closing: TokenKind) -> bool {
    match closing {
        TokenKind::RightParen => opening == TokenKind::LeftParen,
        TokenKind::RightBrace => opening == TokenKind::LeftBrace,
        _ => matches!(opening, TokenKind::LeftBracket | TokenKind::HashBracket),
    }
}

/// Whether a token may go on with the statement or the expression that a
/// `}` or a `;` seems to have ended.
pub(super) fn follows(kind: TokenKind) -> bool {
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

/// Whether a token after a `}` may go on with the statement the braces are in.
pub(super) fn continues(kind: TokenKind) -> bool {
    follows(kind)
        && !matches!(
            kind,
            TokenKind::Else
                | TokenKind::ElseIf
                | TokenKind::While
                | TokenKind::Catch
                | TokenKind::Finally
        )
}

/// Where the statements of a control structure without braces end, for a word
/// that starts one.
pub(super) const fn ends(kind: TokenKind) -> Option<TokenKind> {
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
pub(super) const fn unary(kind: TokenKind) -> bool {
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
pub(super) const fn finishes(kind: TokenKind) -> bool {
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
pub(super) const fn opens(kind: TokenKind) -> Option<Open> {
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
pub(super) fn infix(kind: TokenKind) -> Option<(u8, Open)> {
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
        TokenKind::Pipe => (19, UNION),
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
pub(super) const fn neutral(kind: TokenKind) -> bool {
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

/// Whether `kind` begins a statement whose body may have no braces, or one
/// that the parser reads on in where the `{` is missing. It goes on at such a
/// word after something that it cannot read, whatever is before the word.
pub(super) const fn nests(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::If
            | TokenKind::While
            | TokenKind::Do
            | TokenKind::For
            | TokenKind::Foreach
            | TokenKind::Function
            | TokenKind::Switch
            | TokenKind::Try
            | TokenKind::Declare
    )
}

/// Whether `kind` is a word that the parser reads an operand after, whether
/// a `(` is there or not.
pub(super) const fn reads(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Array | TokenKind::List | TokenKind::Isset | TokenKind::Empty | TokenKind::Eval
    )
}

/// Whether the type of a parameter may come after `kind`.
pub(super) const fn types(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::LeftParen
            | TokenKind::Comma
            | TokenKind::Question
            | TokenKind::Pipe
            | TokenKind::RightBracket
            | TokenKind::Public
            | TokenKind::Protected
            | TokenKind::Private
            | TokenKind::Readonly
            | TokenKind::Final
    )
}
