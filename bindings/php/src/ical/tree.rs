//! What a calendar file is made of, as it is written: a `Component` of
//! `Property`s, each with its `Param`s. A value may be anything its author
//! wrote, so each is behind a method and no dump shows one.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::{IcalError, never_made};
use crate::number::whole;
use crate::zone::zoned;

/// A parameter of a property, its values with their quotes taken off.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Param")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Param(lunarlight_ical::Param);

#[php_impl]
impl Param {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// Its name, in upper case.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.0.name().to_owned()
    }

    /// Its values, in the order they are written. It has at least one, which
    /// may be empty.
    pub fn values(&self) -> Vec<String> {
        self.0.values().to_vec()
    }

    /// Its first value.
    pub fn value(&self) -> String {
        self.0.value().to_owned()
    }
}

/// A property: its name, its parameters, and its value as it is written.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Property")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Property(pub(super) lunarlight_ical::Property);

#[php_impl]
impl Property {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The property `name` with `value` written as it is: a URL, a code such
    /// as `PUBLISH`, or a value already escaped. `Calendar::write()` refuses
    /// one that holds a control character but the tab.
    #[php(sensitive(value))]
    pub fn raw(name: &str, value: &str) -> Self {
        Self(lunarlight_ical::Property::raw(name, value))
    }

    /// The property `name` with the text `text`, escaped, so that it never
    /// ends its line.
    #[php(sensitive(text))]
    pub fn text(name: &str, text: &str) -> Self {
        Self(lunarlight_ical::Property::text(name, text))
    }

    /// The property `name` with a list of texts, each escaped, `,` between
    /// them, as `CATEGORIES` holds them.
    #[php(sensitive(texts))]
    pub fn texts(name: &str, texts: Vec<&str>) -> Self {
        Self(lunarlight_ical::Property::texts(name, texts))
    }

    /// The same property with the parameter `name` and its `values` after the
    /// parameters it has, each written so that it ends neither its line nor
    /// its parameter.
    #[php(sensitive(values))]
    pub fn with_param(&self, name: &str, values: Vec<&str>) -> Self {
        Self(self.0.clone().with_param(name, values))
    }

    /// Its name, in upper case.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.0.name().to_owned()
    }

    /// The line it was read from, or nothing for one that was made.
    #[php(getter)]
    pub fn get_line(&self) -> Option<i64> {
        self.0.line().map(whole)
    }

    /// The byte its content line starts at, from the start of the file, or
    /// nothing for one that was made.
    #[php(getter)]
    pub fn get_at(&self) -> Option<i64> {
        self.0.place().map(|place| whole(place.offset()))
    }

    /// Its parameters, in the order they are written.
    pub fn params(&self) -> Vec<Param> {
        self.0.params().iter().cloned().map(Param).collect()
    }

    /// Its first parameter named `name`, in any case.
    pub fn param(&self, name: &str) -> Option<Param> {
        self.0.find_param(name).cloned().map(Param)
    }

    /// Its value as it is written.
    pub fn value(&self) -> String {
        self.0.value().to_owned()
    }

    /// The text its value says, unescaped.
    pub fn as_text(&self) -> String {
        self.0.as_text()
    }

    /// The texts its value lists, each unescaped.
    pub fn as_texts(&self) -> Vec<String> {
        self.0.as_texts()
    }
}

impl Property {
    /// Each of the crate's `properties`, as PHP holds one.
    pub(super) fn each(properties: &[lunarlight_ical::Property]) -> Vec<Self> {
        properties.iter().cloned().map(Self).collect()
    }
}

/// A component: its name, its properties and the components it holds.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Component")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Component(pub(super) lunarlight_ical::Component);

#[php_impl]
impl Component {
    /// The component `name`, such as `VTODO`, with nothing in it.
    pub fn __construct(name: &str) -> Self {
        Self(lunarlight_ical::Component::new(name))
    }

