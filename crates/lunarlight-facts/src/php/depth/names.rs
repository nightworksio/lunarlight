//! What a word or a brace is where it holds nothing of its own, as a name
//! does: asked of the parser, which reads the statement up to it again.

use php_lexer::TokenKind;

use super::asked::{self, Around};
use super::words::{UNION, nests, types};
use super::{Before, Depth, Last, Open, Statement, Waits};

impl<'source> Depth<'source> {
    /// Whether a word, which ends at `end`, is a name that begins nothing:
    /// that of a method, or one after an arrow or a `\`.
    pub(super) fn is_named(&mut self, kind: TokenKind, written: &str, end: usize) -> bool {
        if !written.starts_with(char::is_alphabetic) {
            return false;
        }
        // No name is after a `$`.
        let member = self.last == Last::Member && self.before != TokenKind::Dollar;
        let part = self.before == TokenKind::Backslash && self.head.is_none() && nests(kind);
        self.waits == Waits::Method
            || (member && !nests(kind))
            || ((member || part) && self.asks(end, ""))
    }

    /// Whether a word among members, which ends at `end`, is the name of one,
    /// and not that of something which an expression there begins.
    pub(super) fn is_member(&mut self, kind: TokenKind, end: usize) -> bool {
        let begins = matches!(
            kind,
            TokenKind::Try
                | TokenKind::Switch
                | TokenKind::Match_
                | TokenKind::Catch
                | TokenKind::Finally
        );
        !begins || self.before == TokenKind::Const || self.asks(end, "")
    }

    /// Whether the last word is a name, where `kind` is next, at `at`.
    pub(super) fn is_name(&mut self, kind: TokenKind, at: usize) -> bool {
        let after = match kind {
            TokenKind::Colon => ": 1",
            TokenKind::Backslash => "\\a",
            TokenKind::Equals => " = 1",
            _ => "",
        };
        self.asks(at, after)
    }

    /// Whether the last word, which begins a head elsewhere, is a name: that
    /// of an argument, the first part of one, or where a `function` is, that
    /// of an import. The token after it is at `at`.
    pub(super) fn is_word(
        &mut self,
        kind: TokenKind,
        written: &str,
        at: usize,
        function: bool,
    ) -> bool {
        match kind {
            TokenKind::Colon | TokenKind::Backslash => self.is_name(kind, at),
            TokenKind::Comma
            | TokenKind::RightBrace
            | TokenKind::As
            | TokenKind::Semicolon
            | TokenKind::CloseTag
                if function =>
            {
                self.is_import(at, "")
            }
            TokenKind::Identifier if function => self.is_import(at, written),
            _ => false,
        }
    }

    /// Whether the statement is right up to the `{` at `at`.
    pub(super) fn is_right(&mut self, at: usize) -> bool {
        self.asks(at, " {}")
    }

    /// Whether the `{` at `at` begins what a class adapts of the traits that
    /// the last statement takes.
    pub(super) fn adapts(&mut self, at: usize) -> bool {
        let members = matches!(self.open.last(), Some(Open::Bracket(_, Before::Members)));
        members
            && self
                .statement
                .is_some_and(|last| last.word == TokenKind::Use)
            && self.asks_as(Some(Around::Traits), at, " {}")
    }

    /// Whether the `{` that is next is that of an index, as in `$a{1}`.
    pub(super) fn indexes(&self) -> bool {
        let operand = self.last == Last::Operand
            || matches!(
                self.open.last(),
                Some(
                    Open::Operand(_) | Open::Choice | Open::Arrow | Open::Bracket(_, Before::Name)
                )
            );
        // A hook and a method have a body after an operand, and a namespace, and
        // no index is in the default of a parameter.
        let mut around = self.open.iter().rev();
        let outside = |open: &&Open| {
            !matches!(
                open,
                Open::Operand(_) | Open::Choice | Open::Bracket(_, Before::Missing)
            )
        };
        let body = match around.find(outside) {
            Some(Open::Bracket(_, Before::Hooks | Before::Parameters)) => true,
            Some(Open::Function) => {
                matches!(around.next(), Some(Open::Bracket(_, Before::Members)))
            }
            _ => false,
        };
        let namespace = |last: Statement| last.word == TokenKind::Namespace;
        operand && !body && !self.statement.is_some_and(namespace)
    }

    /// Whether `kind` is the `{` of an index of what the last `}` ends, which is
    /// a class, a `match` or a function inside an expression.
    pub(super) fn is_indexed(&self, kind: TokenKind) -> bool {
        let ended = self.last == Last::Ended && self.before == TokenKind::RightBrace;
        match self.open.last() {
            Some(Open::Operand(_) | Open::Choice | Open::Arrow | Open::Function) => {
                ended && kind == TokenKind::LeftBrace
            }
            _ => false,
        }
    }

    /// Whether the last token is in a member that is a property, and in no
    /// parenthesis of it.
    pub(super) fn is_property(&self) -> bool {
        let mut open = self.open.iter().rev();
        let around = open.find(|open| !matches!(open, Open::Operand(_) | Open::Choice));
        matches!(around, Some(Open::Bracket(_, Before::Members)))
    }

