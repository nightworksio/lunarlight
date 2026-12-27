//! Where a person was in a list, as a value the browser keeps.

use js_sys::{Array, Object, Reflect};
use lunarlight_parts::Mark;
use wasm_bindgen::JsValue;

/// An object of `members`.
fn object(members: &[(&str, JsValue)]) -> Result<JsValue, JsValue> {
    let object = Object::new();
    for (name, value) in members {
        Reflect::set(&object, &(*name).into(), value)?;
    }
    Ok(object.into())
}

/// A place in a list, which has far fewer rows than this holds.
fn place(at: usize) -> JsValue {
    u32::try_from(at).unwrap_or(u32::MAX).into()
}

/// The whole number `value` is, where it is one that is not below nought.
fn whole(value: &JsValue) -> Option<u32> {
    value.as_f64()?.to_string().parse().ok()
}

/// `mark` as a plain object, which `JSON.stringify` writes and a history's
/// state holds: the one `@nightworksio/lunarlight-parts` reads and answers.
///
/// # Errors
///
/// What the browser threw, which a plain object gives it no cause to.
pub fn mark_value(mark: &Mark) -> Result<JsValue, JsValue> {
    let rows = Array::new();
    for (key, height) in &mark.rows {
        let row = [("key", key.into()), ("height", (*height).into())];
        rows.push(&object(&row)?);
    }
    let active = mark.active.as_ref();
    object(&[
        ("active", active.map_or(JsValue::UNDEFINED, JsValue::from)),
        ("at", place(mark.at)),
        ("first", place(mark.first)),
        ("into", mark.into.into()),
        ("rows", rows.into()),
    ])
}

/// The mark `value` is, as [`mark_value`] made it. Nothing where it is
/// something else: a page may find what an older one kept.
#[must_use]
pub fn mark_of(value: &JsValue) -> Option<Mark> {
    let of = |value: &JsValue, name: &str| Reflect::get(value, &name.into()).ok();
    let number = |value: &JsValue, name: &str| of(value, name).as_ref().and_then(whole);
    let index = |name: &str| number(value, name).and_then(|at| usize::try_from(at).ok());
    let listed = Array::from(&of(value, "rows").filter(Array::is_array)?);
    let rows = listed
        .iter()
        .map(|row| Some((of(&row, "key")?.as_string()?, number(&row, "height")?)));
    let active = of(value, "active")?;
    if !active.is_undefined() && !active.is_string() {
        return None;
    }
    Some(Mark {
        active: active.as_string(),
        at: index("at")?,
        first: index("first")?,
        into: number(value, "into")?,
        rows: rows.collect::<Option<_>>()?,
    })
}
