//! `TypeSafe`'s System One API: `POST <base>/systemone`, the state sent as a
//! JSON field of its own apart from the questions, so no text it holds can
//! end it or be read as an instruction, and each question answered with
//! the probability of every option it offers.
//!
//! Images and box questions ask for the `TypeSafe-Danger-Zone-Images`
//! header, and the longer context for `TypeSafe-Danger-Zone-Long-Context`.
//! Whatever `TypeSafe` promises, each answer is checked here against the
//! question it answers: its kind, the options it was offered, and numbers
//! that are probabilities from 0 to 1.
//!
//! <https://docs.typesafe.ai/api/system-one>,
//! <https://docs.typesafe.ai/images> and
//! <https://docs.typesafe.ai/api/errors>.

use std::collections::BTreeMap;

use lunarlight_http::{Flow, Request, Response, Step};
use lunarlight_json::Pointer;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::answer::Usage;
use crate::api::{Api, Limits, Provider};
use crate::ask::ImageType;
use crate::call::envelope;
use crate::error::{InferError, Kind};
use crate::questions::{Question, QuestionType, Questions};
use crate::write::{KeyIn, base64, post, shape, total};

/// The header that lets a request carry an image or a box question.
const IMAGES: &str = "TypeSafe-Danger-Zone-Images";

/// The header that asks for the model's longer context.
const LONG_CONTEXT: &str = "TypeSafe-Danger-Zone-Long-Context";

impl Api {
    /// The call asking `questions` of `TypeSafe`'s API: its request, and the
    /// reading of its answer.
    ///
    /// ```
    /// use lunarlight_llm::{Api, Question, Questions};
    /// use lunarlight_secret::Secret;
    ///
    /// let questions = Questions::new("jev-1.14.0", "I was charged twice.")
    ///     .question("billing", Question::noul("Is this message about billing?"));
    /// let decide = Api::typesafe()
    ///     .key(Secret::new("test-key".to_owned()))?
    ///     .decide(&questions)?;
    /// assert_eq!(
    ///     decide.request().url.expose().as_str(),
    ///     "https://api.typesafe.ai/v1/systemone"
    /// );
    /// // `lunarlight_http::run(decide, &client).await?.answer("billing")` is its answer.
    /// # Ok::<(), lunarlight_llm::InferError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::BadModel`], [`Kind::BadQuestions`] and [`Kind::Unsupported`]
    /// where the questions are not what `TypeSafe` takes, as
    /// [`Questions`] says, and [`Kind::Unsupported`] where this API is not
    /// `TypeSafe`'s: no other provider answers such questions.
    pub fn decide(&self, questions: &Questions) -> Result<Decide, InferError> {
        if self.provider() != Provider::TypeSafe {
            return Err(InferError::new(Kind::Unsupported));
        }
        questions.checked()?;
        let asked: Map<String, Value> = questions
            .questions()
            .iter()
            .map(|(id, question)| (id.clone(), written(question)))
            .collect();
        let mut body = Map::new();
        body.insert("model".to_owned(), Value::from(questions.model()));
        body.insert("state".to_owned(), questions.state().clone());
        body.insert("questions".to_owned(), Value::Object(asked));
        if !questions.images().is_empty() {
            let assets: Map<String, Value> = questions
                .images()
                .iter()
                .map(|(reference, image)| {
                    let format = match image.kind() {
                        ImageType::Png => "png",
                        _ => "jpg",
                    };
                    let asset = json!({
                        "type": "image",
                        "format": format,
                        "data_base64": base64(image),
                    });
                    (reference.clone(), asset)
                })
                .collect();
            body.insert("assets".to_owned(), Value::Object(assets));
        }
        let headers: Vec<(&str, &str)> = [
            questions.sees().then_some((IMAGES, "true")),
            questions.long().then_some((LONG_CONTEXT, "true")),
        ]
        .into_iter()
        .flatten()
        .collect();
        let request = post(
            self,
            "/systemone",
            &Value::Object(body),
            &headers,
            KeyIn::Bearer,
        );
        Ok(Decide {
            limits: self.read_within(),
            asked: questions
                .questions()
                .iter()
                .map(|(id, question)| (id.clone(), question.clone()))
                .collect(),
            request,
        })
    }
}

/// `question` as `TypeSafe` reads it: its kind, its instructions, and its
/// criteria where it has any, a choice's and a yes-or-no question's as an
/// object of what each option means, a score's as a list of its levels.
fn written(question: &Question) -> Value {
    let mut fields = Map::new();
    fields.insert("type".to_owned(), Value::from(question.kind().name()));
    fields.insert("instructions".to_owned(), question.instructions().clone());
    let criteria = match question.kind() {
        QuestionType::Score => Some(Value::Array(question.levels().to_vec())),
        _ if question.options().is_empty() => None,
        _ => Some(Value::Object(question.options().iter().cloned().collect())),
    };
    if let Some(criteria) = criteria {
        fields.insert("criteria".to_owned(), criteria);
    }
    Value::Object(fields)
}

