//! What a decision model is asked: a state, and named questions of a few
//! fixed kinds about it, each answered with the probability of every option
//! rather than written as text.
//!
//! `TypeSafe`'s System One API is such a model. A question's id is the
//! caller's, never shown to the model; its instructions say what to judge,
//! and its criteria what each option means. The state, the instructions
//! and each meaning are JSON: a text, or an object or an array that puts
//! the data apart from what is asked of it.
//!
//! <https://docs.typesafe.ai/primitives> and
//! <https://docs.typesafe.ai/api/system-one>.

use std::collections::BTreeSet;
use std::fmt;

use serde_json::Value;

use crate::ask::{Image, ImageType, named};
use crate::error::{InferError, Kind};

/// The most options a choice offers: `TypeSafe` takes no more.
pub const MOST_OPTIONS: usize = 255;

/// The most levels a score has: `TypeSafe` takes no more.
pub const MOST_LEVELS: usize = 10;

/// How deep the state, a question's instructions and its criteria may each
/// nest, in objects and arrays: `TypeSafe` refuses deeper.
pub const MOST_STATE_DEPTH: usize = 64;

/// The longest reference to an image, in bytes: `TypeSafe` takes no longer.
pub const MOST_REFERENCE: usize = 1_024;

/// The most bytes every reference to an image takes together: `TypeSafe`
/// takes no more.
pub const MOST_REFERENCES: usize = 65_536;

/// The kind of a question, and of its answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum QuestionType {
    /// Is this true? Answered with the probability of yes.
    Noul,
    /// Which of these options? Answered with the option chosen and the
    /// probability of each.
    Choice,
    /// Which of these ordered levels? Answered with the expected level and
    /// the probability of each.
    Score,
    /// Where is it in the image? Answered with the four edges of a box.
    Box,
}

impl QuestionType {
    /// Every kind.
    pub const ALL: [Self; 4] = [Self::Noul, Self::Choice, Self::Score, Self::Box];

    /// Its name, as `TypeSafe` writes it: `noul`, `choice`, `score` or `box`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Noul => "noul",
            Self::Choice => "choice",
            Self::Score => "score",
            Self::Box => "box",
        }
    }
}

// `QuestionType::named`, the kind whose name a caller or a file wrote, and
// `QuestionType::nearest`, the one a misspelt name most likely meant.
lunarlight_named::named!(QuestionType);

/// One question: its kind, its instructions, and what its options or
/// levels mean.
///
/// Its `Debug` shows its kind, the length of its instructions and how many
/// options and levels it has, never what they say: a question may quote the data it is about.
#[derive(Clone, PartialEq)]
pub struct Question {
    kind: QuestionType,
    instructions: Value,
    options: Vec<(String, Value)>,
    levels: Vec<Value>,
}

impl fmt::Debug for Question {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Question")
            .field("kind", &self.kind)
            .field(
                "instructions",
                &self.instructions.to_string().chars().count(),
            )
            .field("options", &self.options.len())
            .field("levels", &self.levels.len())
            .finish()
    }
}

impl Question {
    /// A question of `kind`, of `instructions`, with nothing more.
    fn of(kind: QuestionType, instructions: impl Into<Value>) -> Self {
        Self {
            kind,
            instructions: instructions.into(),
            options: Vec::new(),
            levels: Vec::new(),
        }
    }

    /// A yes-or-no question, or a statement judged true or false, answered
    /// with the probability of yes.
    #[must_use]
    pub fn noul(instructions: impl Into<Value>) -> Self {
        Self::of(QuestionType::Noul, instructions)
    }

    /// A question that chooses one of its [`option`](Self::option)s.
    #[must_use]
    pub fn choice(instructions: impl Into<Value>) -> Self {
        Self::of(QuestionType::Choice, instructions)
    }

    /// A question that rates against its [`level`](Self::level)s, in
    /// their order, the first level 0.
    #[must_use]
    pub fn score(instructions: impl Into<Value>) -> Self {
        Self::of(QuestionType::Score, instructions)
    }

    /// A question that finds where what `instructions` describe is in the
    /// image the request carries.
    #[must_use]
    pub fn locate(instructions: impl Into<Value>) -> Self {
        Self::of(QuestionType::Box, instructions)
    }

    /// The same question, with what a yes means, of a yes-or-no question.
    #[must_use]
    pub fn yes(self, meaning: impl Into<Value>) -> Self {
        self.option("true", meaning)
    }

    /// The same question, with what a no means, of a yes-or-no question.
    #[must_use]
    pub fn no(self, meaning: impl Into<Value>) -> Self {
        self.option("false", meaning)
    }

