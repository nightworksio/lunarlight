//! What the mail of a sign-in link says, and the mail as it is sent.
//!
//! The words are the application's: a subject, a text and, where it has
//! one, an HTML part, each written once as the application starts, with
//! a mark where the link goes. The link is written in here, so it reaches
//! the HTML part escaped whatever the application's address of it holds.

use lunarlight_locale::{Tag, fallbacks};
use lunarlight_secret::Secret;

use crate::refused::SignInRefusal;

/// Where the link goes in a mail's text and in its HTML part.
pub const LINK_MARK: &str = "{link}";

/// What setting the refusal of a mail with no place for its link names.
const MAIL: &str = "link's mail";

/// What the mail of a sign-in link says: its subject, its text and, where
/// it has one, its HTML part, each with [`LINK_MARK`] where the link goes.
///
/// The subject is sent as it is written, and holds no link: a subject is
/// shown in a list of mails and kept in logs a mail passes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkMail {
    subject: String,
    text: String,
    html: Option<String>,
}

impl LinkMail {
    /// A mail of the subject `subject` that says `text`, a plain text.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where `text` holds no [`LINK_MARK`]: a
    /// mail that carries no link signs nobody in.
    pub fn new(subject: &str, text: &str) -> Result<Self, SignInRefusal> {
        Ok(Self {
            subject: subject.to_owned(),
            text: marked(text)?,
            html: None,
        })
    }

    /// It, with the HTML part `html` beside its text.
    ///
    /// The link is written where [`LINK_MARK`] stands with `&`, `<`, `>`,
    /// `"` and `'` escaped, so it is put between the quotes of an `href`
    /// and in the words of the part alike. Everything else in `html` is
    /// the application's own, and is sent as it is written.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where `html` holds no [`LINK_MARK`].
    pub fn html(self, html: &str) -> Result<Self, SignInRefusal> {
        Ok(Self {
            html: Some(marked(html)?),
            ..self
        })
    }

    /// The mail that carries `link`: the link as it is in the text, and
    /// escaped in the HTML part.
    pub(crate) fn written(&self, link: Secret<String>) -> Letter {
        let text = self.text.replace(LINK_MARK, link.expose());
        let html = self
            .html
            .as_ref()
            .map(|html| Secret::new(html.replace(LINK_MARK, &escaped(link.expose()))));
        Letter {
            subject: self.subject.clone(),
            text: Secret::new(text),
            html,
            link,
        }
    }
}

/// The mail of a sign-in link in each language the application words it in.
#[derive(Debug, Clone)]
pub(crate) struct Mails {
    first: LinkMail,
    others: Vec<(Tag, LinkMail)>,
}

impl Mails {
    /// `mail` for every reader.
    pub(crate) const fn new(mail: LinkMail) -> Self {
        Self {
            first: mail,
            others: Vec::new(),
        }
    }

    /// The same, saying `mail` to a reader of `language`, in place of any it
    /// said to them before.
    pub(crate) fn also(&mut self, language: &Tag, mail: LinkMail) {
        let language = language.canonical();
        self.others.retain(|(tag, _)| *tag != language);
        self.others.push((language, mail));
    }

    /// The mail for a reader of `language`: in it, or in what is left of it
    /// as subtags are dropped, else the first.
    pub(crate) fn of(&self, language: Option<&Tag>) -> &LinkMail {
        let wanted: Vec<Tag> = language.map(Tag::canonical).into_iter().collect();
        fallbacks(&wanted)
            .iter()
            .find_map(|tag| self.others.iter().find(|(other, _)| other == tag))
            .map_or(&self.first, |(_, mail)| mail)
    }
}

/// `part`, where it holds a place for the link.
fn marked(part: &str) -> Result<String, SignInRefusal> {
    if part.contains(LINK_MARK) {
        Ok(part.to_owned())
    } else {
        Err(SignInRefusal::Setting { what: MAIL })
    }
}

/// `text` as HTML shows it and an attribute's value holds it: each
/// character that begins a tag or a reference, or ends a quoted value,
/// written as its reference.
fn escaped(text: &str) -> String {
    let mut written = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => written.push_str("&amp;"),
            '<' => written.push_str("&lt;"),
            '>' => written.push_str("&gt;"),
            '"' => written.push_str("&quot;"),
            '\'' => written.push_str("&#39;"),
            other => written.push(other),
        }
    }
    written
}

/// The mail of a sign-in link as it is sent: its subject, and its text
/// and its HTML part with the link written in.
///
/// The link signs in whoever follows it, so it and each part that holds
/// it is a [`Secret`]: the `Debug` of a letter shows its subject and
/// nothing else, and a part leaves through `expose`, where the
/// application hands it to what it sends mail with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Letter {
    subject: String,
    text: Secret<String>,
    html: Option<Secret<String>>,
    link: Secret<String>,
}

impl Letter {
    /// Its subject, as the application wrote it.
    #[must_use]
    pub fn subject(&self) -> &str {
        &self.subject
    }

    /// Its plain text, the link in it.
    #[must_use]
    pub const fn text(&self) -> &Secret<String> {
        &self.text
    }

