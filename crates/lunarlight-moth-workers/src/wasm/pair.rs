//! Two works that share the one alarm a Durable Object has.

use crate::pure::alarm::Woken;
use crate::pure::pair::joined;
use crate::wasm::connections::Object;
use crate::wasm::console::said;
use crate::wasm::objects::{Alarm, Working};

/// Two works of one alarm, as an object has one: each is done whenever it
/// fires, the first and then the second, whatever came of the first.
///
/// So each is woken by the other's instants too, and sets its own with
/// [`Object::wake_within`], which puts off nobody's. Where both fail, the one
/// done again the soonest is answered and the other is a line on the console;
/// both are done again then.
impl<A: Alarm, B: Alarm> Alarm for (A, B) {
    fn woken<'a>(&'a self, object: &'a Object, woken: Woken) -> Working<'a> {
        Box::pin(async move {
            let first = self.0.woken(object, woken).await;
            let second = self.1.woken(object, woken).await;
            let (answer, aside) = joined(first, second);
            if let Some(aside) = aside {
                let told = "one of the two works of an alarm failed beside the other";
                said(None, format_args!("{told}: {}", aside.reason()));
            }
            answer
        })
    }
}
