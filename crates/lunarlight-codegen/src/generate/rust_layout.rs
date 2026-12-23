//! The lines rustfmt writes for what a schema sets the width of.
//!
//! A type's name, a field's and a name in the JSON are as long as a schema
//! makes them, so a line that holds one is as wide as it says. rustfmt
//! breaks a line wider than [`WIDTH`], and each of these is how it breaks
//! one, so that it finds nothing to change in a file a generator writes.
//!
//! Each is the layout of rustfmt's defaults in the 2024 edition. A width
//! is counted in characters, which is what rustfmt counts for every
//! character a terminal shows one column wide.

use std::cmp::Ordering;

use super::layout::width;

/// The columns rustfmt keeps a line within.
pub(super) const WIDTH: usize = 100;

/// The columns a tuple's elements may take on one line: rustfmt writes a
/// wider tuple with an element to a line, though the line has room.
pub(super) const TUPLE: usize = 60;

/// The columns a `derive` may take on one line: rustfmt keeps four of a
/// line's columns free of one.
pub(super) const DERIVE: usize = 96;

/// The columns a level is indented by.
const STEP: usize = 4;

/// A Rust type, as the parts rustfmt breaks it between.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Type {
    /// A type with no argument, written whole.
    Name(String),
    /// A type and its arguments, of which it has one at least.
    Generic(&'static str, Vec<Self>),
    /// A tuple of the elements, of which it has one at least.
    Tuple(Vec<Self>),
}

impl Type {
    /// `ty`, or nothing.
    pub(super) fn option(ty: Self) -> Self {
        Self::Generic("::std::option::Option", vec![ty])
    }

    /// The type on one line.
    pub(super) fn flat(&self) -> String {
        match self {
            Self::Name(name) => name.clone(),
            Self::Generic(head, arguments) => format!("{head}<{}>", joined(arguments)),
            // A tuple of one element is told from that element in brackets
            // by its comma.
            Self::Tuple(elements) if elements.len() == 1 => format!("({},)", joined(elements)),
            Self::Tuple(elements) => format!("({})", joined(elements)),
        }
    }

    /// The parts rustfmt writes one to a line where it breaks the type:
    /// none where it is a name.
    fn parts(&self) -> &[Self] {
        match self {
            Self::Name(_) => &[],
            Self::Generic(_, parts) | Self::Tuple(parts) => parts,
        }
    }

    /// Whether no tuple in the type is wider than rustfmt writes one on a
    /// line.
    fn tight(&self) -> bool {
        let wide = match self {
            Self::Tuple(elements) if elements.len() > 1 => width(&joined(elements)) > TUPLE,
            _ => false,
        };
        !wide && self.parts().iter().all(Self::tight)
    }
}

/// `types` on one line, a comma between each two.
fn joined(types: &[Type]) -> String {
    let flat: Vec<String> = types.iter().map(Type::flat).collect();
    flat.join(", ")
}

/// `count` spaces.
fn spaces(count: usize) -> String {
    " ".repeat(count)
}

/// How rustfmt lays out what is indented by a number of levels.
#[derive(Debug, Clone, Copy)]
pub(super) struct Layout {
    /// The columns the first line of it is indented by.
    depth: usize,
}

impl Layout {
    /// The layout of what is `levels` deep.
    pub(super) const fn at(levels: usize) -> Self {
        Self {
            depth: levels.saturating_mul(STEP),
        }
    }

    /// The lines of `ty` and `suffix` after it. The first starts at the
    /// column `offset`, and is written without what leads it there; each
    /// other is indented by `indent` and more, on top of the layout's own.
    fn lines(self, ty: &Type, indent: usize, offset: usize, suffix: &str) -> Vec<String> {
        let flat = ty.flat();
        let fits = offset
            .saturating_add(width(&flat))
            .saturating_add(width(suffix))
            <= WIDTH;
        if (fits && ty.tight()) || ty.parts().is_empty() {
            return vec![format!("{flat}{suffix}")];
        }
        let (mut opened, mut closed) = match ty {
            Type::Generic(head, _) => (format!("{head}<"), ">".to_owned()),
            Type::Name(_) | Type::Tuple(_) => ("(".to_owned(), ")".to_owned()),
        };
        // A tuple that is all a type holds opens on that type's line and
        // closes on its last, and a tuple of one element takes its comma
        // there.
        let mut within = ty;
        while let [only @ Type::Tuple(_)] = within.parts() {
            let comma = if matches!(within, Type::Tuple(_)) {
                ","
            } else {
                ""
            };
            closed = format!("){comma}{closed}");
            opened.push('(');
            within = only;
        }
        let deeper = indent.saturating_add(STEP);
        let mut lines = vec![opened];
        for part in within.parts() {
            let inner = self.lines(part, deeper, self.depth.saturating_add(deeper), ",");
            let mut inner = inner.into_iter();
            if let Some(first) = inner.next() {
                lines.push(format!("{}{first}", spaces(deeper)));
            }
            lines.extend(inner);
        }
        lines.push(format!("{}{closed}{suffix}", spaces(indent)));
        lines
    }

