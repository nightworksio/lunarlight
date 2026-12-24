//! Every vector under `vectors/locale/`, answered by this crate.
//!
//! What a vector's `input` and `expect` hold is in
//! `vectors/locale/README.md`, for every implementation that reads them. The
//! directory is read when the test runs, so a vector added since the last
//! build is answered with the others.

#[cfg(test)]
mod runner {
    use std::str::FromStr;

    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use lunarlight_locale::{
        AcceptLanguage, Address, AddressWord, AddressWords, Range, Spelling, Tag, TagError,
        fallbacks, filter, is_iso_639_1, lookup, shortened,
    };
    use lunarlight_testkit::vectors::Vector;
    use serde_json::{Value, json};

    fn texts(value: &Value) -> Vec<&str> {
        value
            .as_array()
            .unwrap()
            .iter()
            .map(|text| text.as_str().unwrap())
            .collect()
    }

    /// The bytes a base64 text of a vector stands for.
    fn bytes(text: &str) -> Vec<u8> {
        STANDARD.decode(text).unwrap()
    }

    fn parse(text: &str) -> Result<Value, TagError> {
        let read = text.parse();
        assert_eq!(Tag::from_bytes(text.as_bytes()), read, "{text}");
        assert_eq!(
            Range::from_bytes(text.as_bytes()),
            text.parse::<Range>(),
            "{text}"
        );
        Ok(parts(&read?))
    }

    /// The tag `text` is the base64 of, read from its bytes.
    fn parse_bytes(text: &str) -> Result<Value, TagError> {
        let bytes = bytes(text);
        let read = Tag::from_bytes(&bytes);
        // A range is refused for its length and its bytes as a tag is.
        if let Err(error @ (TagError::TooLong | TagError::NotUtf8)) = &read {
            assert_eq!(Range::from_bytes(&bytes), Err(error.clone()), "{text}");
        }
        Ok(parts(&read?))
    }

    fn parts(tag: &Tag) -> Value {
        assert_eq!(tag.to_string().parse(), Ok(tag.clone()));
        let variants: Vec<_> = tag.variants().collect();
        let mut parts = json!({
            "tag": tag.as_str(),
            "language": tag.language(),
            "extlang": tag.extlang(),
            "script": tag.script(),
            "region": tag.region(),
            "variants": (!variants.is_empty()).then_some(variants),
            "extensions": tag.extensions(),
            "private_use": tag.private_use(),
        });
        parts
            .as_object_mut()
            .unwrap()
            .retain(|_, part| !part.is_null());
        parts
    }

    fn canonical(text: &str) -> Result<Value, TagError> {
        let canonical = text.parse::<Tag>()?.canonical();
        assert_eq!(canonical.canonical(), canonical);
        Ok(json!(canonical.as_str()))
    }

    fn validate(text: &str) -> Result<Value, TagError> {
        text.parse::<Tag>()?.validate()?;
        Ok(json!(true))
    }

    /// The tags or the ranges in a list such as `nl-BE, en`.
    fn listed<T: FromStr>(text: &str) -> Result<Vec<T>, T::Err> {
        text.split(", ").map(str::parse).collect()
    }