/// One request of questions to `TypeSafe`, held as values: the request to
/// send, and the reading of the answer to it.
///
/// It is a [`Flow`] of one request, so [`run`](lunarlight_http::run) sends it
/// through any client.
#[derive(Debug, Clone)]
pub struct Decide {
    limits: Limits,
    asked: Vec<(String, Question)>,
    request: Request,
}

impl Decide {
    /// The request to send.
    #[must_use]
    pub const fn request(&self) -> &Request {
        &self.request
    }

    /// The decision `response` holds: an answer to every question asked.
    ///
    /// # Errors
    ///
    /// Where `TypeSafe` refused the request, as [`Kind::Unauthorized`],
    /// [`Kind::RateLimited`], [`Kind::Overloaded`],
    /// [`Kind::ContextTooLong`], [`Kind::Rejected`] or
    /// [`Kind::ServerError`]; where its answer is longer or deeper than is
    /// read, or not its API's JSON ([`Kind::Malformed`]); and
    /// [`Kind::OffSchema`] where a question has no answer (`required`), or
    /// its answer is of another kind (`type`), or names an option it was
    /// not offered, or a probability outside 0 to 1, by the question's id
    /// and the field that does not hold.
    pub fn read(&self, response: &Response) -> Result<Decision, InferError> {
        let envelope = envelope(response, &self.limits)?;
        let answered: Answered = shape(envelope)?;
        let usage = answered.usage.map(|counted| Usage {
            input: total(&[counted.input_tokens]),
            output: total(&[counted.output_tokens]),
        });
        let mut answers = BTreeMap::new();
        for (id, question) in &self.asked {
            let judged = answered
                .answers
                .get(id)
                .ok_or("required")
                .and_then(|answer| judged(answer, question));
            match judged {
                Ok(judgement) => {
                    answers.insert(id.clone(), judgement);
                }
                Err(keyword) => {
                    let at = Pointer::root().child(id.as_str()).to_string();
                    return Err(InferError::new(Kind::OffSchema)
                        .placed(at, keyword)
                        .stopped(None, usage));
                }
            }
        }
        Ok(Decision {
            answers,
            usage,
            model: answered.model,
        })
    }
}

impl Flow for Decide {
    type Output = Decision;
    type Error = InferError;

    fn start(&mut self) -> Request {
        self.request.clone()
    }

    /// # Errors
    ///
    /// As [`Decide::read`] says.
    fn answer(&mut self, response: Response) -> Result<Step<Decision>, InferError> {
        self.read(&response).map(Step::Done)
    }
}

#[derive(Deserialize)]
struct Answered {
    model: Option<String>,
    answers: Map<String, Value>,
    usage: Option<Counted>,
}

#[derive(Deserialize)]
struct Counted {
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
}

/// One question's answer: the probability of yes, the option chosen, the
/// level expected, or the box found, each with the model's confidence and
/// the probability of every option where it gives them.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Judgement {
    /// A yes-or-no question's: the probability of yes, from 0 to 1.
    Noul {
        /// The probability of yes.
        yes: f64,
    },
    /// A choice's: the option of the highest probability.
    Choice {
        /// The option chosen, by its name.
        choice: String,
        /// How sure the model is of it, from 0 to 1.
        confidence: f64,
        /// The probability of each option, by its name.
        probabilities: BTreeMap<String, f64>,
    },
    /// A score's: the level the probabilities weigh to, which may fall
    /// between two.
    Score {
        /// The expected level, from 0 to the last.
        score: f64,
        /// How sure the model is of it, from 0 to 1.
        confidence: f64,
        /// The probability of each level, by its place, the first 0.
        probabilities: BTreeMap<usize, f64>,
    },
    /// A box's: its edges as parts of the image's height and width, from
    /// its top and its left.
    Box {
        /// Its top edge.
        top: f64,
        /// Its bottom edge.
        bottom: f64,
        /// Its left edge.
        left: f64,
        /// Its right edge.
        right: f64,
        /// How sure the model is of it, where it says.
        confidence: Option<f64>,
    },
}

impl Judgement {
    /// The kind of question it answers.
    #[must_use]
    pub const fn kind(&self) -> QuestionType {
        match self {
            Self::Noul { .. } => QuestionType::Noul,
            Self::Choice { .. } => QuestionType::Choice,
            Self::Score { .. } => QuestionType::Score,
            Self::Box { .. } => QuestionType::Box,
        }
    }

    /// The answer to a choice, borrowed: the option chosen, how sure the
    /// model is of it, and the probability of each option. `None` where it
    /// answers another kind of question, so a caller that asked only
    /// choices reads them without a branch for every kind it never asked.
    #[must_use]
    pub fn choice(&self) -> Option<Chosen<'_>> {
        match self {
            Self::Choice {
                choice,
                confidence,
                probabilities,
            } => Some(Chosen {
                choice,
                confidence: *confidence,
                probabilities,
            }),
            Self::Noul { .. } | Self::Score { .. } | Self::Box { .. } => None,
        }
    }
}

