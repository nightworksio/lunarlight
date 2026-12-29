//! `pattern` and `patternProperties`: a regular expression searched for in
//! a text, in time linear in the text.
//!
//! A pattern is a stranger's as often as a value is, and a backtracking
//! engine given `(a+)+$` and a long text of `a`s ends in a minute or never.
//! So a pattern is read into instructions once and searched for with every
//! possible place in it at once, one character of the text at a time,
//! which no pattern can make slower than its cost times the characters:
//! one for each instruction, and for a class one for each of its ranges,
//! which a character is tested against in turn. The TypeScript package
//! carries the same machine rather than asking `RegExp`, so a pattern
//! matches the same texts in both.
//!
//! A character is a Unicode code point, as with ECMA-262's `u` flag, and
//! `\d`, `\w` and `\b` are ASCII's, `\s` ECMA-262's white space and line
//! ends, and `.` any character but a line end.

mod parse;

use std::sync::Arc;

use parse::{Node, parse};

/// Why a pattern is not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refused {
    /// It is not a regular expression, or uses a part that is not taken.
    Pattern,
    /// It compiles to more instructions than the limit.
    TooLarge,
}

/// A place between two characters that a pattern asks about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Assertion {
    /// The start of the text.
    Start,
    /// The end of the text.
    End,
    /// Between a word character and one that is not, or the start or the
    /// end of the text and a word character.
    Word,
    /// Anywhere [`Assertion::Word`] is not.
    NotWord,
}

/// The last code point.
const LAST: u32 = 0x10_ffff;

/// A set of characters, as ranges in order that neither overlap nor touch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Class {
    ranges: Vec<(u32, u32)>,
}

/// ECMA-262's white space and line terminators, which `\s` names.
const SPACES: [(u32, u32); 10] = [
    (0x09, 0x0d),
    (0x20, 0x20),
    (0xa0, 0xa0),
    (0x1680, 0x1680),
    (0x2000, 0x200a),
    (0x2028, 0x2029),
    (0x202f, 0x202f),
    (0x205f, 0x205f),
    (0x3000, 0x3000),
    (0xfeff, 0xfeff),
];

/// The line terminators, which `.` does not match.
const LINE_ENDS: [(u32, u32); 3] = [(0x0a, 0x0a), (0x0d, 0x0d), (0x2028, 0x2029)];

/// ASCII's word characters, which `\w` and `\b` name.
const WORD: [(u32, u32); 4] = [(0x30, 0x39), (0x41, 0x5a), (0x5f, 0x5f), (0x61, 0x7a)];

impl Class {
    /// The ranges, in order, merged where they overlap or touch.
    pub(crate) fn of(mut ranges: Vec<(u32, u32)>) -> Self {
        ranges.sort_unstable();
        let mut merged: Vec<(u32, u32)> = Vec::with_capacity(ranges.len());
        for (low, high) in ranges {
            match merged.last_mut() {
                Some(last) if low <= last.1.saturating_add(1) => last.1 = last.1.max(high),
                _ => merged.push((low, high)),
            }
        }
        Self { ranges: merged }
    }

    /// The one character `one`.
    pub(crate) fn one(one: u32) -> Self {
        Self {
            ranges: vec![(one, one)],
        }
    }

    /// Every character but a line end, which `.` matches.
    pub(crate) fn dot() -> Self {
        Self::of(LINE_ENDS.to_vec()).complement()
    }

    /// The set `\d`, `\D`, `\w`, `\W`, `\s` or `\S` names, by the letter
    /// after the backslash.
    pub(crate) fn escaped(letter: char) -> Option<Self> {
        let (ranges, negated): (&[(u32, u32)], bool) = match letter {
            'd' => (&[(0x30, 0x39)], false),
            'D' => (&[(0x30, 0x39)], true),
            'w' => (&WORD, false),
            'W' => (&WORD, true),
            's' => (&SPACES, false),
            'S' => (&SPACES, true),
            _ => return None,
        };
        let class = Self::of(ranges.to_vec());
        Some(if negated { class.complement() } else { class })
    }