    /// The same question, with the option `name`, which means `meaning`,
    /// after its options: of a choice. A meaning of `null` leaves the name
    /// to speak for itself.
    #[must_use]
    pub fn option(mut self, name: impl Into<String>, meaning: impl Into<Value>) -> Self {
        self.options.push((name.into(), meaning.into()));
        self
    }

    /// The same question, with the level `meaning` after its levels: of a
    /// score.
    #[must_use]
    pub fn level(mut self, meaning: impl Into<Value>) -> Self {
        self.levels.push(meaning.into());
        self
    }

    /// Its kind.
    #[must_use]
    pub const fn kind(&self) -> QuestionType {
        self.kind
    }

    /// Its instructions.
    #[must_use]
    pub const fn instructions(&self) -> &Value {
        &self.instructions
    }

    /// Its options, each by its name with what it means, in their order:
    /// a choice's, and a yes-or-no question's `true` and `false`.
    #[must_use]
    pub fn options(&self) -> &[(String, Value)] {
        &self.options
    }

    /// Its levels, in their order: a score's.
    #[must_use]
    pub fn levels(&self) -> &[Value] {
        &self.levels
    }

    /// Whether `TypeSafe` takes it: a choice of 1 to [`MOST_OPTIONS`]
    /// options of different names, none empty; a score of 1 to
    /// [`MOST_LEVELS`] levels and no option; a yes-or-no question of `true`
    /// and `false` at most once each, and no level; and a box of neither.
    fn fits(&self) -> bool {
        let names: BTreeSet<&str> = self.options.iter().map(|(name, _)| name.as_str()).collect();
        let distinct = names.len() == self.options.len() && !names.contains("");
        let options = self.options.len();
        let levels = self.levels.len();
        distinct
            && match self.kind {
                QuestionType::Noul => {
                    levels == 0 && names.iter().all(|name| ["true", "false"].contains(name))
                }
                QuestionType::Choice => levels == 0 && (1..=MOST_OPTIONS).contains(&options),
                QuestionType::Score => options == 0 && (1..=MOST_LEVELS).contains(&levels),
                QuestionType::Box => options == 0 && levels == 0,
            }
    }
}

/// What a decision model is asked: the model by its id, the state, the
/// questions by their ids, the images they refer to, and whether the
/// model's longer context is asked for.
///
/// Every question sees the same state and is answered apart from the
/// others, so a caller asks every question it may need at once.
///
/// Its `Debug` shows the model, the questions' ids and kinds, and the
/// state and the images by their length alone.
#[derive(Clone, PartialEq)]
pub struct Questions {
    model: String,
    state: Value,
    asked: Vec<(String, Question)>,
    assets: Vec<(String, Image)>,
    long: bool,
}

impl fmt::Debug for Questions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let asked: Vec<(&str, QuestionType)> = self
            .asked
            .iter()
            .map(|(id, question)| (id.as_str(), question.kind))
            .collect();
        f.debug_struct("Questions")
            .field("model", &self.model)
            .field("state", &self.state.to_string().chars().count())
            .field("questions", &asked)
            .field("images", &self.assets.len())
            .field("long_context", &self.long)
            .finish()
    }
}

impl Questions {
    /// Questions of `model` about `state`, with none asked yet.
    ///
    /// ```
    /// use lunarlight_llm::{Question, Questions};
    ///
    /// let questions = Questions::new("jev-1.14.0", "I was charged twice. Please refund one.")
    ///     .question("refund", Question::noul("Does the customer ask for a refund?"))
    ///     .question(
    ///         "tone",
    ///         Question::choice("What is the tone of the message?")
    ///             .option("angry", "An upset or hostile message")
    ///             .option("calm", "A neutral or polite message"),
    ///     );
    /// assert_eq!(questions.questions().len(), 2);
    /// ```
    #[must_use]
    pub fn new(model: impl Into<String>, state: impl Into<Value>) -> Self {
        Self {
            model: model.into(),
            state: state.into(),
            asked: Vec::new(),
            assets: Vec::new(),
            long: false,
        }
    }

    /// The same questions, with `question` asked by `id`, which names its
    /// answer and is never shown to the model.
    #[must_use]
    pub fn question(mut self, id: impl Into<String>, question: Question) -> Self {
        self.asked.push((id.into(), question));
        self
    }

    /// The same questions, with `image` in place of every `reference` the
    /// state, an instruction or a meaning holds, whole or within a text.
    /// `TypeSafe` reads PNG and JPEG.
    #[must_use]
    pub fn image(mut self, reference: impl Into<String>, image: Image) -> Self {
        self.assets.push((reference.into(), image));
        self
    }

