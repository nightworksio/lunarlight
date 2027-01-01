//! The form an application's problems are written in for whoever called.

use std::sync::Arc;

use lunarlight_problem::Wire;

use crate::app::App;
use crate::held::Hold;

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The application, writing each problem in the form `wire` in place of
    /// the problem document (RFC 9457), which is the form until it is handed
    /// one.
    ///
    /// It writes each problem a handler answers with, and each refusal
    /// [`App::codes`] names a code for, in the language of its reader where
    /// [`App::readers`] finds one. The status, the `Retry-After` and the
    /// refusal's own headers are the pipeline's, as is the log, which has the
    /// detail whatever the form leaves out.
    ///
    /// A refusal of no code is `about:blank`, a problem document still: an
    /// application whose clients read none names a code for each, or writes it
    /// by [`App::refusals`]. A contract of `lunarlight-moth-contract` says
    /// that errors are problem documents, so an application with another form
    /// publishes a contract of its own.
    ///
    /// ```
    /// use std::task::Poll;
    ///
    /// use lunarlight_moth::App;
    /// use lunarlight_problem::{Problem, Wire};
    ///
    /// lunarlight_problem::codes! {
    ///     index: "https://acme.example/errors",
    ///     CLOSED = { status: 503, title: "Closed", docs: "Come back later." }
    /// }
    ///
    /// /// The form this application's clients read.
    /// struct Ours;
    ///
    /// impl Wire for Ours {
    ///     fn media(&self) -> &str {
    ///         "text/plain; charset=utf-8"
    ///     }
    ///
    ///     fn document(&self, problem: &Problem) -> String {
    ///         format!("{}. {}", problem.what(), problem.todo())
    ///     }
    /// }
    ///
    /// async fn shop() -> Result<(), Problem> {
    ///     Err(Problem::new(CLOSED, "It is closed", "No orders.", "Come back"))
    /// }
    ///
    /// let app = App::new(()).wire(Ours).get("/", shop)?;
    /// let request = http::Request::get("/").body(Vec::<u8>::new())?;
    /// let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
    ///     return Err("the handler answers at once".into());
    /// };
    /// assert_eq!(response.status(), 503);
    /// assert_eq!(response.body(), b"It is closed. Come back");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn wire(mut self, wire: impl Wire + Send + Sync + 'static) -> Self {
        self.pipeline.wire = Arc::new(wire);
        self
    }
}

#[cfg(test)]
mod tests;