    /// Whether each of `lines` is within the width, the first of them
    /// starting at the column `offset`.
    fn fits(self, lines: &[String], offset: usize) -> bool {
        let mut starts = offset;
        for line in lines {
            if starts.saturating_add(width(line)) > WIDTH {
                return false;
            }
            starts = self.depth;
        }
        true
    }

    /// `lead`, which ends in a `:` or a `=`, then `ty` and `suffix`: a
    /// field, or a type alias.
    ///
    /// rustfmt writes the type after `lead` where it fits there. Where it
    /// does not, the type is written whole on the line below where it fits
    /// that, and broken after `lead` where it does not: below `lead` only
    /// where `lead` leaves no room to open it. A type no layout brings
    /// within the width is left on its line, as rustfmt leaves it.
    pub(super) fn assigned(self, lead: &str, ty: &Type, suffix: &str) -> Vec<String> {
        let after = self.depth.saturating_add(width(lead)).saturating_add(1);
        let beside = self.lines(ty, 0, after, suffix);
        let beside_fits = self.fits(&beside, after);
        if beside.len() == 1 && beside_fits {
            return vec![format!("{lead} {}", beside.concat())];
        }
        let under = self.depth.saturating_add(STEP);
        let below = self.lines(ty, STEP, under, suffix);
        if self.fits(&below, under) && (!beside_fits || below.len() == 1) {
            let mut lines = vec![lead.to_owned()];
            lines.extend(indented(below));
            return lines;
        }
        if beside_fits {
            return led(&format!("{lead} "), beside);
        }
        vec![format!("{lead} {}{suffix}", ty.flat())]
    }

    /// The variant `name` of an enum, which holds `ty`.
    ///
    /// rustfmt writes what a variant holds on the line below its name
    /// where the variant is too wide for a line, and leaves a variant no
    /// layout brings within the width as it is.
    pub(super) fn variant(self, name: &str, ty: &Type) -> Vec<String> {
        let whole = format!("{name}({}),", ty.flat());
        if self.depth.saturating_add(width(&whole)) <= WIDTH && ty.tight() {
            return vec![whole];
        }
        let under = self.depth.saturating_add(STEP);
        let mut lines = vec![format!("{name}(")];
        lines.extend(indented(self.lines(ty, STEP, under, ",")));
        lines.push("),".to_owned());
        if self.fits(&lines, self.depth) {
            lines
        } else {
            vec![whole]
        }
    }

    /// The struct `name` of the one field `ty`, which has no name.
    ///
    /// rustfmt writes the field on a line of its own where the struct is
    /// too wide for one, a column wider than any other line may be, and
    /// two spaces after its `pub` where the type is broken. A struct no
    /// layout brings within the width is left as it is.
    pub(super) fn wrapped(self, name: &str, ty: &Type) -> Vec<String> {
        let whole = format!("pub struct {name}(pub {});", ty.flat());
        if self.depth.saturating_add(width(&whole)) <= WIDTH && ty.tight() {
            return vec![whole];
        }
        let under = self.depth.saturating_add(STEP);
        let opened = format!("pub struct {name}(");
        let field = "pub ";
        // The one line the field may be: a column wider than the width.
        let roomy = under.saturating_add(width(field)).saturating_sub(1);
        let unbroken = self.lines(ty, STEP, roomy, ",");
        if unbroken.len() == 1 {
            if self.fits(&unbroken, roomy) {
                return vec![
                    opened,
                    format!("{}{field}{}", spaces(STEP), unbroken.concat()),
                    ");".to_owned(),
                ];
            }
            return vec![whole];
        }
        let after = under.saturating_add(width(field)).saturating_add(1);
        let broken = self.lines(ty, STEP, after, ",");
        let mut lines = vec![opened];
        lines.extend(led(&format!("{}{field} ", spaces(STEP)), broken));
        lines.push(");".to_owned());
        if self.fits(&lines, self.depth) {
            lines
        } else {
            vec![whole]
        }
    }

    /// The attribute `#[serde(said)]`, on what is of `kind`.
    ///
    /// rustfmt writes what an attribute too wide for a line says on a line
    /// of its own, whether or not it fits there.
    pub(super) fn attribute(self, said: &str, kind: Attributed) -> Vec<String> {
        let whole = format!("#[serde({said})]");
        if self.depth.saturating_add(width(&whole)) <= kind.width() {
            return vec![whole];
        }
        vec![
            "#[serde(".to_owned(),
            format!("{}{said}", spaces(STEP)),
            ")]".to_owned(),
        ]
    }
}

