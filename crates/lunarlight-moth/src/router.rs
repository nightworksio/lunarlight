//! The route table: each route a method and a path template of
//! `lunarlight-http`'s, found for a request's path in steps the table
//! bounds, whatever the path.
//!
//! The table is a tree of segments. A segment of a template that holds no
//! parameter is found by its text, and one that does, `{id}` or
//! `{name}.json`, by matching it as a template of one segment; two
//! templates share each segment they write alike, the names of their
//! parameters aside. A path is read from the root one segment at a time,
//! and where several children match a segment the most specific is tried
//! first: text before a parameter, and of two segments with parameters
//! the one with more text, then the one added first. The rest of a path,
//! `{+path}`, is the least specific and is tried last. A child that leads to
//! no route gives way to the next, so `/a/{x}/c` answers `/a/b/c` beside
//! `/a/b/d`.
//!
//! Each node of the tree is the child of one node alone and is reached at
//! one depth alone, so a search visits each node once at most, and tests
//! each segment with parameters once at most: however many ways a path
//! could be read, finding it takes no more steps than twice the nodes of
//! the table. A path with more segments than the deepest route is refused
//! before a step is taken, unless a route takes the rest of one.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use http::Method;
use lunarlight_http::{PathTemplate, TemplateError};

/// What parts the segments of a path and of a template.
const SLASH: char = '/';

/// What opens a parameter in a template.
const OPEN: char = '{';

/// What closes one.
const CLOSE: char = '}';

/// Why a route was not added to an application.
///
/// The template is the application's own, so it is shown: no request
/// writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RouteError {
    /// The template is not a path template of `lunarlight-http`'s.
    Template {
        /// The template, as it was written.
        written: String,
        /// What is wrong with it.
        fault: TemplateError,
    },
    /// The method is routed already to a template written alike, its
    /// parameters perhaps named otherwise: no path could tell the two
    /// routes apart.
    Repeated {
        /// The method.
        method: Method,
        /// The template, as it was written.
        written: String,
    },
    /// The application has a fallback already, and one handler answers
    /// each path no route matches.
    FallbackRepeated,
    /// The fallback was added inside a group. It answers each path no route
    /// of the application matches, and would be held to neither the group's
    /// prefix nor its guards.
    FallbackGrouped,
    /// The route holds a connection open, for a stream of events or a
    /// WebSocket, and was added inside a group that keeps the answers of
    /// its routes to give them again: what is sent on a connection is no
    /// one answer.
    Streamed {
        /// The template, as it was written.
        written: String,
    },
}

impl RouteError {
    /// The error's kind, in `snake_case`: what a caller matches on,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Template { .. } => "template",
            Self::Repeated { .. } => "repeated",
            Self::FallbackRepeated => "fallback_repeated",
            Self::FallbackGrouped => "fallback_grouped",
            Self::Streamed { .. } => "streamed",
        }
    }
}

impl fmt::Display for RouteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Template { written, fault } => {
                write!(f, "`{written}` is not a path template: {fault}")
            }
            Self::Repeated { method, written } => write!(
                f,
                "{method} is routed already to a template written as `{written}` is"
            ),
            Self::FallbackRepeated => f.write_str("the application has a fallback already"),
            Self::FallbackGrouped => {
                f.write_str("a fallback is the whole application's, and was added inside a group")
            }
            Self::Streamed { written } => write!(
                f,
                "`{written}` holds a connection, inside a group whose answers are given again"
            ),
        }
    }
}

impl std::error::Error for RouteError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Template { fault, .. } => Some(fault),
            Self::Repeated { .. }
            | Self::FallbackRepeated
            | Self::FallbackGrouped
            | Self::Streamed { .. } => None,
        }
    }
}

/// One route: a method, its template and what answers it.
pub(crate) struct Route<H> {
    /// The method it answers.
    pub(crate) method: Method,
    /// Its template, shared with each request it answers.
    pub(crate) template: Arc<PathTemplate>,
    /// What answers it.
    pub(crate) handler: H,
}

/// What a path and a method find in a table.
pub(crate) enum Found<'r, H> {
    /// The route that answers them.
    Route(&'r Route<H>),
    /// No route's template matches the path.
    Unrouted,
    /// Routes match the path, none of them for the method: these methods
    /// are answered there, each once, in the order they were found.
    Unallowed(Vec<Method>),
}

