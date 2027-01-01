//! The lines Prettier writes for what a schema sets the width of.
//!
//! A type's name, a member's and a word of a set are as long as a schema
//! makes them, so a line that holds one is as wide as it says. Prettier
//! breaks a line wider than [`WIDTH`], and this is how it breaks one, so
//! that it finds nothing to change in a file a generator writes.
//!
//! It is the layout of Prettier's defaults. A type nested deeper than a
//! schema's types commonly are is laid out by rules this does not hold,
//! so a line of one that is too wide is written under [`IGNORE`], which
//! tells Prettier to leave it.

use super::layout::width;

/// The columns Prettier keeps a line within.
pub(super) const WIDTH: usize = 80;

/// The columns a level is indented by.
const STEP: usize = 2;

/// The comment that tells Prettier to leave what follows as it is.
pub(super) const IGNORE: &str = "// prettier-ignore";

/// A TypeScript type, as the parts Prettier breaks it between.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Type {
    /// A name, a keyword or a literal, written whole.
    Atom(String),
    /// One of the types, of which it has two at least.
    Union(Vec<Self>),
    /// An object of any key, each value of the type.
    Map(Box<Self>),
    /// An array of the type.
    List(Box<Self>),
    /// An array of an element for each of the types.
    Tuple(Vec<Self>),
    /// A secret of the type, by the name of the class that holds it.
    Secret(&'static str, Box<Self>),
}

impl Type {
    /// The type written as `text`.
    pub(super) fn atom(text: &str) -> Self {
        Self::Atom(text.to_owned())
    }

    /// One of `members`: the members of each that is a union itself, since
    /// one within another is written as one, and the member alone where
    /// there is one.
    pub(super) fn union(members: Vec<Self>) -> Self {
        let mut all = Vec::with_capacity(members.len());
        for member in members {
            match member {
                Self::Union(within) => all.extend(within),
                other => all.push(other),
            }
        }
        match <[Self; 1]>::try_from(all) {
            Ok([only]) => only,
            Err(all) => Self::Union(all),
        }
    }

    /// The type on one line.
    pub(super) fn flat(&self) -> String {
        match self {
            Self::Atom(text) => text.clone(),
            Self::Union(members) => {
                let flat: Vec<String> = members.iter().map(Self::flat).collect();
                flat.join(" | ")
            }
            Self::Map(value) => format!("{{ [key: string]: {} }}", value.flat()),
            // A union is bracketed, so that the array is of it and not of
            // its last member; Prettier takes the brackets off any other.
            Self::List(item) if matches!(**item, Self::Union(_)) => format!("({})[]", item.flat()),
            Self::List(item) => format!("{}[]", item.flat()),
            Self::Tuple(elements) => {
                let flat: Vec<String> = elements.iter().map(Self::flat).collect();
                format!("[{}]", flat.join(", "))
            }
            Self::Secret(head, inner) => format!("{head}<{}>", inner.flat()),
        }
    }

    /// Whether the type is written whole, as a secret of a type is that is
    /// written whole itself.
    fn whole(&self) -> bool {
        match self {
            Self::Secret(_, inner) => inner.whole(),
            other => matches!(other, Self::Atom(_)),
        }
    }

    /// Whether the type is written whole, or is an array of one that is:
    /// what Prettier never breaks.
    fn simple(&self) -> bool {
        match self {
            Self::List(item) => item.whole(),
            other => other.whole(),
        }
    }

    /// Whether a union holds the type on a line: it is simple, or an
    /// object or a tuple of what is.
    fn inline(&self) -> bool {
        match self {
            Self::Map(value) => value.simple(),
            Self::Tuple(elements) => elements.iter().all(Self::simple),
            other => other.simple(),
        }
    }

    /// Whether Prettier breaks nowhere within the type: it is simple, or
    /// is one type written whole and `null`, which Prettier keeps on a
    /// line however wide the two are.
    fn unbreakable(&self) -> bool {
        match self {
            Self::Union(members) => {
                let mut held = members.iter().filter(|member| !member.null());
                held.next().is_some_and(Self::whole) && held.next().is_none()
            }
            other => other.simple(),
        }
    }

    /// Whether the type is `null`.
    fn null(&self) -> bool {
        matches!(self, Self::Atom(text) if text == "null")
    }
}

/// `line`, a level deeper.
fn deeper(line: &str) -> String {
    format!("{}{line}", " ".repeat(STEP))
}

/// What a line is of, which says where Prettier breaks one too wide to
/// break within.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stated {
    /// A type alias, whose type Prettier writes on the line below.
    Alias,
    /// A member of an interface, which Prettier leaves on its line.
    Member,
    /// A member of any key, whose brackets Prettier breaks within where
    /// it breaks nothing else, by a rule this does not hold.
    Index,
    /// A member whose name is written in brackets, which no layout is
    /// held for where it is too wide.
    Computed,
}

/// `lead`, which ends in a `=` or a `:`, then `ty` and a `;`, written
/// `levels` deep: a type alias, or a member of an interface.
///
/// Where Prettier's layout of it is not one of those this holds, the line
/// is written whole under [`IGNORE`].
pub(super) fn statement(lead: &str, ty: &Type, levels: usize, stated: Stated) -> Vec<String> {
    let indent = levels.saturating_mul(STEP);
    lines(lead, ty, indent, stated).unwrap_or_else(|| ignored(format!("{lead} {};", ty.flat())))
}

