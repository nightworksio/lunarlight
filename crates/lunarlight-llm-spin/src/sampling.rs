//! How the next token is drawn, which Spin's `llm` interface is asked with
//! beside the model, the prompt and the most tokens.

#[cfg(any(test, all(target_os = "wasi", target_env = "p2")))]
use lunarlight_llm::Inference;

/// How the next token is drawn: what Spin's `inferencing-params` carry but
/// the most tokens, which the ask sets.
///
/// The temperature here is the one the model is asked at where the ask sets
/// none; where it sets one, the ask's holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sampling {
    /// How much the model is kept from repeating tokens.
    pub repeat_penalty: f32,
    /// How many of the last tokens the repeat penalty is applied to.
    pub repeat_penalty_last_n: u32,
    /// The randomness with which the next token is drawn, where the ask
    /// sets no temperature.
    pub temperature: f32,
    /// How many of the likeliest next tokens it is drawn from.
    pub top_k: u32,
    /// The total probability of the likeliest next tokens it is drawn from.
    pub top_p: f32,
}

/// [`Sampling::SPIN`].
impl Default for Sampling {
    fn default() -> Self {
        Self::SPIN
    }
}

impl Sampling {
    /// Spin's own, as its SDKs set them where a component gives none: a
    /// repeat penalty of 1.1 over the last 64 tokens, a temperature of 0.8,
    /// and the next token drawn from the likeliest 40 up to a probability
    /// of 0.9.
    pub const SPIN: Self = Self {
        repeat_penalty: 1.1,
        repeat_penalty_last_n: 64,
        temperature: 0.8,
        top_k: 40,
        top_p: 0.9,
    };

    /// The most tokens `inference` asks for, and these, at the temperature
    /// it asks at where its ask set one.
    #[cfg(any(test, all(target_os = "wasi", target_env = "p2")))]
    pub(crate) fn of(self, inference: &Inference) -> (u32, Self) {
        let temperature = inference
            .temperature()
            .and_then(narrowed)
            .unwrap_or(self.temperature);
        (
            inference.most_tokens(),
            Self {
                temperature,
                ..self
            },
        )
    }
}

/// `temperature` as the nearest `f32`, which Spin's parameters carry. An ask
/// holds it from 0 to `lunarlight_llm::MOST_TEMPERATURE`, well within an
/// `f32`'s range, so only its last digits round; it is read from its
/// shortest decimal, the one rounding to an `f32` that needs no cast.
#[cfg(any(test, all(target_os = "wasi", target_env = "p2")))]
fn narrowed(temperature: f64) -> Option<f32> {
    temperature.to_string().parse().ok()
}

#[cfg(test)]
mod tests;
