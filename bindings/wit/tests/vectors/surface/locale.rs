//! `locale`, over the component.

use serde_json::{Value, json};

use super::{Failure, failed, lean, named, written};
use crate::caller::nightworksio::lunarlight::locale as wit;

impl From<wit::Failure> for Failure {
    fn from(failure: wit::Failure) -> Self {
        failed(&failure.kind, failure.message, named("subtag"))
    }
}

fn texts(json: &str) -> Vec<String> {
    serde_json::from_str(json).unwrap()
}

fn spelling(name: &str) -> wit::Spelling {
    serde_json::from_value(name.into()).unwrap()
}

#[derive(Debug)]
pub struct Tag(wit::Tag);

impl PartialEq for Tag {
    fn eq(&self, other: &Self) -> bool {
        self.text() == other.text()
    }
}

impl Tag {
    pub fn parse(text: &[u8]) -> Result<Self, Failure> {
        Ok(Self(wit::Tag::parse(text)?))
    }

    pub fn named(name: &[u8]) -> Option<Self> {
        wit::Tag::named(name).map(Self)
    }

    pub fn text(&self) -> String {
        self.0.text()
    }

    pub fn parts(&self) -> String {
        let mut parts = lean(serde_json::to_value(self.0.parts().unwrap()).unwrap());
        if parts["variants"] == json!([]) {
            parts.as_object_mut().unwrap().remove("variants");
        }
        parts.to_string()
    }

    pub fn canonical(&self) -> Self {
        Self(self.0.canonical())
    }

    pub fn validate(&self) -> Result<(), Failure> {
        Ok(self.0.validate()?)
    }

    pub fn maximize(&self) -> Result<Self, Failure> {
        Ok(Self(self.0.maximize()?))
    }

    pub fn minimize(&self) -> Result<Self, Failure> {
        Ok(Self(self.0.minimize()?))
    }

    pub fn english_name(&self) -> Option<String> {
        self.0.english_name()
    }

    pub fn own_name(&self) -> Option<String> {
        self.0.own_name()
    }

    pub fn direction(&self) -> Value {
        json!(self.0.direction())
    }

    pub fn addressing(&self) -> String {
        written(&self.0.addressing().unwrap())
    }

    pub fn address_marks(&self, text: &str) -> String {
        match self.0.address_marks(text).unwrap() {
            wit::AddressMarks::Words(marks) => json!({ "addressing": "words", "marks": marks }),
            wit::AddressMarks::OneWay => json!({ "addressing": "one_way" }),
            wit::AddressMarks::Unknown => json!({ "addressing": "unknown" }),
        }
        .to_string()
    }
}

#[derive(Debug)]
pub struct Range(wit::Range);

impl Range {
    pub fn parse(text: &[u8]) -> Result<Self, Failure> {
        Ok(Self(wit::Range::parse(text)?))
    }
}

pub struct AcceptLanguage(wit::AcceptLanguage);

impl AcceptLanguage {
    pub fn read(header: &[u8]) -> Self {
        Self(wit::AcceptLanguage::read(header))
    }

    pub fn ranges(&self) -> String {
        written(&self.0.ranges().unwrap())
    }

    pub fn refused(&self) -> String {
        written(&self.0.refused().unwrap())
    }

    pub fn lookup(&self, available: &str) -> Result<String, Failure> {
        Ok(written(&self.0.lookup(&texts(available))?))
    }
}

pub fn is_iso_639_1(code: &[u8]) -> bool {
    wit::is_iso639_one(code)
}

pub fn shortened(text: &str) -> String {
    written(&wit::shortened(text).unwrap())
}

pub fn filter(ranges: &str, available: &str) -> Result<String, Failure> {
    Ok(written(&wit::filter(&texts(ranges), &texts(available))?))
}

pub fn lookup(ranges: &str, available: &str) -> Result<String, Failure> {
    Ok(written(&wit::lookup(&texts(ranges), &texts(available))?))
}

pub fn fallbacks(tags: &str) -> Result<String, Failure> {
    Ok(written(&wit::fallbacks(&texts(tags))?))
}

pub fn read_spelled(name: &str, text: &[u8]) -> Result<Tag, Failure> {
    Ok(Tag(wit::read_spelled(spelling(name), text)?))
}

pub fn read_any_spelled(text: &[u8]) -> Result<(Tag, &'static str), Failure> {
    let (tag, spelling) = wit::read_any_spelled(text)?;
    let name = match spelling {
        wit::Spelling::Posix => "posix",
        wit::Spelling::Android => "android",
        wit::Spelling::Underscored => "underscored",
        wit::Spelling::Bcp47 => "bcp47",
    };
    Ok((Tag(tag), name))
}

pub fn write_spelled(name: &str, tag: &Tag) -> Result<String, Failure> {
    Ok(wit::write_spelled(spelling(name), &tag.0)?)
}

#[test]
fn a_range_matches_the_tags_it_asks_for() {
    let (dutch, flemish) = (Tag::parse(b"nl").unwrap(), Tag::parse(b"nl-BE").unwrap());
    let range = wit::Range::of(&dutch.0);
    assert_eq!(range.text(), "nl");
    assert!(range.matches(&flemish.0));
    assert!(!wit::Range::of(&flemish.0).matches(&dutch.0));
}