/// A JSON number as Prettier writes the literal: in lower case, with no
/// `+` and no zeros before its exponent and no exponent of nothing, and
/// with no zeros after its fraction but the one a fraction of nothing
/// keeps. So `2.50` is `2.5`, `1E+05` is `1e5`, `3e00` is `3`, and `1.0`
/// and `100` are as they are.
pub(super) fn number(written: &str) -> String {
    let lower = written.to_ascii_lowercase();
    let (mantissa, exponent) = lower.split_once('e').unwrap_or((lower.as_str(), ""));
    let mut said = match mantissa.split_once('.') {
        Some((whole, fraction)) => {
            let kept = fraction.trim_end_matches('0');
            let kept = if kept.is_empty() { "0" } else { kept };
            format!("{whole}.{kept}")
        }
        None => mantissa.to_owned(),
    };
    let (minus, power) = match exponent.strip_prefix('-') {
        Some(power) => ("-", power),
        None => ("", exponent.trim_start_matches('+')),
    };
    let power = power.trim_start_matches('0');
    if !power.is_empty() {
        said.push('e');
        said.push_str(minus);
        said.push_str(power);
    }
    said
}

/// `line` as Prettier is told to leave it.
pub(super) fn ignored(line: String) -> Vec<String> {
    vec![IGNORE.to_owned(), line]
}

/// `lead`, then `held` and a `;`, where `held` is a union that fits a line
/// of its own: on one line where the two fit it, and on two where they do
/// not.
pub(super) fn either(lead: &str, held: &str) -> Vec<String> {
    let one = format!("{lead} {held};");
    if width(&one) <= WIDTH {
        vec![one]
    } else {
        vec![lead.to_owned(), deeper(&format!("{held};"))]
    }
}

/// The lines of `lead`, `ty` and a `;`, the first of them indented by
/// `indent` columns, which no line has: `None` where the layout is not one
/// of those this holds.
fn lines(lead: &str, ty: &Type, indent: usize, stated: Stated) -> Option<Vec<String>> {
    let flat = ty.flat();
    let one = format!("{lead} {flat};");
    if indent.saturating_add(width(&one)) <= WIDTH {
        return Some(vec![one]);
    }
    let below = deeper(&format!("{flat};"));
    // What Prettier does not break within goes below an alias's `=`, and
    // stays after a member's `:`.
    let unbroken = match stated {
        Stated::Alias => Some(vec![lead.to_owned(), below.clone()]),
        Stated::Member => Some(vec![one]),
        Stated::Index => None,
        Stated::Computed => return None,
    };
    match ty {
        whole if whole.whole() => unbroken,
        Type::Atom(_) | Type::Secret(..) => None,
        Type::Map(value) => braced(lead, value, indent, "};"),
        Type::List(item) => match &**item {
            whole if whole.whole() => unbroken,
            Type::Union(members) if members.iter().all(Type::whole) => {
                let inner = deeper(&item.flat());
                let mut lines = vec![format!("{lead} (")];
                if indent.saturating_add(width(&inner)) <= WIDTH {
                    lines.push(inner);
                } else {
                    lines.extend(members.iter().map(|member| barred(member, "")));
                }
                lines.push(")[];".to_owned());
                Some(lines)
            }
            _ => None,
        },
        Type::Tuple(elements) if elements.iter().all(Type::unbreakable) => {
            let mut lines = vec![format!("{lead} [")];
            lines.extend(
                elements
                    .iter()
                    .map(|element| deeper(&format!("{},", element.flat()))),
            );
            lines.push("];".to_owned());
            Some(lines)
        }
        Type::Tuple(_) => None,
        Type::Union(members) => united(lead, members, indent, below, unbroken),
    }
}

/// The lines of `lead` and the union of `members`, too wide for the line:
/// `below` is the union on the line under `lead`, and `unbroken` is what
/// is written of a type Prettier does not break within.
fn united(
    lead: &str,
    members: &[Type],
    indent: usize,
    below: String,
    unbroken: Option<Vec<String>>,
) -> Option<Vec<String>> {
    // A type or `null` is kept together, as Prettier keeps it: an object
    // opens on the line and closes before the `null`, and what is written
    // whole is not broken from it.
    if let [Type::Map(value), null] = members
        && null.null()
    {
        return braced(lead, value, indent, "} | null;");
    }
    let mut held = members.iter().filter(|member| !member.null());
    if let (Some(only), None) = (held.next(), held.next()) {
        if only.whole() {
            return unbroken;
        }
        if !only.simple() {
            return None;
        }
    }
    if !members.iter().all(Type::inline) {
        return None;
    }
    if indent.saturating_add(width(&below)) <= WIDTH {
        return Some(vec![lead.to_owned(), below]);
    }
    let last = members.len().saturating_sub(1);
    let barred: Vec<String> = members
        .iter()
        .enumerate()
        .map(|(at, member)| barred(member, if at == last { ";" } else { "" }))
        .collect();
    // A member too wide for its line is broken within, which is nothing
    // where every member is simple.
    let wide = barred
        .iter()
        .any(|line| indent.saturating_add(width(line)) > WIDTH);
    if wide && !members.iter().all(Type::simple) {
        return None;
    }
    let mut lines = vec![lead.to_owned()];
    lines.extend(barred);
    Some(lines)
}

/// `member` as one of a union written a member to a line, then `suffix`.
fn barred(member: &Type, suffix: &str) -> String {
    deeper(&format!("| {}{suffix}", member.flat()))
}

/// `lead` and an object of any key, each value of `value`, written over
/// lines and closed by `closed`.
fn braced(lead: &str, value: &Type, indent: usize, closed: &str) -> Option<Vec<String>> {
    let inner = lines(
        "[key: string]:",
        value,
        indent.saturating_add(STEP),
        Stated::Index,
    )?;
    let mut lines = vec![format!("{lead} {{")];
    lines.extend(inner.iter().map(|line| deeper(line)));
    lines.push(closed.to_owned());
    Some(lines)
}

#[cfg(test)]
mod tests;