    fn tags<'a>(tags: impl IntoIterator<Item = &'a Tag>) -> Value {
        tags.into_iter().map(Tag::as_str).collect()
    }

    fn ranges(ranges: &[Range]) -> Value {
        ranges.iter().map(Range::as_str).collect()
    }

    fn accept(header: &str, available: &[Tag]) -> Value {
        let accept = AcceptLanguage::read(header);
        assert_eq!(
            AcceptLanguage::read_bytes(header.as_bytes()),
            accept,
            "{header}"
        );
        accepted(&accept, available)
    }

    fn accepted(accept: &AcceptLanguage, available: &[Tag]) -> Value {
        json!({
            "ranges": ranges(accept.ranges()),
            "refused": ranges(accept.refused()),
            "lookup": accept.lookup(available).map(Tag::as_str),
        })
    }

    /// The system named by the `spelling` beside what is asked.
    fn spelling(input: &Value) -> Spelling {
        let name = input["spelling"].as_str().unwrap();
        Spelling::named(name).unwrap_or_else(|| panic!("{name:?} is no spelling"))
    }

    /// The tag a text spells, and how it is written back.
    fn read(spelling: Spelling, text: &str) -> Result<Value, TagError> {
        let read = spelling.read(text);
        assert_eq!(spelling.read_bytes(text.as_bytes()), read, "{text}");
        written(spelling, &read?)
    }

    fn written(spelling: Spelling, tag: &Tag) -> Result<Value, TagError> {
        Ok(json!({ "tag": tag.as_str(), "written": spelling.write(tag)? }))
    }

    /// The spelling of a tag, which reads as the same tag.
    fn write(spelling: Spelling, text: &str) -> Result<Value, TagError> {
        let tag: Tag = text.parse()?;
        let written = spelling.write(&tag)?;
        assert_eq!(spelling.read(&written), Ok(tag), "{written}");
        Ok(json!(written))
    }

    /// The tag a text spells in whichever system wrote it, that system, and
    /// how it writes the tag back.
    fn spelled(text: &str) -> Result<Value, TagError> {
        let read = Spelling::read_any(text);
        assert_eq!(Spelling::read_any_bytes(text.as_bytes()), read, "{text}");
        told(read?)
    }

    fn told((tag, spelling): (Tag, Spelling)) -> Result<Value, TagError> {
        assert_eq!(spelling.read(&spelling.write(&tag)?).as_ref(), Ok(&tag));
        Ok(json!({
            "tag": tag.as_str(),
            "spelling": spelling.name(),
            "written": spelling.write(&tag)?,
        }))
    }

    /// The tag, or the kind of the error it is refused with.
    fn either(tag: &Result<Tag, TagError>) -> Value {
        match tag {
            Ok(tag) => json!(tag.as_str()),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    /// The tag with what CLDR finds likely added, and taken away. Each comes
    /// back from the other.
    fn likely(text: &str) -> Result<Value, TagError> {
        let tag: Tag = text.parse()?;
        let (max, min) = (tag.maximize(), tag.minimize());
        if let (Ok(max), Ok(min)) = (&max, &min) {
            assert_eq!(min.maximize().as_ref(), Ok(max), "{text}");
            assert_eq!(max.minimize().as_ref(), Ok(min), "{text}");
        }
        Ok(json!({ "maximize": either(&max), "minimize": either(&min) }))
    }

    /// What CLDR calls the language of a tag in English and in that language.
    fn names(text: &str) -> Result<Value, TagError> {
        let tag: Tag = text.parse()?;
        Ok(json!({ "english": tag.english_name(), "own": tag.own_name() }))
    }

    /// The language a name is of, which is named so again.
    fn named(text: &str) -> Value {
        let tag = Tag::named(text);
        if let Some(tag) = &tag {
            let names = [tag.english_name(), tag.own_name()];
            assert!(
                names
                    .into_iter()
                    .flatten()
                    .any(|name| Tag::named(name).as_ref() == Some(tag)),
                "{text}"
            );
        }
        json!(tag.as_ref().map(Tag::as_str))
    }

    /// A word of address, as a vector describes it.
    fn described(word: AddressWord) -> Value {
        json!({
            "word": word.as_str(),
            "exact": word.is_exact(),
            "ambiguous": word.is_ambiguous(),
            "ambiguous_at_start": word.is_ambiguous_at_start(),
        })
    }

    /// What is known of how the language of a tag addresses its reader, and
    /// its words of each way where it has them.
    fn address_words(tag: &Tag) -> Value {
        let addressing = tag.addressing();
        let mut answer = json!({ "addressing": addressing.name() });
        if let Some(words) = addressing.words() {
            for address in [Address::Formal, Address::Informal] {
                answer[address.name()] = words
                    .words()
                    .filter(|word| word.address() == address)
                    .map(described)
                    .collect();
            }
        }
        answer
    }

    /// The words of address in `text`, for a language that has them. Each
    /// is after the one before it, and is one of the language's words where
    /// the text has it.
    fn marks(words: &AddressWords, text: &str) -> Value {
        let mut end = 0;
        let marks = words.marks(text).into_iter().map(|mark| {
            let (range, word) = (mark.range(), mark.word());
            let written = &text[range.clone()];
            assert!(
                end <= range.start && !written.is_empty(),
                "{text}: {range:?}"
            );
            assert!(words.words().any(|held| held == word), "{text}: {word:?}");
            let same = if word.is_exact() {
                written == word.as_str()
            } else {
                // A language's own capitals, which the data's are among.
                written.to_lowercase() == word.as_str()
            };
            assert!(same, "{text}: {written} is not {word:?}");
            end = range.end;
            json!({
                "address": mark.address().name(),
                "word": word.as_str(),
                "ambiguous": mark.is_ambiguous(),
                "start": range.start,
                "end": range.end,
            })
        });
        marks.collect()
    }

    /// What is known of how `language` addresses its reader, and the words
    /// of address in `text` where it has them.
    fn address_marks(language: &Tag, text: &str) -> Value {
        let addressing = language.addressing();
        let mut answer = json!({ "addressing": addressing.name() });
        if let Some(words) = addressing.words() {
            answer["marks"] = marks(&words, text);
        }
        answer
    }

    /// What `answer` gives for each of the texts, under the text.
    fn each(texts: &Value, answer: impl Fn(&str) -> Result<Value, TagError>) -> Value {
        self::texts(texts)
            .into_iter()
            .map(|text| {
                let answer = answer(text).unwrap_or_else(|error| json!({ "error": error.kind() }));
                (text.to_owned(), answer)
            })
            .collect()
    }

    fn answer(input: &Value) -> Value {
        let available: Vec<Tag> = input.get("available").map_or_else(Vec::new, |available| {
            texts(available)
                .into_iter()
                .map(|tag| tag.parse().unwrap())
                .collect()
        });
        let (asked, given) = input
            .as_object()
            .unwrap()
            .iter()
            .find(|(key, _)| {
                !["available", "spelling", "base64", "language"].contains(&key.as_str())
            })
            .unwrap();
        if input["base64"] == json!(true) {
            return match asked.as_str() {
                "parse" => each(given, parse_bytes),
                "accept" => each(given, |text| {
                    Ok(accepted(
                        &AcceptLanguage::read_bytes(&bytes(text)),
                        &available,
                    ))
                }),
                "read" => each(given, |text| {
                    written(spelling(input), &spelling(input).read_bytes(&bytes(text))?)
                }),
                "spelled" => each(given, |text| told(Spelling::read_any_bytes(&bytes(text))?)),
                other => panic!("{other} is not asked of bytes"),
            };
        }
        match asked.as_str() {
            "parse" => each(given, parse),
            "canonical" => each(given, canonical),
            "validate" => each(given, validate),
            "fallbacks" => each(given, |text| Ok(tags(&fallbacks(&listed(text)?)))),
            "filter" => each(given, |text| Ok(tags(filter(&listed(text)?, &available)))),
            "lookup" => each(given, |text| {
                Ok(json!(lookup(&listed(text)?, &available).map(Tag::as_str)))
            }),
            "accept" => each(given, |text| Ok(accept(text, &available))),
            "read" => each(given, |text| read(spelling(input), text)),
            "write" => each(given, |text| write(spelling(input), text)),
            "spelled" => each(given, spelled),
            "likely" => each(given, likely),
            "shortened" => each(given, |text| Ok(shortened(text).collect())),
            "names" => each(given, names),
            "named" => each(given, |text| Ok(named(text))),
            "direction" => each(given, |text| {
                Ok(json!(text.parse::<Tag>()?.direction().name()))
            }),
            "iso_639_1" => each(given, |text| Ok(json!(is_iso_639_1(text)))),
            "address_words" => each(given, |text| Ok(address_words(&text.parse()?))),
            "address_marks" => {
                let language: Tag = input["language"].as_str().unwrap().parse().unwrap();
                each(given, |text| Ok(address_marks(&language, text)))
            }
            other => panic!("{other} is nothing to ask"),
        }
    }

    #[test]
    fn every_vector_is_answered() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/locale"),
            "locale",
            |vector: Vector| (vector.expect, json!({ "ok": answer(&vector.input) })),
        )
        .unwrap();
    }
}
