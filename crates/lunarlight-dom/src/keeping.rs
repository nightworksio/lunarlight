//! Values kept in a browser's storage, under a shelf of `lunarlight-parts`.

use lunarlight_parts::{Area, Shelf, Unkept};
use wasm_bindgen::JsValue;
use web_sys::{Storage, Window};

use crate::keys::member;

/// Why a value is not kept or read, where the browser threw `thrown`.
fn unkept(thrown: &JsValue) -> Unkept {
    Unkept::thrown(&member(thrown, "name").as_string().unwrap_or_default())
}

/// The storage of `area` of `window`.
///
/// # Errors
///
/// [`Unkept::Missing`] where the page has none, and why where the browser
/// threw as it was asked for one: [`Unkept::Refused`] where it keeps nothing
/// for the site, by the person's setting or in a frame of another site.
pub fn storage(window: &Window, area: Area) -> Result<Storage, Unkept> {
    let found = match area {
        Area::Local => window.local_storage(),
        Area::Session => window.session_storage(),
    };
    found
        .map_err(|thrown| unkept(&thrown))?
        .ok_or(Unkept::Missing)
}

/// Keeps `value` as `name` of `shelf` in `storage`.
///
/// A value is a text, and a secret has no way in but its `expose`, which
/// nothing should call for this: every script of the origin reads what is
/// kept.
///
/// # Errors
///
/// Why `shelf` refuses the name or the value, and [`Unkept::Full`],
/// [`Unkept::Refused`] or [`Unkept::Failed`] where the browser threw.
pub fn keep(storage: &Storage, shelf: &Shelf, name: &str, value: &str) -> Result<(), Unkept> {
    let key = shelf.keep(name, value)?;
    storage
        .set_item(&key, value)
        .map_err(|thrown| unkept(&thrown))
}

/// The value kept as `name` of `shelf` in `storage`, none where nothing is.
///
/// # Errors
///
/// Why `shelf` refuses the name, and why where the browser threw.
pub fn kept(storage: &Storage, shelf: &Shelf, name: &str) -> Result<Option<String>, Unkept> {
    let key = shelf.key(name)?;
    storage.get_item(&key).map_err(|thrown| unkept(&thrown))
}

/// Takes the value kept as `name` of `shelf` out of `storage`.
///
/// # Errors
///
/// Why `shelf` refuses the name, and why where the browser threw.
pub fn forget(storage: &Storage, shelf: &Shelf, name: &str) -> Result<(), Unkept> {
    let key = shelf.key(name)?;
    storage.remove_item(&key).map_err(|thrown| unkept(&thrown))
}

/// The names `shelf` keeps a value under in `storage`, in the storage's
/// order. Another shelf's are passed over, and so is a key another tab took
/// away while they are read. There are none where the browser threw.
#[must_use]
pub fn names(storage: &Storage, shelf: &Shelf) -> Vec<String> {
    let length = storage.length().unwrap_or(0);
    (0..length)
        .filter_map(|at| storage.key(at).ok().flatten())
        .filter_map(|key| shelf.name_of(&key).map(str::to_owned))
        .collect()
}