/// The route table.
pub(crate) struct Router<H> {
    /// Every node; the root is the first.
    nodes: Vec<Node<H>>,
    /// Where each route is, by its node and its place there, in the order
    /// the routes were added.
    added: Vec<(usize, usize)>,
    /// The most segments of any route's template.
    deepest: usize,
    /// Whether a route takes the rest of a path, however deep it is.
    takes_rest: bool,
}

/// A node of the table: the routes that end there, and its children.
struct Node<H> {
    /// The children of a segment with no parameter, by its text.
    fixed: BTreeMap<String, usize>,
    /// The children of a segment with parameters, most specific first.
    patterned: Vec<Patterned>,
    /// The child of the rest of a path, with the template that reads it.
    rest: Option<(PathTemplate, usize)>,
    /// The routes whose template ends here, one for each method.
    routes: Vec<Route<H>>,
}

/// A child of a segment with parameters.
struct Patterned {
    /// The segment as it is written with its parameters unnamed, `{}.json`:
    /// what two templates that share the segment write alike.
    shape: String,
    /// How many bytes of the segment are text, outside its parameters: the
    /// more there are, the more specific the segment.
    text: usize,
    /// The segment as a template of one segment, which a path's segment,
    /// with the `/` before it, matches.
    matcher: PathTemplate,
    /// The child.
    node: usize,
}

impl<H> Node<H> {
    const fn new() -> Self {
        Self {
            fixed: BTreeMap::new(),
            patterned: Vec::new(),
            rest: None,
            routes: Vec::new(),
        }
    }

    /// The route here that answers `method`: its own, or for a `HEAD` the
    /// `GET` beside it, as RFC 9110 §9.3.2 has a server answer a `HEAD` as
    /// it would the `GET`.
    fn answering(&self, method: &Method) -> Option<&Route<H>> {
        let routed = |wanted: &Method| self.routes.iter().find(|route| route.method == *wanted);
        routed(method).or_else(|| {
            if *method == Method::HEAD {
                routed(&Method::GET)
            } else {
                None
            }
        })
    }

    /// The child `segment` leads to, where there is one; otherwise none,
    /// and `segment` is made to lead to `made`, the node made next.
    fn lead(&mut self, segment: Segment, made: usize) -> Option<usize> {
        match segment {
            Segment::Fixed(text) => {
                if let Some(child) = self.fixed.get(text) {
                    return Some(*child);
                }
                self.fixed.insert(text.to_owned(), made);
            }
            Segment::Patterned {
                shape,
                text,
                matcher,
            } => {
                if let Some(child) = self.patterned.iter().find(|child| child.shape == shape) {
                    return Some(child.node);
                }
                // After every child as specific, so that of two alike the
                // one added first is tried first.
                let place = self
                    .patterned
                    .iter()
                    .position(|child| child.text < text)
                    .unwrap_or(self.patterned.len());
                self.patterned.insert(
                    place,
                    Patterned {
                        shape,
                        text,
                        matcher,
                        node: made,
                    },
                );
            }
            Segment::Rest(matcher) => {
                if let Some((_, child)) = &self.rest {
                    return Some(*child);
                }
                self.rest = Some((matcher, made));
            }
        }
        None
    }

    /// Adds each method answered here to `allowed`, where it is not there
    /// yet, and `HEAD` where a `GET` is answered.
    fn allow(&self, allowed: &mut Vec<Method>) {
        for route in &self.routes {
            let mut methods = vec![route.method.clone()];
            if route.method == Method::GET {
                methods.push(Method::HEAD);
            }
            for method in methods {
                if !allowed.contains(&method) {
                    allowed.push(method);
                }
            }
        }
    }
}

impl<H> Router<H> {
    /// A table with no route.
    pub(crate) fn new() -> Self {
        Self {
            nodes: vec![Node::new()],
            added: Vec::new(),
            deepest: 0,
            takes_rest: false,
        }
    }