    /// Every character it does not hold.
    pub(crate) fn complement(&self) -> Self {
        let mut ranges = Vec::with_capacity(self.ranges.len().saturating_add(1));
        let mut next: u32 = 0;
        let mut ended = false;
        for (low, high) in &self.ranges {
            if *low > next {
                ranges.push((next, low.saturating_sub(1)));
            }
            if *high >= LAST {
                ended = true;
                break;
            }
            next = high.saturating_add(1);
        }
        if !ended {
            ranges.push((next, LAST));
        }
        Self { ranges }
    }

    /// Its ranges.
    pub(crate) fn ranges(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.ranges.iter().copied()
    }

    /// Whether it holds `one`.
    fn holds(&self, one: u32) -> bool {
        self.ranges
            .iter()
            .any(|(low, high)| *low <= one && one <= *high)
    }
}

/// One instruction of a compiled pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Instruction {
    /// One character of the class at this index.
    Class(usize),
    /// Go on at both.
    Split(usize, usize),
    /// Go on there.
    Jump(usize),
    /// Go on only where the place is so.
    Assert(Assertion),
    /// The pattern is found.
    Match,
}

/// A pattern compiled into instructions.
///
/// A repeated part is written once for each repetition, and a class in it
/// is shared by each, not copied: a class is as large as the pattern that
/// writes it, and a copy for each of a thousand repetitions would hold a
/// thousand times the pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Regex {
    program: Vec<Instruction>,
    classes: Vec<Arc<Class>>,
}

impl Regex {
    /// `pattern`, read and compiled into at most `most` instructions.
    pub(crate) fn new(pattern: &str, most: usize) -> Result<Self, Refused> {
        let node = parse(pattern).map_err(|_| Refused::Pattern)?;
        let mut compiler = Compiler {
            regex: Self {
                program: Vec::new(),
                classes: Vec::new(),
            },
            most,
            repeats: 0,
        };
        compiler.compile(&node)?;
        compiler.push(Instruction::Match)?;
        Ok(compiler.regex)
    }

    /// The work a search does for each character of a text: one for each
    /// instruction, and for a class one for each of its ranges, which a
    /// character is tested against in turn. A class of many ranges is one
    /// instruction, so the instructions alone would not bound the search.
    pub(crate) fn cost(&self) -> usize {
        self.program.iter().fold(0_usize, |cost, instruction| {
            let one = match instruction {
                Instruction::Class(class) => self
                    .classes
                    .get(*class)
                    .map_or(1, |class| class.ranges.len().max(1)),
                _ => 1,
            };
            cost.saturating_add(one)
        })
    }

    /// Whether the pattern is found anywhere in `text`.
    pub(crate) fn search(&self, text: &str) -> bool {
        let chars: Vec<char> = text.chars().collect();
        let size = self.program.len();
        let mut current: Vec<(usize, usize)> = Vec::new();
        let mut next: Vec<(usize, usize)> = Vec::new();
        let mut seen = vec![false; size];
        let mut seen_next = vec![false; size];
        for at in 0..=chars.len() {
            if self.add(&mut current, &mut seen, 0, at, &chars) {
                return true;
            }
            let Some(one) = chars.get(at) else {
                break;
            };
            for (pc, class) in &current {
                let holds = self
                    .classes
                    .get(*class)
                    .is_some_and(|class| class.holds(u32::from(*one)));
                if holds
                    && self.add(
                        &mut next,
                        &mut seen_next,
                        pc.saturating_add(1),
                        at.saturating_add(1),
                        &chars,
                    )
                {
                    return true;
                }
            }
            current.clear();
            seen.fill(false);
            std::mem::swap(&mut current, &mut next);
            std::mem::swap(&mut seen, &mut seen_next);
        }
        false
    }

    /// Every instruction reached from `pc` at the place `at` without taking
    /// a character, added to `list` with its class where it takes one. True
    /// where the pattern is found on the way.
    fn add(
        &self,
        list: &mut Vec<(usize, usize)>,
        seen: &mut [bool],
        pc: usize,
        at: usize,
        chars: &[char],
    ) -> bool {
        let mut waiting = vec![pc];
        while let Some(pc) = waiting.pop() {
            // `seen` has a mark for each instruction, and every jump of the
            // program lands on one of them.
            let instruction = match (seen.get_mut(pc), self.program.get(pc)) {
                (Some(mark), Some(instruction)) if !*mark => {
                    *mark = true;
                    instruction
                }
                _ => continue,
            };
            match instruction {
                Instruction::Class(class) => list.push((pc, *class)),
                Instruction::Split(first, second) => {
                    waiting.push(*second);
                    waiting.push(*first);
                }
                Instruction::Jump(to) => waiting.push(*to),
                Instruction::Assert(assertion) => {
                    if holds(*assertion, at, chars) {
                        waiting.push(pc.saturating_add(1));
                    }
                }
                Instruction::Match => return true,
            }
        }
        false
    }
}

