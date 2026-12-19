//! Fenced code at the top of a document, whose lines open no table.
//!
//! A fence at the start of its line, with nothing before it, stands in no
//! container: no line that starts so continues one. Where it opens a block
//! for certain, every line after it is code until its closing fence, as no
//! container opens within code. A fence is taken to open one only where
//! nothing before it may hold it instead: an HTML block that may be open,
//! a fence that may be, or MDX, whose tags and expressions hold lines of
//! their own. Past a fence that may open a block and is not known to, no
//! later one is taken to: which lines are code is then the parser's to
//! say, and every line is read as one that may be a table's.

use markdown::Constructs;

use crate::guard::open::{BLOCKS, block, closes, fence};
use crate::line;

/// What is known of the fences after the lines read so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fence {
    /// None is open.
    Closed,
    /// One is open for certain, made of this character, this many times.
    Open(u8, usize),
    /// One may be open that is not known to be, and no later one is told.
    Loose,
}

/// What is known of fenced code after the lines read so far.
pub(super) struct Code {
    /// Whether a fence can open a block for certain: where the parser
    /// reads fences, and no MDX or math, whose blocks hold lines too.
    told: bool,
    /// Whether HTML blocks are read.
    html: bool,
    /// What is known of the fences so far.
    fence: Fence,
    /// Whether a line since the last blank one starts with `<`: an HTML
    /// block that ends at a blank line may be open.
    tagged: bool,
    /// Each kind of HTML block that ends at its own mark and may be open.
    blocks: [bool; BLOCKS],
}

impl Code {
    pub(super) const fn new(constructs: &Constructs) -> Self {
        let mdx = constructs.mdx_esm || constructs.mdx_expression_flow || constructs.mdx_jsx_flow;
        Self {
            told: constructs.code_fenced && !mdx && !constructs.math_flow,
            html: constructs.html_flow,
            fence: Fence::Closed,
            tagged: false,
            blocks: [false; BLOCKS],
        }
    }

    /// Whether `content`, a line's, is within the fence open for certain,
    /// its closing fence included. A closing fence that is indented closes
    /// it only where it is indented by less than four, which is not told
    /// here, so the fence is then taken to be closed, and may be open.
    pub(super) fn within(&mut self, content: &str) -> bool {
        let Fence::Open(mark, length) = self.fence else {
            return false;
        };
        let inner = content.trim_start_matches([' ', '\t']);
        let run = inner.bytes().take_while(|byte| *byte == mark).count();
        if run >= length && line::blank(inner.get(run..).unwrap_or_default()) {
            self.fence = if inner.len() == content.len() {
                Fence::Closed
            } else {
                Fence::Loose
            };
        }
        true
    }

    /// Reads a line that is not within the fence, `rest` what follows the
    /// markers it may start with, and says whether it opens a block of
    /// code for certain.
    pub(super) fn read(&mut self, content: &str, rest: &str) -> bool {
        if line::blank(content) {
            self.tagged = false;
            return false;
        }
        let opens = self.told.then(|| fence(rest)).flatten();
        let held = self.tagged || self.blocks.iter().any(|open| *open);
        if self.html {
            for (kind, open) in self.blocks.iter_mut().enumerate() {
                *open &= !closes(kind, rest);
            }
            if let Some((kind, after)) = block(rest)
                && !closes(kind, after)
                && let Some(open) = self.blocks.get_mut(kind)
            {
                *open = true;
            }
            self.tagged |= rest.starts_with('<');
        }
        let Some((mark, length)) = opens else {
            return false;
        };
        if self.fence == Fence::Loose || held || rest.len() != content.len() {
            self.fence = Fence::Loose;
            return false;
        }
        self.fence = Fence::Open(mark, length);
        true
    }
}
