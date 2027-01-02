//! How deep a source may nest.
//!
//! `syn` calls itself once for each level of a source, has no limit, and ends
//! the process where the stack does. Levels are not brackets alone: each `!`
//! of `!!!a` is one, and each `return` of `return return a`. So the tokens
//! are weighed first, in a loop.
//!
//! A step down weighs what it takes of the stack, by measurement: about four
//! kilobytes for a bracket, down to a hundred bytes for a link of `a.b().c()`.
//! What lies side by side, such as the elements of a list, does not add up.

use proc_macro2::{Delimiter, Span, TokenStream, TokenTree, token_stream::IntoIter};

/// The weight a source may have. Everything below it is read in less than a
/// megabyte, which is all a wasm module has: `tests/stack.rs` reads the deepest
/// sources on one. Of 32,463 published sources, one
/// weighs more, a generated table.
pub(super) const MOST_WEIGHT: usize = 2560;

/// What a bracket weighs, and an angle bracket.
const BRACKET: usize = 24;
/// What an operator before its operand weighs, and a keyword that another
/// expression follows.
const PREFIX: usize = 16;
/// What an equals sign weighs. An assignment is a step, a comparison is not,
/// and this is light enough for a long line of comparisons.
const EQUALS: usize = 8;

/// The keywords that an expression, a pattern or a type follows.
const KEYWORDS: [&str; 11] = [
    "break", "const", "fn", "if", "let", "match", "move", "return", "unsafe", "while", "yield",
];

/// Where `tokens` weigh more than `most`, if anywhere.
pub(super) fn too_deep(tokens: TokenStream, most: usize) -> Option<Span> {
    let mut levels = vec![Level::new(tokens, 0)];
    while let Some(level) = levels.last_mut() {
        let Some(token) = level.tokens.next() else {
            levels.pop();
            continue;
        };
        // What a macro is given is not read here, and is weighed when it is.
        let given = level.last == Last::Macro;
        level.weigh(&token);
        let weight = (level.outer.saturating_add(level.weight))
            .saturating_add(level.angles.saturating_mul(BRACKET));
        if weight > most {
            return Some(token.span());
        }
        if let TokenTree::Group(group) = token
            && !given
        {
            levels.push(Level::new(group.stream(), weight.saturating_add(BRACKET)));
        }
    }
    None
}

/// The tokens of one pair of brackets.
struct Level {
    tokens: IntoIter,
    /// What everything around these brackets weighs.
    outer: usize,
    /// What the expression that is being read weighs.
    weight: usize,
    /// The angle brackets that are open. A comma inside one ends nothing.
    angles: usize,
    /// Whether these are the parameters of a closure, where a comma ends
    /// nothing either.
    parameters: bool,
    /// Whether the next brackets are those of an attribute.
    attribute: bool,
    last: Last,
}

/// What the last token was.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Last {
    /// Nothing, or a word that another expression follows.
    Start,
    /// The end of something an operator can follow.
    Operand,
    /// A block, after which a new statement may start.
    Block,
    /// An operator.
    Operator(char),
    /// The `!` of a macro.
    Macro,
}

impl Level {
    fn new(tokens: TokenStream, outer: usize) -> Self {
        Self {
            tokens: tokens.into_iter(),
            outer,
            weight: 0,
            angles: 0,
            parameters: false,
            attribute: false,
            last: Last::Start,
        }
    }

    /// Starts over, where an expression is done.
    fn ended(&mut self) {
        self.weight = 0;
        self.angles = 0;
    }

    /// Adds what `token` weighs.
    fn weigh(&mut self, token: &TokenTree) {
        // Attributes are read in a loop, and a page of documentation is one
        // attribute for each line.
        if self.attribute {
            self.attribute = !matches!(token, TokenTree::Group(_));
            return;
        }
        match token {
            TokenTree::Group(group) => {
                self.weight = self.weight.saturating_add(1);
                self.last = match group.delimiter() {
                    Delimiter::Brace => Last::Block,
                    _ => Last::Operand,
                };
            }
            TokenTree::Literal(_) => {
                self.weight = self.weight.saturating_add(1);
                self.last = Last::Operand;
            }
            TokenTree::Ident(word) => {
                if self.last == Last::Block && word != "else" && word != "as" {
                    self.ended();
                }
                let keyword = KEYWORDS.iter().any(|keyword| word == keyword);
                self.weight = self.weight.saturating_add(if keyword { PREFIX } else { 1 });
                // The name between `macro_rules!` and its rules.
                if self.last != Last::Macro {
                    self.last = if keyword { Last::Start } else { Last::Operand };
                }
            }
            TokenTree::Punct(mark) => self.mark(mark.as_char()),
        }
    }

    /// Adds what a punctuation mark weighs.
    fn mark(&mut self, mark: char) {
        let operand = matches!(self.last, Last::Operand | Last::Block);
        let prefix = if operand { 1 } else { PREFIX };
        match (mark, self.last) {
            ('#', last) => {
                self.attribute = true;
                if last == Last::Block {
                    self.ended();
                }
                return;
            }
            (';', _) | ('>', Last::Operator('=')) => {
                self.ended();
                self.parameters = false;
            }
            (',', _) if self.parameters => {}
            (',', _) => self.weight = 0,
            ('<', _) => self.angles = self.angles.saturating_add(1),
            ('>', Last::Operator('-')) => {}
            ('>', _) => self.angles = self.angles.saturating_sub(1),
            ('|', _) => {
                self.parameters = !operand && !self.parameters;
                self.weight = self.weight.saturating_add(prefix);
            }
            ('=', _) => self.weight = self.weight.saturating_add(EQUALS),
            ('!' | '-' | '*' | '&' | '\'', _) => self.weight = self.weight.saturating_add(prefix),
            _ => self.weight = self.weight.saturating_add(1),
        }
        self.last = match mark {
            '!' if self.last == Last::Operand => Last::Macro,
            '?' | '>' => Last::Operand,
            mark => Last::Operator(mark),
        };
    }
}
