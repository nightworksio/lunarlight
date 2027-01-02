//! Where each type of a plan holds a secret, as the paths a table beside
//! its shapes lists: a dict prints whole, so what prints one leaves these
//! out of it.
//!
//! A path is from a value of the type to a secret in it, its parts each
//! after a `/`:
//!
//! - the name of a member, as the JSON writes it; `*` is any member of a
//!   map, and `*!a!b` any member but `a` and `b`; `#` is any item of a list,
//!   and `#1` the second of a tuple;
//! - `?kind=basic` goes on only where the member `kind` is `basic`, and
//!   `?kind!basic!none` only where it is neither, which no variant is, so
//!   that such a value is a secret whole;
//! - `@Node` goes on with the paths of the type `Node`.
//!
//! So a path with no part is the value itself. In a name, each of
//! `~/*?!#=@` is `~` and its place among them, as a JSON Pointer writes the
//! first two.

use super::layout::width;
use super::plan::{Body, Fields, Plan, Planned, Reference, Remaining};
use super::secret::{holds, parts};

/// The characters a name has none of in a path: each is written as `~` and
/// its place here.
const ESCAPED: &str = "~/*?!#=@";

/// The most paths a type has, and the characters of the longest, for another
/// to list them as its own.
const MOST_PATHS: usize = 64;
const MOST_PATH_CHARS: usize = 256;

/// `name` as a part of a path.
fn part(name: &str) -> String {
    name.chars().fold(String::new(), |mut part, one| {
        match ESCAPED.find(one) {
            Some(at) => {
                part.push('~');
                part.push_str(&at.to_string());
            }
            None => part.push(one),
        }
        part
    })
}

/// Any name but `names`, as the end of a part.
fn but<'a>(names: impl IntoIterator<Item = &'a String>) -> String {
    names
        .into_iter()
        .flat_map(|name| ["!".to_owned(), part(name)])
        .collect()
}

/// Each of `paths` after `before`.
fn after(before: &str, paths: Vec<String>) -> impl Iterator<Item = String> {
    paths.into_iter().map(move |path| format!("{before}{path}"))
}

/// What is known of a type.
struct Held {
    /// Whether it holds a secret.
    secret: bool,
    /// Whether it holds a secret and itself.
    circular: bool,
    /// Its paths, once they are found.
    paths: Option<Vec<String>>,
}

/// The paths of each type of a plan.
///
/// A type lists those of a type it holds as its own, so that one look says
/// every secret in it, but where that type holds itself, whose paths have no
/// end, or has so many that the table would outgrow the types: there its
/// path says to go on with that one's.
pub(super) struct Hidden(Vec<Held>);

impl Hidden {
    /// The paths of each type of `plan`.
    pub(super) fn new(plan: &Plan) -> Self {
        let held = (0..plan.items.len()).map(|id| {
            let secret = holds(plan, id);
            Held {
                secret,
                circular: secret && circular(plan, id),
                paths: None,
            }
        });
        let mut hidden = Self(held.collect());
        for id in 0..plan.items.len() {
            if hidden.is(id, |held| held.secret && held.paths.is_none()) {
                hidden.find(plan, id);
            }
        }
        hidden
    }

    /// The paths of the item at `id`, in the order of their bytes: none where
    /// it holds no secret.
    pub(super) fn of(&self, id: usize) -> &[String] {
        self.0
            .get(id)
            .and_then(|held| held.paths.as_deref())
            .unwrap_or_default()
    }

    /// The paths of a value of `planned`.
    pub(super) fn within(&self, planned: &Planned) -> Vec<String> {
        match planned {
            Planned::Secret(_) => vec![String::new()],
            Planned::Nullable(inner) => self.within(inner),
            Planned::List(item) => after("/#", self.within(item)).collect(),
            Planned::Map(value) => after("/*", self.within(value)).collect(),
            Planned::Tuple(items) => items
                .iter()
                .enumerate()
                .flat_map(|(at, item)| {
                    after(&format!("/#{at}"), self.within(item)).collect::<Vec<_>>()
                })
                .collect(),
            Planned::Item(item) => self.nested(item),
            Planned::Any
            | Planned::Null
            | Planned::Boolean
            | Planned::Integer(_)
            | Planned::Number
            | Planned::String
            | Planned::Constants(_) => Vec::new(),
        }
    }