    /// Adds the route of `method` and the template `written`, answered by
    /// `handler`, and answers the template it was read as.
    ///
    /// # Errors
    ///
    /// [`RouteError::Template`] where `written` is not a path template, and
    /// [`RouteError::Repeated`] where `method` is routed already to a
    /// template written alike. A route refused leaves the table as it was.
    pub(crate) fn add(
        &mut self,
        method: Method,
        written: &str,
        handler: H,
    ) -> Result<Arc<PathTemplate>, RouteError> {
        let template = PathTemplate::new(written).map_err(|fault| unparsed(written, fault))?;
        let template = Arc::new(template);
        let segments = segments(written)?;
        if let Some(at) = self.reached(&segments)
            && self
                .nodes
                .get(at)
                .is_some_and(|node| node.routes.iter().any(|route| route.method == method))
        {
            return Err(RouteError::Repeated {
                method,
                written: written.to_owned(),
            });
        }
        let mut at = 0;
        for segment in segments {
            at = self.child(at, segment);
        }
        let route = Route {
            method,
            template: Arc::clone(&template),
            handler,
        };
        let added = self.nodes.get_mut(at).map(|node| {
            node.routes.push(route);
            node.routes.len().saturating_sub(1)
        });
        self.added.extend(added.map(|place| (at, place)));
        self.deepest = self.deepest.max(template_depth(written));
        self.takes_rest |= template.rest().is_some();
        Ok(template)
    }

    /// Every route, in the order it was added.
    pub(crate) fn routes(&self) -> impl Iterator<Item = &Route<H>> {
        self.added.iter().filter_map(move |(at, place)| {
            self.nodes.get(*at).and_then(|node| node.routes.get(*place))
        })
    }

    /// How many nodes the table has, its root among them: half the most
    /// steps a search of it takes.
    #[cfg(test)]
    pub(crate) fn nodes(&self) -> usize {
        self.nodes.len()
    }

    /// What `method` and `path` find, adding each step taken to `steps`: a
    /// node visited and a segment with parameters tested are a step each.
    ///
    /// `path` is the path alone, as a request writes it. A path that does
    /// not start with `/`, the `*` of `OPTIONS *` among them, is routed
    /// nowhere, and so is one with a `.` or `..` segment, encoded or not:
    /// [`PathTemplate::matches`] refuses one for each segment read into a
    /// parameter, and no template's text is one.
    pub(crate) fn find(&self, method: &Method, path: &str, steps: &mut usize) -> Found<'_, H> {
        let Some(starts) = starts(path, self.deepest, self.takes_rest) else {
            return Found::Unrouted;
        };
        let mut allowed = Vec::new();
        // The nodes still to try, each with how many of the path's segments
        // lead to it.
        let mut pending: Vec<_> = self
            .nodes
            .first()
            .map(|root| (root, 0))
            .into_iter()
            .collect();
        while let Some((node, depth)) = pending.pop() {
            *steps = steps.saturating_add(1);
            let Some(left) = starts.get(depth).and_then(|from| path.get(*from..)) else {
                if let Some(route) = node.answering(method) {
                    return Found::Route(route);
                }
                node.allow(&mut allowed);
                continue;
            };
            let next = depth.saturating_add(1);
            // The last pushed is the first tried: the least specific child
            // goes in first, and the segment of text last.
            if let Some((matcher, child)) = &node.rest {
                *steps = steps.saturating_add(1);
                if matcher.matches(left).is_some() {
                    pending.extend(self.nodes.get(*child).map(|node| (node, starts.len())));
                }
            }
            let piece = first_segment(left);
            for child in node.patterned.iter().rev() {
                *steps = steps.saturating_add(1);
                if child.matcher.matches(piece).is_some() {
                    pending.extend(self.nodes.get(child.node).map(|node| (node, next)));
                }
            }
            let text = piece.get(SLASH.len_utf8()..).unwrap_or_default();
            if let Some(child) = node.fixed.get(text) {
                pending.extend(self.nodes.get(*child).map(|node| (node, next)));
            }
        }
        if allowed.is_empty() {
            Found::Unrouted
        } else {
            Found::Unallowed(allowed)
        }
    }

    /// The node `segments` lead to from the root, where the table has
    /// one.
    fn reached(&self, segments: &[Segment]) -> Option<usize> {
        let mut at = 0;
        for segment in segments {
            let node = self.nodes.get(at)?;
            at = match segment {
                Segment::Fixed(text) => *node.fixed.get(*text)?,
                Segment::Patterned { shape, .. } => {
                    node.patterned
                        .iter()
                        .find(|child| child.shape == *shape)?
                        .node
                }
                Segment::Rest(_) => node.rest.as_ref()?.1,
            };
        }
        Some(at)
    }

    /// The child of the node `at` that `segment` leads to, made where the
    /// table has none.
    fn child(&mut self, at: usize, segment: Segment) -> usize {
        let made = self.nodes.len();
        if let Some(child) = self
            .nodes
            .get_mut(at)
            .and_then(|node| node.lead(segment, made))
        {
            child
        } else {
            self.nodes.push(Node::new());
            made
        }
    }
}

