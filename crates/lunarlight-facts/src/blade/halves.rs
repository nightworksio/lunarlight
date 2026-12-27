//! A block of PHP that is half of a statement.
//!
//! PHP reads the blocks of a file as one program, so a block may open what
//! another closes: `<?php if ($a): ?> … <?php endif; ?>`. Blade's directives
//! stand between them, `@else` after a block with an `if` too, and a directive
//! of an application compiles to what only the application knows. So the
//! blocks are not joined: each is read by itself, with what it takes from the
//! others written around it.

use std::ops::Range;

use php_lexer::TokenKind;

use super::MARKER;
use super::code::tokens;
use crate::{Call, Facts, Position};

/// How a call that is not in the block is opened: one of [`MARKER`].
const UNSEEN: &str = "__blade(";

/// A part of a block, and what is written around it so that it is whole by
/// itself.
///
/// A block is one part, but where it ends a closure that an earlier one began
/// as an argument, `}, $a);`: what follows is of a call that is not known, and
/// is a part of its own.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Half {
    /// Where the part is in the code of the block.
    pub(super) code: Range<usize>,
    /// What opens before it.
    pub(super) before: String,
    /// What closes after it.
    pub(super) after: String,
    /// Whether it is known what stands there: not where a call is not.
    pub(super) known: bool,
}

