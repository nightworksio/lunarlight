//! Reading past an error.
//!
//! `syn` reads a source whole or not at all. One that it does not read is
//! split into its statements, and one of those that it does not read is
//! searched for the blocks inside it.

use proc_macro2::{Delimiter, Span, TokenStream, TokenTree};
use syn::parse::{ParseStream, Parser};
use syn::spanned::Spanned;
use syn::visit::Visit;
use syn::{Attribute, Block, Stmt};

use super::{DEPTH, Reader, SYNTAX, TOKEN, depth};
use crate::{Error, Reason};

/// How many blocks an error is followed into. Each one reads what is in it
/// again, and an error deeper than this says no more than where it is.
const FOLLOWED: usize = 8;

impl Reader<'_> {
    /// Reads the source, with whatever errors it has.
    pub(super) fn recovered(&mut self) {
        let source = self.source;
        if let Ok(tokens) = source.parse() {
            self.tokens(tokens);
            return;
        }
        // One bracket that is never closed leaves no tokens at all. In a
        // source as it is formatted, what is declared ends with a brace at
        // the start of a line, and the next declaration is whole again.
        let mut end = 0_usize;
        for line in source.split_inclusive('\n') {
            end = end.saturating_add(line.len());
            if line.starts_with('}') || end == source.len() {
                let part = source.get(self.base..end).unwrap_or_default();
                match part.parse::<TokenStream>() {
                    Ok(tokens) => self.tokens(tokens),
                    Err(error) => {
                        let at = self.at(error.span());
                        let reason = Reason::Parser(error.to_string());
                        self.facts.errors.push(Error {
                            code: TOKEN,
                            reason,
                            at,
                        });
                    }
                }
                self.base = end;
            }
        }
    }

    /// Reads the statements `tokens` are.
    fn tokens(&mut self, tokens: TokenStream) {
        let mut waiting = vec![(tokens, 0)];
        while let Some((tokens, followed)) = waiting.pop() {
            let (code, reason, span) = match depth::too_deep(tokens.clone(), depth::MOST) {
                Some(span) => (DEPTH, Reason::TooDeep, span),
                None => match statements.parse2(tokens.clone()) {
                    Ok(read) => {
                        self.statements(&read);
                        continue;
                    }
                    Err(error) => (SYNTAX, Reason::Parser(error.to_string()), error.span()),
                },
            };
            let mut inside: Vec<_> = split(tokens.clone())
                .into_iter()
                .map(|statement| (statement, followed))
                .collect();
            if let [_] = inside.as_slice() {
                self.error(code, reason, span, &tokens);
                inside = blocks(tokens, followed);
            }
            // The last one waiting is read first.
            waiting.extend(inside.into_iter().rev());
        }
    }

    /// Keeps the error in a statement, unless the last one is not before the
    /// statement. An error in a block is the first error in everything around
    /// the block, and those are read before it.
    fn error(&mut self, code: &'static str, reason: Reason, span: Span, tokens: &TokenStream) {
        let whole = self.at(tokens.span());
        // What is missing at the end is nowhere, to the parser.
        let at = if span.byte_range().is_empty() {
            self.lines.locate(whole.end..whole.end)
        } else {
            self.at(span)
        };
        let known = |last: &Error| whole.start <= last.at.start;
        if !self.facts.errors.last().is_some_and(known) {
            self.facts.errors.push(Error { code, reason, at });
        }
    }

    /// Reads the attributes of a source and its statements.
    fn statements(&mut self, (attributes, statements): &(Vec<Attribute>, Vec<Stmt>)) {
        self.attributes(attributes);
        for statement in statements {
            self.visit_stmt(statement);
        }
    }
}

/// The attributes of a source or a block, and its statements. Everything a
/// source declares is a statement too.
fn statements(input: ParseStream<'_>) -> syn::Result<(Vec<Attribute>, Vec<Stmt>)> {
    Ok((Attribute::parse_inner(input)?, Block::parse_within(input)?))
}

/// The statements of `tokens`, by how a statement ends: with a semicolon, or
/// with a block that a new word follows.
fn split(tokens: TokenStream) -> Vec<TokenStream> {
    let mut all = Vec::new();
    let mut statement = Vec::new();
    let mut block = false;
    for token in tokens {
        let begins = match &token {
            TokenTree::Ident(word) => word != "else" && word != "as",
            TokenTree::Punct(mark) => mark.as_char() == '#',
            _ => false,
        };
        if block && begins {
            all.push(std::mem::take(&mut statement));
        }
        block = matches!(&token, TokenTree::Group(group) if group.delimiter() == Delimiter::Brace);
        let ends = matches!(&token, TokenTree::Punct(mark) if mark.as_char() == ';');
        statement.push(token);
        if ends {
            all.push(std::mem::take(&mut statement));
        }
    }
    if !statement.is_empty() {
        all.push(statement);
    }
    all.into_iter().map(TokenStream::from_iter).collect()
}

/// The blocks inside a statement, unless too many have been followed.
fn blocks(tokens: TokenStream, followed: usize) -> Vec<(TokenStream, usize)> {
    let block = |token| match token {
        TokenTree::Group(group) if followed < FOLLOWED => {
            Some((group.stream(), followed.saturating_add(1)))
        }
        _ => None,
    };
    tokens.into_iter().filter_map(block).collect()
}
