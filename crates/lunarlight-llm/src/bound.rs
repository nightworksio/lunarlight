//! The port a model a host runs beside its caller is asked through, so
//! that code which asks one is written once for every host, and the host's
//! adapter is no more than the call to its binding.

use crate::answer::Answer;
use crate::error::InferError;
use crate::infer::Inference;

lunarlight_port::port! {
    /// A host that runs models beside its caller, reached through its
    /// binding rather than a URL: Workers AI's `env.AI` in a Worker, or
    /// Spin's `llm` interface in a component.
    ///
    /// A plain trait whose method returns a `Send` future, with no runtime
    /// named, as every port is. An implementation hands the binding what an
    /// [`Inference`] holds for its host, the inputs or the prompt, and reads
    /// what the binding hands back with [`Inference::read`], or
    /// [`Inference::read_counted`] where the host counts the tokens apart,
    /// and what it throws with [`Inference::failed`]. So every host's answer
    /// is bounded, held to the schema and told apart by its kind here, as a
    /// provider's is over HTTP.
    ///
    /// A reference to a host, a `Box` of one and an `Arc` of one are each a
    /// host, and `Box<dyn DynInfer>` is how a caller hands over the one it
    /// chose at run time.
    pub trait Infer: Sync {
        /// The answer of the model `inference` asks.
        ///
        /// # Errors
        ///
        /// [`Kind::Unsupported`](crate::Kind::Unsupported) where `inference`
        /// asks a model another host runs; what the binding threw, as
        /// [`Inference::failed`] tells it; and what [`Inference::read`]
        /// refuses of what it handed back.
        fn infer(&self, inference: &Inference) -> impl Future<Output = Result<Answer, InferError>> + Send => infer_boxed;
    }

    /// [`Infer`] as a trait object: every `Infer` is one.
    ///
    /// `Infer` itself cannot be made into an object, because its method
    /// returns a future of a type of its own. This is the same port with the
    /// future boxed, for the caller that chooses a host at run time; a
    /// `dyn DynInfer` is an [`Infer`] again.
    pub trait DynInfer;
}

#[cfg(test)]
mod tests;
