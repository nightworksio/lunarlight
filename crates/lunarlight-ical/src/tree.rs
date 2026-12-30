//! A calendar as RFC 5545 nests it: components that hold properties and
//! further components, and properties that hold parameters and a value.
//!
//! What a file says is held here as it is written, a value escaped as it
//! was, so a component that nothing here types, a `VTODO` or an `X-`
//! component, is read and written again whole. Names are held in upper
//! case, as RFC 5545 reads them in any.

use std::fmt;

use lunarlight_lines::Place;

use crate::text::{escaped, unescaped, unescaped_list};

/// A parameter of a property: its name and its values, as RFC 6868 reads
/// them, quotes taken off.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Param {
    name: String,
    values: Vec<String>,
}

impl Param {
    /// The parameter `name`, in upper case, with `values`.
    pub(crate) fn new(name: &str, values: Vec<String>) -> Self {
        Self {
            name: name.to_ascii_uppercase(),
            values,
        }
    }

    /// Its name, in upper case.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its values, in the order they are written. A parameter has at least
    /// one, which may be empty.
    #[must_use]
    pub fn values(&self) -> &[String] {
        &self.values
    }

    /// Its first value.
    #[must_use]
    pub fn value(&self) -> &str {
        self.values.first().map_or("", String::as_str)
    }
}

/// Its name and how many values it has, never what they say.
impl fmt::Debug for Param {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Param")
            .field("name", &self.name)
            .field("values", &self.values.len())
            .finish()
    }
}

/// A property: its name, its parameters, and its value as it is written.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Property {
    name: String,
    params: Vec<Param>,
    value: String,
    place: Option<Place>,
}

impl Property {
    /// The property `name` with `value` written as it is: a URL, a code
    /// such as `PUBLISH`, a recurrence rule, or a value already escaped.
    /// [`Calendar::write`](crate::Calendar::write) refuses one that holds a
    /// control character but the tab, as it would end its line early.
    #[must_use]
    pub fn raw(name: &str, value: &str) -> Self {
        Self {
            name: name.to_ascii_uppercase(),
            params: Vec::new(),
            value: value.to_owned(),
            place: None,
        }
    }

    /// The property `name` with the text `text`, escaped as
    /// [`escaped`](crate::escaped) escapes it, so that it never ends its
    /// line.
    #[must_use]
    pub fn text(name: &str, text: &str) -> Self {
        Self::raw(name, &escaped(text))
    }

    /// The property `name` with a list of texts, each escaped, `,` between
    /// them, as `CATEGORIES` holds them.
    #[must_use]
    pub fn texts<'a>(name: &str, texts: impl IntoIterator<Item = &'a str>) -> Self {
        let written: Vec<String> = texts.into_iter().map(escaped).collect();
        Self::raw(name, &written.join(","))
    }

    /// The same property with the parameter `name` and its `values` after
    /// the parameters it has. Each value is written as RFC 6868 writes it,
    /// and quoted where it must be, so none ends its line or its parameter.
    #[must_use]
    pub fn with_param<'a>(mut self, name: &str, values: impl IntoIterator<Item = &'a str>) -> Self {
        self.params.push(Param::new(
            name,
            values.into_iter().map(str::to_owned).collect(),
        ));
        self
    }

    /// A property read from the content line at `place`, its name already
    /// in upper case.
    pub(crate) const fn read(
        name: String,
        params: Vec<Param>,
        value: String,
        place: Place,
    ) -> Self {
        Self {
            name,
            params,
            value,
            place: Some(place),
        }
    }

    /// Its name, in upper case.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its parameters, in the order they are written.
    #[must_use]
    pub fn params(&self) -> &[Param] {
        &self.params
    }

    /// Its first parameter named `name`, in any case.
    #[must_use]
    pub fn find_param(&self, name: &str) -> Option<&Param> {
        self.params
            .iter()
            .find(|param| param.name.eq_ignore_ascii_case(name))
    }

    /// Its value as it is written, escapes and all.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    /// Its value read as a text, its escapes taken out.
    #[must_use]
    pub fn as_text(&self) -> String {
        unescaped(&self.value)
    }

    /// Its value read as a list of texts, cut at each `,` that is not
    /// escaped, each with its escapes taken out.
    #[must_use]
    pub fn as_texts(&self) -> Vec<String> {
        unescaped_list(&self.value)
    }

    /// Where it was read from: the first byte of its content line, and the
    /// line that starts on; `None` for one that was made rather than read.
    #[must_use]
    pub const fn place(&self) -> Option<Place> {
        self.place
    }

    /// The line it was read from, counted from one; `None` for one that was
    /// made rather than read.
    #[must_use]
    pub const fn line(&self) -> Option<usize> {
        line_of(self.place)
    }
}