/// Whether `assertion` is so at the place `at` of `chars`.
fn holds(assertion: Assertion, at: usize, chars: &[char]) -> bool {
    let word =
        |one: Option<&char>| one.is_some_and(|one| one.is_ascii_alphanumeric() || *one == '_');
    let before = at.checked_sub(1).and_then(|before| chars.get(before));
    let boundary = word(before) != word(chars.get(at));
    match assertion {
        Assertion::Start => at == 0,
        Assertion::End => at == chars.len(),
        Assertion::Word => boundary,
        Assertion::NotWord => !boundary,
    }
}

/// What compiles a read pattern, within its limit.
struct Compiler {
    regex: Regex,
    most: usize,
    /// How many times a repeated part has been written, held to the same
    /// limit: a part that compiles to nothing, `(){1000000}`, would
    /// otherwise be written for ever at no cost.
    repeats: usize,
}

impl Compiler {
    /// `instruction`, added, and where it is.
    fn push(&mut self, instruction: Instruction) -> Result<usize, Refused> {
        if self.regex.program.len() >= self.most {
            return Err(Refused::TooLarge);
        }
        self.regex.program.push(instruction);
        Ok(self.regex.program.len().saturating_sub(1))
    }

    /// One more repetition written.
    fn repeat(&mut self) -> Result<(), Refused> {
        self.repeats = self.repeats.saturating_add(1);
        if self.repeats > self.most {
            return Err(Refused::TooLarge);
        }
        Ok(())
    }

    /// The instruction at `at`, put in place of the one written there.
    fn set(&mut self, at: usize, instruction: Instruction) {
        if let Some(slot) = self.regex.program.get_mut(at) {
            *slot = instruction;
        }
    }

    /// Where the next instruction goes.
    fn here(&self) -> usize {
        self.regex.program.len()
    }

    fn compile(&mut self, node: &Node) -> Result<(), Refused> {
        match node {
            Node::Class(class) => {
                let index = self.regex.classes.len();
                self.push(Instruction::Class(index))?;
                self.regex.classes.push(Arc::clone(class));
            }
            Node::Assert(assertion) => {
                self.push(Instruction::Assert(*assertion))?;
            }
            Node::Concat(nodes) => {
                for node in nodes {
                    self.compile(node)?;
                }
            }
            Node::Alternate(nodes) => {
                let mut jumps = Vec::new();
                let last = nodes.len().saturating_sub(1);
                for (at, node) in nodes.iter().enumerate() {
                    if at == last {
                        self.compile(node)?;
                        break;
                    }
                    let split = self.push(Instruction::Split(0, 0))?;
                    self.compile(node)?;
                    jumps.push(self.push(Instruction::Jump(0))?);
                    let other = self.here();
                    self.set(split, Instruction::Split(split.saturating_add(1), other));
                }
                let end = self.here();
                for jump in jumps {
                    self.set(jump, Instruction::Jump(end));
                }
            }
            Node::Repeat { node, least, most } => {
                for _ in 0..*least {
                    self.repeat()?;
                    self.compile(node)?;
                }
                match most {
                    None => {
                        let split = self.push(Instruction::Split(0, 0))?;
                        self.compile(node)?;
                        self.push(Instruction::Jump(split))?;
                        let end = self.here();
                        self.set(split, Instruction::Split(split.saturating_add(1), end));
                    }
                    Some(most) => {
                        let mut splits = Vec::new();
                        for _ in *least..*most {
                            self.repeat()?;
                            splits.push(self.push(Instruction::Split(0, 0))?);
                            self.compile(node)?;
                        }
                        let end = self.here();
                        for split in splits {
                            self.set(split, Instruction::Split(split.saturating_add(1), end));
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