    /// Whether the `(` that is next is that of the parameters of a function.
    pub(super) fn is_declared(&self) -> bool {
        match self.open.last() {
            // Those after the `use` of a closure are of no types.
            Some(Open::Function) => match self.before {
                TokenKind::Function | TokenKind::Ampersand => true,
                TokenKind::RightParen | TokenKind::Variable => false,
                _ => self.last == Last::Operand,
            },
            Some(Open::Arrow) => matches!(self.before, TokenKind::Fn_ | TokenKind::Ampersand),
            _ => false,
        }
    }

    /// Whether `word` is an `enum` in a statement that begins with an attribute.
    pub(super) fn is_attributed(&self, word: TokenKind) -> bool {
        let attribute = |last: Statement| last.word == TokenKind::HashBracket;
        word == TokenKind::Enum_ && self.statement.is_some_and(attribute)
    }

    /// Whether the word of a control structure, which is open last, is among
    /// members, where it is a name.
    pub(super) fn is_in_members(&self) -> bool {
        matches!(
            self.open.iter().rev().nth(1),
            Some(Open::Bracket(_, Before::Members))
        )
    }

    /// Whether the token that is next is in a type: that of a member or of a
    /// parameter, or what a function returns.
    pub(super) fn is_type(&self) -> bool {
        let typed = |open: &&Open| matches!(open, Open::Choice | Open::Operand(UNION));
        // The `?` of a type is taken for a choice after a `static`.
        let mut around = self.open.iter().rev();
        if let Some(Open::Bracket(_, Before::Members)) = around.find(|open| !typed(open)) {
            return true;
        }
        let mut around = self.open.iter().rev();
        let parameters = match around.find(|open| **open != Open::Operand(UNION)) {
            Some(Open::Function | Open::Arrow) => {
                return matches!(
                    self.before,
                    TokenKind::Colon | TokenKind::Question | TokenKind::Pipe
                );
            }
            Some(Open::Bracket(_, Before::Parameters)) => true,
            // Those of a hook.
            Some(Open::Bracket(TokenKind::LeftParen, _)) => {
                matches!(around.next(), Some(Open::Bracket(_, Before::Hooks)))
            }
            _ => false,
        };
        if !parameters {
            return false;
        }
        types(self.before)
    }

    /// Whether the last token is the `)` of the parameters of a function, which
    /// is not called there.
    pub(super) fn is_past_parameters(&self) -> bool {
        match self.open.last() {
            Some(Open::Function | Open::Arrow) => self.before == TokenKind::RightParen,
            _ => false,
        }
    }

    /// Whether the `function` before the token at `at` is that of an import,
    /// with `after` after it.
    fn is_import(&mut self, at: usize, after: &str) -> bool {
        self.piece(at).is_some_and(|(code, ends, _)| {
            asked::name([code, after], &ends, Around::Import, &mut self.left)
        })
    }

    /// Whether the parser finds the last statement right up to `at`, with
    /// `after` after it.
    fn asks(&mut self, at: usize, after: &str) -> bool {
        self.asks_as(None, at, after)
    }

    /// Whether the parser finds the last statement right up to `at`, with
    /// `after` after it, in what it is in or in `given`.
    fn asks_as(&mut self, given: Option<Around>, at: usize, after: &str) -> bool {
        if self.statement.is_none_or(|last| last.wrong) {
            return false;
        }
        let right = self.piece(at).is_some_and(|(code, ends, around)| {
            let around = given.unwrap_or(around);
            asked::name([code, after], &ends, around, &mut self.left)
        });
        if let Some(last) = &mut self.statement {
            last.wrong = !right;
        }
        right
    }

    /// What is of the last statement up to `at`, or of the last attribute in
    /// it; what closes all that is open there; and what it is in. Nothing,
    /// where nothing of the statement is before `at`, or the parser may not be
    /// asked to read as much.
    fn piece(&self, at: usize) -> Option<(&'source str, String, Around)> {
        let last = self.statement?;
        let (mut from, mut ends) = (last.at, String::new());
        let case = matches!(last.word, TokenKind::Case | TokenKind::Default);
        let place = last.around.checked_sub(1);
        let mut around = match place.and_then(|place| self.open.get(place)) {
            Some(Open::Bracket(_, Before::Members)) => Around::Members,
            Some(Open::Bracket(_, Before::Arms)) => Around::Arms,
            Some(Open::Bracket(_, Before::Hooks)) => Around::Hooks,
            Some(Open::Bracket(_, Before::Cases) | Open::Block(TokenKind::EndSwitch)) if case => {
                Around::Case
            }
            _ => Around::Statement,
        };
        for open in self.open.iter().skip(last.around).rev() {
            match open {
                Open::Choice => ends.push_str(" : 1"),
                // The head that stands for its `{` is in the statement too.
                Open::Bracket(opening, before) if *before != Before::Missing => {
                    ends.push(match opening {
                        TokenKind::LeftParen => ')',
                        TokenKind::LeftBrace => '}',
                        _ => ']',
                    });
                    if *opening == TokenKind::HashBracket {
                        (from, around) = (self.attribute, Around::Attribute);
                        break;
                    }
                }
                _ => {}
            }
        }
        let code = self.source.get(from..at)?;
        let asked = !code.is_empty() && code.len() < self.left;
        asked.then_some((code, ends, around))
    }
}