    /// Whether what is known of the item at `id` is `asked`.
    fn is(&self, id: usize, asked: impl Fn(&Held) -> bool) -> bool {
        self.0.get(id).is_some_and(asked)
    }

    /// The paths of `item` where another type holds it.
    fn nested(&self, item: &Reference) -> Vec<String> {
        let own = self.of(item.id);
        let long = own.len() > MOST_PATHS || own.iter().any(|path| width(path) > MOST_PATH_CHARS);
        if long || self.is(item.id, |held| held.circular) {
            vec![format!("/@{}", item.name)]
        } else {
            own.to_vec()
        }
    }

    /// Finds the paths of the item at `id`, those of each type it lists as
    /// its own first.
    fn find(&mut self, plan: &Plan, id: usize) {
        let mut next = vec![id];
        while let Some((at, item)) = next.last().and_then(|at| Some((*at, plan.item(*at)?))) {
            let mut named = Vec::new();
            item.body.refers(&mut named);
            let before = next.len();
            next.extend(named.into_iter().map(|other| other.id).filter(|other| {
                self.is(*other, |held| {
                    held.secret && !held.circular && held.paths.is_none()
                })
            }));
            if next.len() > before {
                continue;
            }
            next.pop();
            let mut paths = if item.secret {
                vec![String::new()]
            } else {
                self.listed(plan, &item.body)
            };
            paths.sort();
            paths.dedup();
            if let Some(held) = self.0.get_mut(at) {
                held.paths = Some(paths);
            }
        }
    }

    /// The paths of a type of `body`, each type it holds found before.
    fn listed(&self, plan: &Plan, body: &Body) -> Vec<String> {
        match body {
            Body::Struct(fields) => self.members(None, fields),
            Body::Variant { tag, fields, .. } => self.members(Some(tag), fields),
            Body::Tagged { tag, variants, .. } => {
                let tag = format!("/?{}", part(tag));
                let mut paths = vec![format!(
                    "{tag}{}",
                    but(variants.iter().map(|choice| &choice.value))
                )];
                for choice in variants {
                    let before = format!("{tag}={}", part(&choice.value));
                    paths.extend(after(&before, self.nested(&choice.item)));
                }
                paths
            }
            Body::Untagged(options) => options
                .iter()
                .flat_map(|option| self.option(plan, option))
                .collect(),
            // The one type an alias names: a closed set holds none, and nor
            // does what a union was not generated with.
            Body::Alias(_) | Body::Words(_) | Body::Unrecognised { .. } => {
                let held = parts(body).into_iter();
                held.flat_map(|ty| self.within(ty)).collect()
            }
        }
    }

    /// The paths of `fields`, those of a variant after its `tag`.
    fn members(&self, tag: Option<&String>, fields: &Fields) -> Vec<String> {
        let mut paths = Vec::new();
        for field in &fields.fields {
            let before = format!("/{}", part(&field.json));
            paths.extend(after(&before, self.within(&field.ty)));
        }
        if let Remaining::Typed { ty, .. } = &fields.rest {
            let named = fields.fields.iter().map(|field| &field.json);
            let before = format!("/*{}", but(tag.into_iter().chain(named)));
            paths.extend(after(&before, self.within(ty)));
        }
        paths
    }

    /// The paths of `option` of an untagged union: what the union was not
    /// generated with is any member none of its options has.
    fn option(&self, plan: &Plan, option: &Planned) -> Vec<String> {
        if let Planned::Item(item) = option
            && let Some(Body::Unrecognised { known, .. }) =
                plan.item(item.id).map(|item| &item.body)
        {
            return vec![format!("/*{}", but(known))];
        }
        self.within(option)
    }
}

/// Whether the item at `id` holds itself, through any type it names.
fn circular(plan: &Plan, id: usize) -> bool {
    let mut seen = vec![false; plan.items.len()];
    let mut next = vec![id];
    while let Some(item) = next.pop().and_then(|at| plan.item(at)) {
        let mut named = Vec::new();
        item.body.refers(&mut named);
        for other in named {
            if other.id == id {
                return true;
            }
            if let Some(visited) = seen.get_mut(other.id)
                && !*visited
            {
                *visited = true;
                next.push(other.id);
            }
        }
    }
    false
}
