//! Language tags, ranges, `Accept-Language`, and how systems spell them.

use lunarlight_bridge::{Failure as Failed, locale};
use serde_json::{Value, json};

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::locale::{
    AcceptLanguage, AddressMarks, Addressing, Direction, Failure, Guest, GuestAcceptLanguage,
    GuestRange, GuestTag, Parts, Range, Refusal, Spelling, Tag, TagBorrow,
};
use crate::crossing::{Answer, answered, kind, listed, quiet};

impl From<Failed> for Failure {
    fn from(failure: Failed) -> Self {
        let subtag = failure.detail.get("subtag").cloned();
        Self {
            kind: kind(&failure, subtag, Refusal::Other),
            said: crate::said::of(&failure),
            message: failure.message,
        }
    }
}

/// The name of `spelling`, as the bridge takes it.
const fn name(spelling: Spelling) -> &'static str {
    match spelling {
        Spelling::Posix => "posix",
        Spelling::Android => "android",
        Spelling::Underscored => "underscored",
        Spelling::Bcp47 => "bcp47",
    }
}

/// A language tag.
pub struct Tagged(locale::Tag);

/// `tag` as a handle.
fn tag(tag: locale::Tag) -> Tag {
    Tag::new(Tagged(tag))
}

impl GuestTag for Tagged {
    fn parse(text: Vec<u8>) -> Result<Tag, Failure> {
        quiet();
        Ok(tag(locale::Tag::parse(&text)?))
    }

    fn named(name: Vec<u8>) -> Option<Tag> {
        quiet();
        locale::Tag::named(&name).map(tag)
    }

    fn text(&self) -> String {
        self.0.text()
    }

    fn parts(&self) -> Parts {
        answered(&self.0.parts()).unwrap_or_else(|_| Parts {
            tag: self.0.text(),
            language: None,
            extlang: None,
            script: None,
            region: None,
            variants: Vec::new(),
            extensions: None,
            private_use: None,
        })
    }

    fn canonical(&self) -> Tag {
        tag(self.0.canonical())
    }

    fn validate(&self) -> Result<(), Failure> {
        Ok(self.0.validate()?)
    }

    fn maximize(&self) -> Result<Tag, Failure> {
        Ok(tag(self.0.maximize()?))
    }

    fn minimize(&self) -> Result<Tag, Failure> {
        Ok(tag(self.0.minimize()?))
    }

    fn english_name(&self) -> Option<String> {
        self.0.english_name()
    }

    fn own_name(&self) -> Option<String> {
        self.0.own_name()
    }

    fn direction(&self) -> Direction {
        if self.0.direction() == "rtl" {
            Direction::Rtl
        } else {
            Direction::Ltr
        }
    }

    fn addressing(&self) -> Addressing {
        answered(&self.0.addressing()).unwrap_or(Addressing::Unknown)
    }

    fn address_marks(&self, text: String) -> AddressMarks {
        let read = |answer: String| -> Result<AddressMarks, Failed> {
            let mut answer = Answer::of(&answer)?;
            let known: Value = answer.field("addressing")?;
            Ok(match known.as_str() {
                Some("words") => AddressMarks::Words(answer.field("marks")?),
                Some("one_way") => AddressMarks::OneWay,
                _ => AddressMarks::Unknown,
            })
        };
        read(self.0.address_marks(&text)).unwrap_or(AddressMarks::Unknown)
    }
}

/// A range of languages.
pub struct Ranged(locale::Range);

impl GuestRange for Ranged {
    fn parse(text: Vec<u8>) -> Result<Range, Failure> {
        quiet();
        Ok(Range::new(Self(locale::Range::parse(&text)?)))
    }

    fn of(tag: TagBorrow<'_>) -> Range {
        Range::new(Self(locale::Range::of(&tag.get::<Tagged>().0)))
    }

    fn text(&self) -> String {
        self.0.text()
    }

    fn matches(&self, tag: TagBorrow<'_>) -> bool {
        self.0.matches(&tag.get::<Tagged>().0)
    }
}

/// What a header asks for.
pub struct Accepted(locale::AcceptLanguage);

impl GuestAcceptLanguage for Accepted {
    fn read(header: Vec<u8>) -> AcceptLanguage {
        quiet();
        AcceptLanguage::new(Self(locale::AcceptLanguage::read(&header)))
    }

    fn ranges(&self) -> Vec<String> {
        answered(&self.0.ranges()).unwrap_or_default()
    }

    fn refused(&self) -> Vec<String> {
        answered(&self.0.refused()).unwrap_or_default()
    }

    fn lookup(&self, available: Vec<String>) -> Result<Option<u32>, Failure> {
        Ok(answered(&self.0.lookup(&listed(&available))?)?)
    }
}

impl Guest for Component {
    type AcceptLanguage = Accepted;
    type Range = Ranged;
    type Tag = Tagged;

    fn is_iso639_one(code: Vec<u8>) -> bool {
        quiet();
        locale::is_iso_639_1(&code)
    }

    fn shortened(text: String) -> Vec<String> {
        quiet();
        answered(&locale::shortened(&text)).unwrap_or_default()
    }

    fn filter(ranges: Vec<String>, available: Vec<String>) -> Result<Vec<u32>, Failure> {
        quiet();
        Ok(answered(&locale::filter(
            &listed(&ranges),
            &listed(&available),
        )?)?)
    }

    fn lookup(ranges: Vec<String>, available: Vec<String>) -> Result<Option<u32>, Failure> {
        quiet();
        Ok(answered(&locale::lookup(
            &listed(&ranges),
            &listed(&available),
        )?)?)
    }

    fn fallbacks(tags: Vec<String>) -> Result<Vec<String>, Failure> {
        quiet();
        Ok(answered(&locale::fallbacks(&listed(&tags))?)?)
    }

    fn read_spelled(spelling: Spelling, text: Vec<u8>) -> Result<Tag, Failure> {
        quiet();
        Ok(tag(locale::read_spelled(name(spelling), &text)?))
    }

    fn read_any_spelled(text: Vec<u8>) -> Result<(Tag, Spelling), Failure> {
        quiet();
        let (read, spelling) = locale::read_any_spelled(&text)?;
        let spelling = answered(&json!(spelling).to_string())?;
        Ok((tag(read), spelling))
    }

    fn write_spelled(spelling: Spelling, tag: TagBorrow<'_>) -> Result<String, Failure> {
        Ok(locale::write_spelled(
            name(spelling),
            &tag.get::<Tagged>().0,
        )?)
    }
}
