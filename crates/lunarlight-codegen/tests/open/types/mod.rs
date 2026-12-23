// Generated from a JSON Schema. Edit the schema, not this file.

mod colour;
mod confused;
mod held;
mod left;
mod left_side;
mod reach;
mod reach_only;
mod reach_option1;
mod right;
mod right_side;
mod shape;
mod shape_circle;
mod shape_group;
mod tint;
mod told;

pub use self::colour::Colour;
pub use self::confused::Confused;
pub use self::held::Held;
pub use self::left::Left;
pub use self::left_side::LeftSide;
pub use self::reach::Reach;
pub use self::reach_only::ReachOnly;
pub use self::reach_option1::ReachOption1;
pub use self::right::Right;
pub use self::right_side::RightSide;
pub use self::shape::Shape;
pub use self::shape_circle::ShapeCircle;
pub use self::shape_group::ShapeGroup;
pub use self::tint::Tint;
pub use self::told::Told;

/// The string `value` holds under `tag`, which says which variant it is.
fn tag_of<'a, E>(
    value: &'a ::serde_json::Value,
    tag: &'static str,
) -> ::std::result::Result<&'a str, E>
where
    E: ::serde::de::Error,
{
    match value.get(tag) {
        ::std::option::Option::Some(::serde_json::Value::String(found)) => {
            ::std::result::Result::Ok(found)
        }
        ::std::option::Option::Some(_) => {
            ::std::result::Result::Err(E::custom(::std::format_args!("`{tag}` is not a string")))
        }
        ::std::option::Option::None => ::std::result::Result::Err(E::missing_field(tag)),
    }
}

/// `value` without the member `tag`, as a variant's fields are written.
fn without_tag(mut value: ::serde_json::Value, tag: &str) -> ::serde_json::Value {
    if let ::std::option::Option::Some(members) = value.as_object_mut() {
        members.remove(tag);
    }
    value
}

/// What says which variant `value` is: itself where it is a string, or the
/// name of its one member.
fn key_of<E>(value: &::serde_json::Value) -> ::std::result::Result<&str, E>
where
    E: ::serde::de::Error,
{
    let key = match value {
        ::serde_json::Value::String(key) => ::std::option::Option::Some(key),
        ::serde_json::Value::Object(members) if members.len() == 1 => members.keys().next(),
        _ => ::std::option::Option::None,
    };
    key.map(::std::string::String::as_str)
        .ok_or_else(|| E::custom("neither a string nor an object of one member"))
}

/// `value`, read as what its tag or its key says it is.
fn read_as<T, E>(value: ::serde_json::Value) -> ::std::result::Result<T, E>
where
    T: ::serde::de::DeserializeOwned,
    E: ::serde::de::Error,
{
    ::serde_json::from_value(value).map_err(E::custom)
}