/// The answer to a choice, borrowed from its [`Judgement`] by
/// [`Judgement::choice`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Chosen<'a> {
    /// The option chosen, by its name: the one of the highest probability.
    pub choice: &'a str,
    /// How sure the model is of it, from 0 to 1.
    pub confidence: f64,
    /// The probability of each option, by its name.
    pub probabilities: &'a BTreeMap<String, f64>,
}

/// What `TypeSafe` answered: an answer to every question asked, by its id,
/// the tokens it counted, and the model it says answered.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    answers: BTreeMap<String, Judgement>,
    usage: Option<Usage>,
    model: Option<String>,
}

impl Decision {
    /// The answer to the question asked by `id`.
    #[must_use]
    pub fn answer(&self, id: &str) -> Option<&Judgement> {
        self.answers.get(id)
    }

    /// Every answer, by its question's id.
    #[must_use]
    pub const fn answers(&self) -> &BTreeMap<String, Judgement> {
        &self.answers
    }

    /// The tokens it cost, where `TypeSafe` counted them.
    #[must_use]
    pub const fn usage(&self) -> Option<Usage> {
        self.usage
    }

    /// The model `TypeSafe` says answered, such as the version an alias
    /// pointed to.
    #[must_use]
    pub fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }
}

/// `answer` read as the answer to `question`, or the field of it that does
/// not hold.
fn judged(answer: &Value, question: &Question) -> Result<Judgement, &'static str> {
    if answer.get("type").and_then(Value::as_str) != Some(question.kind().name()) {
        return Err("type");
    }
    let unit = |field: &'static str| {
        answer
            .get(field)
            .and_then(Value::as_f64)
            .filter(|number| (0.0..=1.0).contains(number))
            .ok_or(field)
    };
    match question.kind() {
        QuestionType::Noul => Ok(Judgement::Noul { yes: unit("noul")? }),
        QuestionType::Choice => {
            let offered = |name: &str| question.options().iter().any(|(option, _)| option == name);
            let choice = answer
                .get("choice")
                .and_then(Value::as_str)
                .filter(|choice| offered(choice))
                .ok_or("choice")?;
            let confidence = unit("confidence")?;
            let probabilities =
                probabilities(answer, |name| offered(name).then(|| name.to_owned()))?;
            Ok(Judgement::Choice {
                choice: choice.to_owned(),
                confidence,
                probabilities,
            })
        }
        QuestionType::Score => {
            // A score has at most `MOST_LEVELS` levels, so its last is
            // written exactly as a float.
            let last = question.levels().len().saturating_sub(1);
            let highest = f64::from(u32::try_from(last).unwrap_or(u32::MAX));
            let score = answer
                .get("score")
                .and_then(Value::as_f64)
                .filter(|score| (0.0..=highest).contains(score))
                .ok_or("score")?;
            let confidence = unit("confidence")?;
            let probabilities = probabilities(answer, |name| level(name, last))?;
            Ok(Judgement::Score {
                score,
                confidence,
                probabilities,
            })
        }
        QuestionType::Box => {
            let found = answer.get("box").ok_or("box")?;
            let edge = |name: &str| {
                found
                    .get(name)
                    .and_then(Value::as_f64)
                    .filter(|edge| (0.0..=1.0).contains(edge))
                    .ok_or("box")
            };
            let confidence = match answer.get("confidence") {
                Some(Value::Null) => None,
                Some(_) => Some(unit("confidence")?),
                None => return Err("confidence"),
            };
            Ok(Judgement::Box {
                top: edge("top")?,
                bottom: edge("bottom")?,
                left: edge("left")?,
                right: edge("right")?,
                confidence,
            })
        }
    }
}

/// The `probabilities` of `answer`, each from 0 to 1, by the key `known`
/// reads each name as, where it is one of the question's.
fn probabilities<K: Ord>(
    answer: &Value,
    known: impl Fn(&str) -> Option<K>,
) -> Result<BTreeMap<K, f64>, &'static str> {
    let field = "probabilities";
    let written = answer.get(field).and_then(Value::as_object).ok_or(field)?;
    written
        .iter()
        .map(|(name, probability)| {
            let key = known(name).ok_or(field)?;
            let probability = probability
                .as_f64()
                .filter(|probability| (0.0..=1.0).contains(probability))
                .ok_or(field)?;
            Ok((key, probability))
        })
        .collect()
}

/// The level `name` writes, as `TypeSafe` names a score's levels by their
/// place in decimal, the first `0`, where it is one up to `last`.
fn level(name: &str, last: usize) -> Option<usize> {
    let canonical = name == "0" || !name.starts_with('0');
    name.parse().ok().filter(|level| {
        canonical && *level <= last && name.bytes().all(|byte| byte.is_ascii_digit())
    })
}

#[cfg(test)]
mod tests;