/// What is open at a place in a block.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    /// A brace, or a `:` in its place, by what closes it.
    Block(&'static str),
    /// The brace of a closure, which is in an expression.
    Closure,
    /// A `switch` that an earlier block opened, with a brace or with a `:`.
    Switch,
    /// A parenthesis or a bracket, by what closes it.
    Within(&'static str),
}

/// The parts of the block with `code` between its tags.
pub(super) fn of(code: &str) -> Vec<Half> {
    let (kinds, starts): (Vec<_>, Vec<_>) = tokens(code, 0).unzip();
    let mut reading = Reading {
        pairs: pairs(&kinds),
        kinds,
        starts,
        open: Vec::new(),
        before: Vec::new(),
        closure: None,
        start: 0,
        given: false,
        known: true,
        parts: Vec::new(),
    };
    let mut at = 0;
    while let Some(kind) = reading.kind(at) {
        // A member, a method or a constant may have any of the names.
        let before = at.checked_sub(1).and_then(|before| reading.kind(before));
        let named = before.is_some_and(|before| {
            matches!(
                before,
                TokenKind::Arrow
                    | TokenKind::NullsafeArrow
                    | TokenKind::DoubleColon
                    | TokenKind::Function
                    | TokenKind::Const
            )
        });
        let after = at.saturating_add(1);
        let bracket = matches!(kind, TokenKind::LeftParen | TokenKind::LeftBrace);
        at = if named && !bracket {
            after
        } else {
            reading.step(kind, at).max(after)
        };
    }
    reading.part(code.len());
    reading.parts
}

/// Takes the calls that stand for ones not in the block out of the `facts` of
/// the part at `start`. What is given to one is an argument of nothing that
/// can be named, so a string there is [`Position::Other`].
pub(super) fn unnamed(facts: &mut Facts, start: usize) {
    // A part of such a call starts with a `,` or what closes it, so none of
    // the template's own calls is there.
    let unseen = |call: &Call| call.at.start == start && call.name.as_deref() == Some(MARKER);
    let mut next = 0_usize;
    let mut places = Vec::with_capacity(facts.calls.len());
    for call in &facts.calls {
        let kept = !unseen(call);
        places.push(kept.then_some(next));
        next = next.saturating_add(usize::from(kept));
    }
    facts.calls.retain(|call| !unseen(call));
    for literal in &mut facts.strings {
        if let Position::Argument { call, index } = literal.position {
            let place = places.get(call).copied().flatten();
            literal.position =
                place.map_or(Position::Other, |call| Position::Argument { call, index });
        }
    }
}

/// For each of `kinds` that is a `(`, the token after the `)` that closes it.
fn pairs(kinds: &[TokenKind]) -> Vec<Option<usize>> {
    let mut pairs = vec![None; kinds.len()];
    let mut open = Vec::new();
    for (index, kind) in kinds.iter().enumerate() {
        if *kind == TokenKind::LeftParen {
            open.push(index);
        } else if *kind == TokenKind::RightParen
            && let Some(opened) = open.pop()
            && let Some(pair) = pairs.get_mut(opened)
        {
            *pair = Some(index.saturating_add(1));
        }
    }
    pairs
}

/// A reading of a block's tokens.
struct Reading {
    kinds: Vec<TokenKind>,
    /// For each `(` that is closed, the token after its `)`.
    pairs: Vec<Option<usize>>,
    /// The byte each token starts at.
    starts: Vec<usize>,
    /// What is open, the innermost last.
    open: Vec<Open>,
    /// What an earlier block opened, the innermost first.
    before: Vec<&'static str>,
    /// Where the brace of the closure is that was come past last.
    closure: Option<usize>,
    /// The byte the part starts at that is read.
    start: usize,
    /// Whether that part is still in the call it starts in.
    given: bool,
    /// Whether that part starts in no call.
    known: bool,
    /// The parts that were read.
    parts: Vec<Half>,
}

impl Reading {
    fn kind(&self, at: usize) -> Option<TokenKind> {
        self.kinds.get(at).copied()
    }

    /// Reads the token `kind` at `at`, and answers where to go on.
    fn step(&mut self, kind: TokenKind, at: usize) -> usize {
        let next = at.saturating_add(1);
        match kind {
            TokenKind::If
            | TokenKind::ElseIf
            | TokenKind::While
            | TokenKind::For
            | TokenKind::Foreach
            | TokenKind::Switch
            | TokenKind::Declare => return self.headed(kind, next),
            TokenKind::Else if self.kind(next) == Some(TokenKind::Colon) => self.turned(),
            TokenKind::EndIf => self.ended("if (1):", "endif;"),
            TokenKind::EndWhile => self.ended("while (1):", "endwhile;"),
            TokenKind::EndFor => self.ended("for (;;):", "endfor;"),
            TokenKind::EndForeach => self.ended("foreach ([] as $_):", "endforeach;"),
            TokenKind::EndDeclare => self.ended("declare(ticks=1):", "enddeclare;"),
            TokenKind::EndSwitch if self.open.last() == Some(&Open::Switch) => {
                self.open.pop();
                self.before.pop();
                self.before.push("switch (1): case 1:");
            }
            TokenKind::EndSwitch => self.ended("switch (1):", "endswitch;"),
            TokenKind::Case | TokenKind::Default if self.open.is_empty() => {
                // What comes before it here is of a `case` before the block.
                self.before.push("switch (1) { case 1:");
                self.open.push(Open::Switch);
            }
            TokenKind::Function => return self.function(next),
            TokenKind::LeftParen => self.open.push(Open::Within(")")),
            TokenKind::LeftBracket | TokenKind::HashBracket => self.open.push(Open::Within("]")),
            TokenKind::RightParen if self.open.last() == Some(&Open::Within(")")) => {
                self.open.pop();
            }
            TokenKind::RightBracket if self.open.last() == Some(&Open::Within("]")) => {
                self.open.pop();
            }
            // Of the call a part starts in.
            TokenKind::RightParen if self.given && self.open.is_empty() => {
                self.before.push(UNSEEN);
            }
            TokenKind::RightBracket if self.given && self.open.is_empty() => self.before.push("["),
            TokenKind::Semicolon if self.open.is_empty() => self.given = false,
            TokenKind::LeftBrace => self.opened(at),
            TokenKind::RightBrace => self.closed(next),
            _ => {}
        }
        next
    }

    /// The token after the parentheses that open at `at`, if any do.
    fn past(&self, at: usize) -> Option<usize> {
        self.pairs.get(at).copied().flatten()
    }

    /// Reads what follows the `kind` that starts a statement at `next`, what
    /// it is given in parentheses. One with a `:` after those is open.
    fn headed(&mut self, kind: TokenKind, next: usize) -> usize {
        let Some(after) = self.past(next) else {
            return next;
        };
        if self.kind(after) != Some(TokenKind::Colon) {
            return after;
        }
        let close = match kind {
            TokenKind::ElseIf => {
                self.turned();
                return after;
            }
            TokenKind::While => "endwhile;",
            TokenKind::For => "endfor;",
            TokenKind::Foreach => "endforeach;",
            TokenKind::Switch => "endswitch;",
            TokenKind::Declare => "enddeclare;",
            _ => "endif;",
        };
        self.open.push(Open::Block(close));
        after
    }

    /// Reads an `else:` or an `elseif (…):`, of an `if` that is open here or
    /// was before the block.
    fn turned(&mut self) {
        if self.open.is_empty() {
            self.before.push("if (1):");
            self.open.push(Open::Block("endif;"));
        }
    }

    /// Reads `close`, of what is open here or of what `open` opened before the
    /// block.
    fn ended(&mut self, open: &'static str, close: &'static str) {
        if self.open.is_empty() {
            self.before.push(open);
        } else if self.open.last() == Some(&Open::Block(close)) {
            self.open.pop();
        }
    }

    /// Reads what follows `function` at `next`: a closure where no name does,
    /// whose brace is kept in mind.
    fn function(&mut self, next: usize) -> usize {
        let reference = self.kind(next) == Some(TokenKind::Ampersand);
        let given = next.saturating_add(usize::from(reference));
        let Some(after) = self.past(given) else {
            return next;
        };
        let rest = self.kinds.iter().enumerate().skip(after);
        self.closure = rest
            .take_while(|(_, kind)| !matches!(kind, TokenKind::Semicolon | TokenKind::Function))
            .find(|(_, kind)| **kind == TokenKind::LeftBrace)
            .map(|(index, _)| index);
        self.closure.unwrap_or(after)
    }

    /// Reads the `{` at `at`.
    fn opened(&mut self, at: usize) {
        let before = at.checked_sub(1).and_then(|before| self.kind(before));
        let open = match before {
            _ if self.closure == Some(at) => Open::Closure,
            Some(TokenKind::Do) => Open::Block("} while (1);"),
            Some(TokenKind::Try) => Open::Block("} finally {}"),
            _ => Open::Block("}"),
        };
        self.open.push(open);
    }

    /// Reads a `}`, whose next token at `next` says what an earlier block
    /// opened where nothing is open here.
    fn closed(&mut self, next: usize) {
        match self.open.last() {
            Some(Open::Block(close)) if !close.starts_with('}') => {}
            Some(Open::Within(_)) => {}
            Some(_) => {
                self.open.pop();
            }
            None => {
                let opened = match self.kind(next) {
                    Some(TokenKind::Catch | TokenKind::Finally) => "try {",
                    Some(TokenKind::Else | TokenKind::ElseIf) => "if (1) {",
                    Some(TokenKind::While) if self.repeats(next) => "do {",
                    _ => "{",
                };
                self.before.push(opened);
                let argument = matches!(
                    self.kind(next),
                    Some(TokenKind::RightParen | TokenKind::RightBracket | TokenKind::Comma)
                );
                if argument && let Some(rest) = self.starts.get(next).copied() {
                    self.part(rest);
                    // The closure is an argument like any other.
                    self.before.push("0");
                    (self.given, self.known) = (true, false);
                }
            }
        }
    }

    /// Whether the `while` at `at` ends a `do`: it has nothing to repeat.
    fn repeats(&self, at: usize) -> bool {
        let after = self.past(at.saturating_add(1));
        let next = after.map(|after| self.kind(after));
        matches!(next, Some(None | Some(TokenKind::Semicolon)))
    }

    /// Ends the part that is read at the byte `end`, where the next one starts.
    fn part(&mut self, end: usize) {
        let mut before = std::mem::take(&mut self.before);
        let mut open = std::mem::take(&mut self.open);
        // Another closure is given to the call, which a later block closes.
        if self.given && matches!(open.first(), Some(Open::Closure | Open::Within(_))) {
            before.push(UNSEEN);
            open.insert(0, Open::Within(")"));
        }
        before.reverse();
        let within = |open: Option<&Open>| matches!(open, Some(Open::Within(_)));
        let mut after = String::new();
        // `?>` ends a statement, so no other block closes a parenthesis.
        let mut opened = open.iter().rev().peekable();
        while let Some(last) = opened.next().filter(|_| !within(open.last())) {
            let (close, expression) = match last {
                Open::Block(close) => (*close, false),
                Open::Switch => ("}", false),
                Open::Closure => ("}", true),
                Open::Within(close) => (*close, true),
            };
            after.push_str(close);
            if expression && !within(opened.peek().copied()) {
                after.push(';');
            }
            after.push(' ');
        }
        self.parts.push(Half {
            code: self.start..end,
            before: before.join(" "),
            after,
            known: self.known,
        });
        self.start = end;
    }
}