/// One segment of a template, as the table holds it.
enum Segment<'t> {
    /// A segment with no parameter: its text.
    Fixed(&'t str),
    /// A segment with parameters.
    Patterned {
        /// The segment with its parameters unnamed.
        shape: String,
        /// How many bytes of it are text.
        text: usize,
        /// The segment as a template of one segment.
        matcher: PathTemplate,
    },
    /// The rest of a path, as a template of its own.
    Rest(PathTemplate),
}

/// The refusal of the template `written`, which `fault` says is no path
/// template.
fn unparsed(written: &str, fault: TemplateError) -> RouteError {
    RouteError::Template {
        written: written.to_owned(),
        fault,
    }
}

/// The segments of the template `written`, which is a path template.
///
/// # Errors
///
/// [`RouteError::Template`] where a segment is no template of one segment,
/// which no segment of a path template is.
fn segments(written: &str) -> Result<Vec<Segment<'_>>, RouteError> {
    let rest = written.get(SLASH.len_utf8()..).unwrap_or_default();
    let mut segments = Vec::new();
    for segment in rest.split(SLASH) {
        if !segment.contains(OPEN) {
            segments.push(Segment::Fixed(segment));
            continue;
        }
        let matcher = PathTemplate::new(&format!("{SLASH}{segment}"))
            .map_err(|fault| unparsed(written, fault))?;
        if matcher.rest().is_some() {
            segments.push(Segment::Rest(matcher));
            continue;
        }
        let (shape, text) = unnamed(segment);
        segments.push(Segment::Patterned {
            shape,
            text,
            matcher,
        });
    }
    Ok(segments)
}

/// `segment` with each parameter's name left out, `{id}.json` as
/// `{}.json`, and how many bytes of it are text.
fn unnamed(segment: &str) -> (String, usize) {
    let mut shape = String::with_capacity(segment.len());
    let mut text = 0_usize;
    let mut inside = false;
    for character in segment.chars() {
        match (inside, character) {
            (false, OPEN) => {
                inside = true;
                shape.push(OPEN);
            }
            (true, CLOSE) => {
                inside = false;
                shape.push(CLOSE);
            }
            (true, _) => {}
            (false, other) => {
                text = text.saturating_add(other.len_utf8());
                shape.push(other);
            }
        }
    }
    (shape, text)
}

/// How many segments the template `written` has.
fn template_depth(written: &str) -> usize {
    written.matches(SLASH).count()
}

/// Where each segment of `path` starts, at the `/` before it, where the path
/// starts with `/` and has no more segments than `deepest`, or more where a
/// route `takes_rest`.
///
/// Its segments are counted first, so that a path longer than any route is
/// not read any further. Of one a route may take the rest of, no more is kept
/// than one segment past the deepest, which says that the path goes on.
fn starts(path: &str, deepest: usize, takes_rest: bool) -> Option<Vec<usize>> {
    if !path.starts_with(SLASH) {
        return None;
    }
    let count = path.matches(SLASH).count();
    if count > deepest && !takes_rest {
        return None;
    }
    let most = count.min(deepest.saturating_add(1));
    let segments = path.match_indices(SLASH).take(most);
    Some(segments.map(|(at, _)| at).collect())
}

/// The first segment of `left`, what is left of a path, with the `/` before
/// it.
fn first_segment(left: &str) -> &str {
    let after = left.match_indices(SLASH).nth(1);
    after.and_then(|(at, _)| left.get(..at)).unwrap_or(left)
}

#[cfg(test)]
mod tests;