    /// Its HTML part, the link escaped in it, where the application
    /// wrote one.
    #[must_use]
    pub const fn html(&self) -> Option<&Secret<String>> {
        self.html.as_ref()
    }

    /// The link alone: the application's callback with the token as its
    /// parameter, for an application that sends it another way than by
    /// these parts.
    #[must_use]
    pub const fn link(&self) -> &Secret<String> {
        &self.link
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(text: &str) -> Secret<String> {
        Secret::new(text.to_owned())
    }

    #[test]
    fn a_mail_is_written_with_its_link_plain_in_the_text_and_escaped_in_the_html() {
        let mail = LinkMail::new("Sign in to Notes", "Follow {link} to sign in.")
            .unwrap()
            .html("<a href=\"{link}\">Sign in</a> or paste {link}")
            .unwrap();
        let address = "https://notes.example/in?next=/a&b='c'&token=k.p.s";
        let letter = mail.written(link(address));
        assert_eq!(letter.subject(), "Sign in to Notes");
        assert_eq!(
            letter.text().expose(),
            "Follow https://notes.example/in?next=/a&b='c'&token=k.p.s to sign in."
        );
        let escaped = "https://notes.example/in?next=/a&amp;b=&#39;c&#39;&amp;token=k.p.s";
        assert_eq!(
            letter.html().unwrap().expose(),
            &format!("<a href=\"{escaped}\">Sign in</a> or paste {escaped}")
        );
        assert_eq!(letter.link().expose(), address);
    }

    #[test]
    fn a_mail_with_no_html_part_is_sent_with_none() {
        let mail = LinkMail::new("Sign in", "{link}").unwrap();
        let letter = mail.written(link("https://notes.example/in?token=t"));
        assert_eq!(letter.html(), None);
        assert_eq!(letter.text().expose(), "https://notes.example/in?token=t");
    }

    #[test]
    fn the_subject_is_sent_as_it_is_written() {
        let mail = LinkMail::new("Your {link}", "{link}").unwrap();
        let letter = mail.written(link("https://notes.example/in?token=t"));
        assert_eq!(letter.subject(), "Your {link}");
    }

    #[test]
    fn a_part_with_no_place_for_the_link_is_the_applications_fault() {
        let unmarked = Err(SignInRefusal::Setting {
            what: "link's mail",
        });
        assert_eq!(LinkMail::new("Sign in", "Follow the link."), unmarked);
        assert_eq!(LinkMail::new("Sign in", ""), unmarked);
        let mail = LinkMail::new("Sign in", "{link}").unwrap();
        assert_eq!(mail.clone().html("<p>Sign in</p>"), unmarked);
        assert_eq!(mail.clone().html("<p>{link}</p>").map(|_| ()), Ok(()));
        // The text a part is refused for stays as it was.
        assert_eq!(mail, LinkMail::new("Sign in", "{link}").unwrap());
        assert_eq!(LINK_MARK, "{link}");
    }

    #[test]
    fn every_character_that_ends_a_value_or_begins_a_tag_is_escaped() {
        assert_eq!(escaped("a&b<c>d\"e'f"), "a&amp;b&lt;c&gt;d&quot;e&#39;f");
        assert_eq!(escaped("&&"), "&amp;&amp;");
        assert_eq!(escaped("plain-._~/?=%20é"), "plain-._~/?=%20é");
        assert_eq!(escaped(""), "");
    }

    #[test]
    fn a_letter_shows_its_subject_and_no_part_that_holds_the_link() {
        let mail = LinkMail::new("Sign in", "Follow {link}")
            .unwrap()
            .html("<a href=\"{link}\">in</a>")
            .unwrap();
        let letter = mail.written(link("https://notes.example/in?token=k.secret.s"));
        let shown = format!("{letter:?}");
        assert!(
            shown.starts_with("Letter { subject: \"Sign in\", "),
            "{shown}"
        );
        assert!(!shown.contains("k.secret.s"), "{shown}");
        assert!(!shown.contains("notes.example"), "{shown}");
        assert!(!shown.contains("Follow"), "{shown}");
    }

    #[test]
    fn a_mail_is_in_the_nearest_language_it_is_worded_in() {
        let worded = |subject: &str| LinkMail::new(subject, "{link}").unwrap();
        let tag = |text: &str| -> Tag { text.parse().unwrap() };
        let mut mails = Mails::new(worded("Sign in"));
        mails.also(&tag("nl"), worded("Oud"));
        mails.also(&tag("NL"), worded("Inloggen"));
        mails.also(&tag("pt-BR"), worded("Entrar"));
        assert_eq!(mails.others.len(), 2);
        for (language, subject) in [
            (Some("nl"), "Inloggen"),
            (Some("nl-BE"), "Inloggen"),
            (Some("pt-BR"), "Entrar"),
            (Some("pt"), "Sign in"),
            (Some("fr"), "Sign in"),
            (None, "Sign in"),
        ] {
            let mail = mails.of(language.map(tag).as_ref());
            assert_eq!(mail.subject, subject, "{language:?}");
        }
    }
}