    /// The `VTIMEZONE` of the zone the time zone database names `zone`, by
    /// that name, for the years `first` to `last`: every change of its
    /// offset in them.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the database names no such zone, and an
    /// `IcalError` of `Reason::Year` where a year is outside 0 to 9999.
    pub fn time_zone(zone: &str, first: i64, last: i64) -> Result<Self, PhpException> {
        let known = zoned(zone)?;
        // A year past what 16 bits hold is outside the years either way.
        let year = |year: i64| i16::try_from(year).unwrap_or(-1);
        let years = year(first)..=year(last);
        lunarlight_ical::time_zone(zone, &known, years)
            .map(Self)
            .map_err(IcalError::thrown)
    }

    /// The same component with `property` after its properties.
    pub fn with_property(&self, property: &Property) -> Self {
        Self(self.0.with_property_of(property))
    }

    /// The same component holding `component` after the components it holds.
    pub fn with_component(&self, component: &Component) -> Self {
        Self(self.0.with_component_of(component))
    }

    /// Its name, in upper case.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.0.name().to_owned()
    }

    /// The line its `BEGIN` was read from, or nothing for one that was made.
    #[php(getter)]
    pub fn get_line(&self) -> Option<i64> {
        self.0.line().map(whole)
    }

    /// The byte its `BEGIN` starts at, from the start of the file, or
    /// nothing for one that was made.
    #[php(getter)]
    pub fn get_at(&self) -> Option<i64> {
        self.0.place().map(|place| whole(place.offset()))
    }

    /// Its properties, in order.
    pub fn properties(&self) -> Vec<Property> {
        Property::each(self.0.properties())
    }

    /// Its first property named `name`, in any case.
    pub fn find(&self, name: &str) -> Option<Property> {
        self.0.find(name).cloned().map(Property)
    }

    /// Every property named `name`, in any case, in order.
    pub fn find_all(&self, name: &str) -> Vec<Property> {
        self.0.find_all(name).cloned().map(Property).collect()
    }

    /// The components it holds, in order.
    pub fn components(&self) -> Vec<Component> {
        Self::each(self.0.components())
    }
}

impl Component {
    /// Each of the crate's `components`, as PHP holds one.
    pub(super) fn each(components: &[lunarlight_ical::Component]) -> Vec<Self> {
        components.iter().cloned().map(Self).collect()
    }
}

/// The component a value of the crate writes, or why it is not written.
///
/// # Errors
///
/// An `IcalError` of `Reason::Year` where a time is outside the years 0 to
/// 9999.
pub(super) fn written(
    component: Result<lunarlight_ical::Component, lunarlight_ical::Error>,
) -> Result<Component, PhpException> {
    component.map(Component).map_err(IcalError::thrown)
}

/// A value of the crate that holds properties and components after its
/// own: a calendar, an event, an alarm, an answer of free and busy time,
/// and a component. A value PHP holds never changes, so the class of each
/// grows a copy, through these.
pub(super) trait Holds: Clone {
    /// It, with `property` after its properties.
    fn holding_property(self, property: lunarlight_ical::Property) -> Self;

    /// It, holding `component` after the components it holds.
    fn holding_component(self, component: lunarlight_ical::Component) -> Self;

    /// A copy of it with `property` after its properties.
    fn with_property_of(&self, property: &Property) -> Self {
        self.clone().holding_property(property.0.clone())
    }

    /// A copy of it holding `component` after the components it holds.
    fn with_component_of(&self, component: &Component) -> Self {
        self.clone().holding_component(component.0.clone())
    }
}

/// Each value of the crate that holds properties and components, by the
/// methods of its own that add them.
macro_rules! holds {
    ($($value:ty),+) => {$(
        impl Holds for $value {
            fn holding_property(self, property: lunarlight_ical::Property) -> Self {
                self.with_property(property)
            }

            fn holding_component(self, component: lunarlight_ical::Component) -> Self {
                self.with_component(component)
            }
        }
    )+};
}

holds!(
    lunarlight_ical::Alarm,
    lunarlight_ical::Calendar,
    lunarlight_ical::Component,
    lunarlight_ical::Event,
    lunarlight_ical::FreeBusy
);