/// Its name, its parameters' names and its line, never its value or what a
/// parameter says.
impl fmt::Debug for Property {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Property")
            .field("name", &self.name)
            .field("params", &self.params)
            .field("line", &self.line())
            .finish_non_exhaustive()
    }
}

/// A component: its name, its properties and the components it holds, each
/// in the order they are written.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Component {
    name: String,
    properties: Vec<Property>,
    components: Vec<Component>,
    place: Option<Place>,
}

impl Component {
    /// An empty component named `name`, such as `VEVENT`.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_ascii_uppercase(),
            properties: Vec::new(),
            components: Vec::new(),
            place: None,
        }
    }

    /// An empty component whose `BEGIN` was read from the content line at
    /// `place`, its name already in upper case.
    pub(crate) const fn begun(name: String, place: Place) -> Self {
        Self {
            name,
            properties: Vec::new(),
            components: Vec::new(),
            place: Some(place),
        }
    }

    /// The same component with `property` after its properties.
    #[must_use]
    pub fn with_property(mut self, property: Property) -> Self {
        self.properties.push(property);
        self
    }

    /// The same component with `component` after the components it holds.
    #[must_use]
    pub fn with_component(mut self, component: Self) -> Self {
        self.components.push(component);
        self
    }

    /// Adds `property` after its properties.
    pub(crate) fn push_property(&mut self, property: Property) {
        self.properties.push(property);
    }

    /// Puts `components` before every component it holds but the zones,
    /// as zones are read before the times written in them.
    pub(crate) fn insert_components(&mut self, components: Vec<Self>) {
        let at = self
            .components
            .iter()
            .take_while(|component| component.name == "VTIMEZONE")
            .count();
        self.components.splice(at..at, components);
    }

    /// Adds `component` after the components it holds.
    pub(crate) fn push_component(&mut self, component: Self) {
        self.components.push(component);
    }

    /// Its name, in upper case.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its properties, in the order they are written.
    #[must_use]
    pub fn properties(&self) -> &[Property] {
        &self.properties
    }

    /// Its first property named `name`, in any case.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<&Property> {
        self.properties
            .iter()
            .find(|property| property.name.eq_ignore_ascii_case(name))
    }

    /// Every property named `name`, in any case, in order.
    pub fn find_all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Property> + 'a {
        self.properties
            .iter()
            .filter(move |property| property.name.eq_ignore_ascii_case(name))
    }

    /// The components it holds, in the order they are written.
    #[must_use]
    pub fn components(&self) -> &[Self] {
        &self.components
    }

    /// Where its `BEGIN` was read from: the first byte of that content line,
    /// and the line it starts on; `None` for one that was made rather than
    /// read.
    #[must_use]
    pub const fn place(&self) -> Option<Place> {
        self.place
    }

    /// The line its `BEGIN` was read from, counted from one; `None` for one
    /// that was made rather than read.
    #[must_use]
    pub const fn line(&self) -> Option<usize> {
        line_of(self.place)
    }
}

/// The line of `place`, where there is one.
const fn line_of(place: Option<Place>) -> Option<usize> {
    match place {
        Some(place) => Some(place.line()),
        None => None,
    }
}

/// Its name, how many properties and components it holds, and its line,
/// never what a property says.
impl fmt::Debug for Component {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Component")
            .field("name", &self.name)
            .field("properties", &self.properties.len())
            .field("components", &self.components.len())
            .field("line", &line_of(self.place))
            .finish()
    }
}

#[cfg(test)]
mod tests;