    /// The same questions, asking for the model's longer context, at the
    /// same price per token and slower.
    #[must_use]
    pub const fn long_context(mut self) -> Self {
        self.long = true;
        self
    }

    /// The model's id.
    #[must_use]
    pub fn model(&self) -> &str {
        &self.model
    }

    /// The state every question is about.
    #[must_use]
    pub const fn state(&self) -> &Value {
        &self.state
    }

    /// The questions, by their ids, in their order.
    #[must_use]
    pub fn questions(&self) -> &[(String, Question)] {
        &self.asked
    }

    /// The images, by their references, in their order.
    #[must_use]
    pub fn images(&self) -> &[(String, Image)] {
        &self.assets
    }

    /// Whether the model's longer context is asked for.
    #[must_use]
    pub const fn long(&self) -> bool {
        self.long
    }

    /// Whether the model is asked to see an image: where one is carried, or
    /// a question finds something in one.
    pub(crate) fn sees(&self) -> bool {
        !self.assets.is_empty()
            || self
                .asked
                .iter()
                .any(|(_, question)| question.kind == QuestionType::Box)
    }

    /// Whether `TypeSafe` takes them.
    ///
    /// # Errors
    ///
    /// [`Kind::BadModel`] where the model's id is not one every provider
    /// names a model by; [`Kind::Unsupported`] where an image is not PNG or
    /// JPEG; and [`Kind::BadQuestions`] where no question is asked, an id
    /// is empty or asked twice, a question does not [`fit`](Question), the
    /// state, an instruction or a question's criteria nest deeper than
    /// [`MOST_STATE_DEPTH`], or an image is empty, or its reference is
    /// empty, blank, longer than [`MOST_REFERENCE`], given twice, or found
    /// in no text, or the references together are longer than
    /// [`MOST_REFERENCES`].
    pub(crate) fn checked(&self) -> Result<(), InferError> {
        named(&self.model)?;
        let bad = || InferError::new(Kind::BadQuestions);
        if self
            .assets
            .iter()
            .any(|(_, image)| !matches!(image.kind(), ImageType::Png | ImageType::Jpeg))
        {
            return Err(InferError::new(Kind::Unsupported));
        }
        let ids: BTreeSet<&str> = self.asked.iter().map(|(id, _)| id.as_str()).collect();
        if ids.is_empty() || ids.len() != self.asked.len() || ids.contains("") {
            return Err(bad());
        }
        let mut texts = Vec::new();
        let mut deepest = depth(&self.state, &mut texts);
        for (_, question) in &self.asked {
            if !question.fits() {
                return Err(bad());
            }
            deepest = deepest.max(depth(&question.instructions, &mut texts));
            let meanings = question
                .options
                .iter()
                .map(|(_, meaning)| meaning)
                .chain(&question.levels);
            let criteria = meanings.fold(0, |most, meaning| most.max(depth(meaning, &mut texts)));
            // The criteria are an object or an array that holds the
            // meanings, a level more.
            let written = !(question.options.is_empty() && question.levels.is_empty());
            deepest = deepest.max(criteria.saturating_add(usize::from(written)));
        }
        if deepest > MOST_STATE_DEPTH {
            return Err(bad());
        }
        let references: BTreeSet<&str> = self
            .assets
            .iter()
            .map(|(reference, _)| reference.as_str())
            .collect();
        let total = references.iter().fold(0_usize, |sum, reference| {
            sum.saturating_add(reference.len())
        });
        let fits = references.len() == self.assets.len()
            && total <= MOST_REFERENCES
            && self.assets.iter().all(|(reference, image)| {
                !reference.trim().is_empty()
                    && reference.len() <= MOST_REFERENCE
                    && !image.bytes().is_empty()
                    && texts.iter().any(|text| text.contains(reference.as_str()))
            });
        if !fits {
            return Err(bad());
        }
        Ok(())
    }
}

/// How deep `value` nests in objects and arrays, a text or a number being
/// none deep, each of its texts pushed onto `texts`. It walks with a stack
/// of its own, so no depth makes it recurse.
fn depth<'v>(value: &'v Value, texts: &mut Vec<&'v str>) -> usize {
    let mut deepest = 0;
    let mut stack = vec![(value, 0_usize)];
    while let Some((value, at)) = stack.pop() {
        match value {
            Value::String(text) => texts.push(text),
            Value::Array(items) => {
                let inner = at.saturating_add(1);
                deepest = deepest.max(inner);
                stack.extend(items.iter().map(|item| (item, inner)));
            }
            Value::Object(members) => {
                let inner = at.saturating_add(1);
                deepest = deepest.max(inner);
                stack.extend(members.values().map(|member| (member, inner)));
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }
    deepest
}

#[cfg(test)]
mod tests;