/// What an attribute is on, which says how wide rustfmt lets it be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Attributed {
    /// A type, or a variant of an enum.
    Item,
    /// A field of a struct, whose attribute rustfmt keeps a column free
    /// after.
    Field,
}

impl Attributed {
    /// The columns an attribute on it may reach.
    const fn width(self) -> usize {
        match self {
            Self::Item => WIDTH,
            Self::Field => WIDTH.saturating_sub(1),
        }
    }
}

/// `lines`, the first of them indented a level: each other is indented
/// already.
fn indented(lines: Vec<String>) -> Vec<String> {
    led(&spaces(STEP), lines)
}

/// `lines`, the first of them after `lead`.
fn led(lead: &str, lines: Vec<String>) -> Vec<String> {
    let mut lines = lines.into_iter();
    let mut after: Vec<String> = lines
        .next()
        .map(|first| format!("{lead}{first}"))
        .into_iter()
        .collect();
    after.extend(lines);
    after
}

/// A `derive` of `traits`: on one line where it is no wider than
/// [`DERIVE`], the traits on a line of their own where they fit one, and
/// one to a line where they do not. The comma after the traits on a line
/// of their own is a column rustfmt does not count.
pub(super) fn derive(traits: &[&str]) -> Vec<String> {
    let together = traits.join(", ");
    let whole = format!("#[derive({together})]");
    if width(&whole) <= DERIVE {
        return vec![whole];
    }
    if STEP.saturating_add(width(&together)) <= WIDTH {
        return vec![
            "#[derive(".to_owned(),
            format!("{}{together},", spaces(STEP)),
            ")]".to_owned(),
        ];
    }
    let mut lines = vec!["#[derive(".to_owned()];
    lines.extend(traits.iter().map(|name| format!("{}{name},", spaces(STEP))));
    lines.push(")]".to_owned());
    lines
}

/// The order rustfmt puts two modules in where each is the path of a
/// `use`.
///
/// It reads a run of digits as the number it writes, so that `a2` is
/// before `a10`, and of two runs of one number the one with more zeros
/// before it is first. A `_` is before every other character, a name is
/// after each name it begins with, and any other two characters are in the
/// order of their bytes.
pub(super) fn version(one: &str, other: &str) -> Ordering {
    let mut others = parts(other);
    let mut zeros = Ordering::Equal;
    // A part is taken from each name at every turn, so the turns are as
    // many as the shorter name has parts.
    for part in parts(one) {
        let Some(other_part) = others.next() else {
            return Ordering::Greater;
        };
        let by = if numbered(part) && numbered(other_part) {
            let (number, other_number) = (unpadded(part), unpadded(other_part));
            number
                .len()
                .cmp(&other_number.len())
                .then_with(|| number.cmp(other_number))
        } else {
            lettered(part, other_part)
        };
        if by != Ordering::Equal {
            return by;
        }
        // Two parts that are equal and of two lengths are one number, and
        // the first such two decide where nothing else does.
        if zeros == Ordering::Equal {
            zeros = other_part.len().cmp(&part.len());
        }
    }
    if others.next().is_some() {
        Ordering::Less
    } else {
        zeros
    }
}

/// The parts of `name` that are compared one by one: each run of digits,
/// and each other byte.
fn parts(name: &str) -> impl Iterator<Item = &[u8]> {
    name.as_bytes()
        .chunk_by(|one, next| one.is_ascii_digit() && next.is_ascii_digit())
}

/// Whether `part` is a run of digits.
fn numbered(part: &[u8]) -> bool {
    part.first().is_some_and(u8::is_ascii_digit)
}

/// The order of two parts that are not both numbers, by the byte each
/// starts with: `_` first, and the rest as bytes are.
fn lettered(one: &[u8], other: &[u8]) -> Ordering {
    let (byte, other_byte) = (one.first(), other.first());
    if byte == other_byte {
        return Ordering::Equal;
    }
    match (byte, other_byte) {
        (Some(b'_'), _) => Ordering::Less,
        (_, Some(b'_')) => Ordering::Greater,
        _ => byte.cmp(&other_byte),
    }
}

/// `run` without the zeros it begins with.
fn unpadded(run: &[u8]) -> &[u8] {
    let start = run
        .iter()
        .position(|byte| *byte != b'0')
        .unwrap_or(run.len());
    run.get(start..).unwrap_or_default()
}

#[cfg(test)]
mod tests;
