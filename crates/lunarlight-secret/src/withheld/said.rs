//! What a message says, kept for another language with every credential in
//! it withheld.

use std::fmt;

use lunarlight_said::{Said, Says};

use super::withheld_text;

/// What a message says in no language, with what reads as a credential in
/// its arguments withheld.
///
/// A message is kept to be told in another language, and is written there
/// from its arguments. So a credential that is withheld from its English
/// alone is shown to whoever reads it in Dutch, and to whoever reads the
/// arguments as JSON. The only way to make one of these is
/// [`of`](Self::of), which withholds from both before anything is kept.
///
/// Like [`Quoted`](super::Quoted), it is a net and not a licence.
///
/// ```
/// use lunarlight_said::Message;
/// use lunarlight_secret::withheld::QuotedSaid;
///
/// let refused = Message::new("acme.refused", "refused with token=hunter2".to_owned())
///     .public("because", "token=hunter2");
/// let (english, kept) = QuotedSaid::of(&refused);
/// assert!(!english.contains("hunter2"));
/// let dutch = kept.told(&|said| Some(format!("geweigerd: {}", said.json())));
/// assert!(!dutch.unwrap().contains("hunter2"));
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct QuotedSaid(Said<'static>);

impl QuotedSaid {
    /// The English of `says`, and what it says in no language, every
    /// credential withheld from both.
    ///
    /// Each text and each text of a list is withheld by itself, whoever may
    /// see it, and those of a message within it. Some are a credential only
    /// beside each other, as a setting's name and its value are. Where the
    /// English still reads as one with each withheld by itself, no argument
    /// is kept but a [`Name`](lunarlight_said::Name), which is a word of the
    /// application's own.
    ///
    /// A message with no argument is the application's own words, and stays
    /// as it is.
    #[must_use]
    pub fn of(says: &(impl Says + ?Sized)) -> (String, Self) {
        let english = says.to_string();
        let said = says.said();
        if said.arguments().is_empty() {
            return (english, Self(said.into_owned()));
        }
        let mut apart = english.clone();
        let said = said.with_texts(&mut |text| {
            let shown = shown(text);
            if let Some(shown) = &shown {
                apart = apart.replace(text, shown);
            }
            shown.unwrap_or_else(|| text.to_owned())
        });
        let said = match shown(&apart) {
            Some(_) => said.without_values(),
            None => said,
        };
        let english = shown(&english).unwrap_or(english);
        (english, Self(said.into_owned()))
    }

    /// What it says in no language.
    #[must_use]
    pub const fn said(&self) -> &Said<'static> {
        &self.0
    }

    /// The message in the words `say` has for it, or nothing where it has
    /// none. What the words and the arguments make together is withheld as
    /// the English is, where there is an argument.
    #[must_use]
    pub fn told(&self, say: &dyn Fn(&Said<'_>) -> Option<String>) -> Option<String> {
        let told = say(&self.0)?;
        if self.0.arguments().is_empty() {
            return Some(told);
        }
        Some(shown(&told).unwrap_or(told))
    }
}

/// As its message shows itself.
impl fmt::Debug for QuotedSaid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

/// `text` as it is safe to show, or nothing where that is how it is: a text
/// with no credential keeps the ends of its lines.
fn shown(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    Some(withheld_text(text)).filter(|shown| *shown != lines.join("\n"))
}

#[cfg(test)]
mod tests;
