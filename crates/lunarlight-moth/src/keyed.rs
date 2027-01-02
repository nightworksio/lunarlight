//! Which of an application's routes are asked with an `Idempotency-Key`,
//! as what describes the routes to a client reads it.

use http::Method;
use lunarlight_http::Keyed;

use crate::app::App;
use crate::held::Hold;

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// Whether a request to the route of `method` and `template`, its whole
    /// template, names an `Idempotency-Key`, as the innermost group that
    /// says so has it: what a contract of the application's routes says of
    /// it too. None where the route is asked with none, one of a method that
    /// is sent again with no harm among them, and where the application is
    /// built without the `idempotency` feature.
    #[must_use]
    pub fn keyed(&self, method: &Method, template: &str) -> Option<Keyed> {
        self.pipeline
            .asking
            .iter()
            .find(|(of, written, _)| of == method && written == template)
            .map(|(_, _, keyed)| *keyed)
    }
}
