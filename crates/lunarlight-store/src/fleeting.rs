//! The promise that nothing of a store outlives its process, as a type.

use std::sync::Arc;

/// A store that keeps what it holds in the memory of its process alone, so that
/// nothing of it is there once the process ends, and nobody reads it but the process.
///
/// A component that is to keep what must not be written down, such as an answer that
/// says `Cache-Control: no-store`, asks for `K: Kv + Fleeting`, and an application that
/// hands it a store on a disk or a server does not compile.
///
/// A store implements it where that is so however the store is made. A wrapper has it
/// where what it wraps does, and so have a reference, a `Box` and an `Arc`. It says
/// nothing of a system that writes a process's memory to a swap file or a dump.
///
/// ```compile_fail,E0277
/// use lunarlight_store::{Fleeting, Kv};
///
/// fn keeps_what_is_shown_once<K: Kv + Fleeting>(_: K) {}
///
/// fn chosen_at_run_time(kv: Box<dyn lunarlight_store::DynKv>) {
///     keeps_what_is_shown_once(kv);
/// }
/// ```
pub trait Fleeting {}

impl<K: Fleeting + ?Sized> Fleeting for &K {}

impl<K: Fleeting + ?Sized> Fleeting for Box<K> {}

impl<K: Fleeting + ?Sized> Fleeting for Arc<K> {}
