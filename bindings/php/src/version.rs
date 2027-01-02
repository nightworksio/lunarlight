//! The version each component is registered with, as
//! `LUNARLIGHT_<COMPONENT>_VERSION`.
//!
//! Each component has a version of its own, and not the extension's, so
//! that a caller can ask whether a component is there and at which
//! version.

use ext_php_rs::constant::IntoConst;

use crate::module::{CARRIED, FAILURE, SUCCESS};

/// The version of every component. The components are released in
/// lockstep during 0.x (SPEC 6), each at the workspace's version, which is
/// this crate's too; a test of the extension holds every component's manifest
/// to it.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Registers the version of each component when PHP starts the extension,
/// and beside it that of each part a build may leave out, so that a caller
/// can tell whether the build carries it. PHP refuses a constant only for a
/// name in use, and then the module does not start.
pub(crate) extern "C" fn startup(_type: i32, module_number: i32) -> i32 {
    let registered = CARRIED.iter().try_for_each(|carried| {
        let named = carried.to_uppercase().replace('-', "_");
        VERSION.register_constant(&format!("LUNARLIGHT_{named}_VERSION"), module_number)
    });
    registered.map_or(FAILURE, |()| SUCCESS)
}
