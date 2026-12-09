//! Every vector under `vectors/messageformat/`, answered by this crate.
//!
//! What a vector's `input` and `expect` hold is in
//! `vectors/messageformat/README.md`, for every implementation that reads
//! them. The directory is read when the test runs, so a vector added since
//! the last build is answered with the others.

#[cfg(test)]
mod runner {
    use lunarlight_locale::Tag;
    use lunarlight_messageformat::placeholder::{self, Placeholder, PlaceholderKind, Style};
    use lunarlight_messageformat::{
        Arguments, Call, Category, Direction, Finding, FormFinding, Formatted, FormattedPart,
        Formatter, FunctionErrorKind, Functions, Message, MessageError, Number, PluralForms,
        PluralFormsError, PluralRules, Resolved, Sample, Span, Syntax, Value as Given,
    };
    use lunarlight_testkit::vectors::answer_every;
    use serde_json::{Map, Value, json};

    /// Every vector under `vectors/messageformat/`, as its case and its text, read
    /// when the test runs.
    fn vectors() -> Vec<(String, String)> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/messageformat");
        lunarlight_testkit::vectors::read(directory).unwrap()
    }

    /// What `answer` gives for each entry of an object, under its name.
    fn each(asked: &Value, answer: impl Fn(&str, &Value) -> Value) -> Value {
        let answers = asked.as_object().unwrap().iter();
        let answers: Map<_, _> = answers
            .map(|(name, asked)| (name.clone(), answer(name, asked)))
            .collect();
        Value::Object(answers)
    }

    fn plural(asked: &Value, rules: fn(&Tag) -> PluralRules) -> Value {
        each(asked, |locale, numbers| {
            let rules = rules(&locale.parse().unwrap());
            let numbers = numbers.as_array().unwrap().iter();
            let answers: Map<_, _> = numbers
                .map(|number| {
                    let number = number.as_str().unwrap();
                    let category = rules.category(&number.parse().unwrap());
                    (number.to_owned(), json!(category.name()))
                })
                .collect();
            Value::Object(answers)
        })
    }

    /// The samples of each category of each locale, under each kind of rules.
    fn plural_samples(asked: &Value) -> Value {
        each(asked, |kind, locales| {
            let rules: fn(&Tag) -> PluralRules = match kind {
                "cardinal" => PluralRules::cardinal,
                "ordinal" => PluralRules::ordinal,
                other => panic!("{other} is no kind of plural rules"),
            };
            let locales = locales.as_array().unwrap().iter();
            let answers: Map<_, _> = locales
                .map(|locale| {
                    let locale = locale.as_str().unwrap();
                    let samples: Map<_, _> = rules(&locale.parse().unwrap())
                        .samples()
                        .map(|(category, samples)| {
                            let answer = json!({
                                "integers": written_samples(&samples.integers),
                                "more_integers": samples.more_integers,
                                "decimals": written_samples(&samples.decimals),
                                "more_decimals": samples.more_decimals,
                            });
                            (category.name().to_owned(), answer)
                        })
                        .collect();
                    (locale.to_owned(), Value::Object(samples))
                })
                .collect();
            Value::Object(answers)
        })
    }

    /// Samples as CLDR writes them: a number, or a range as `first~last`.
    fn written_samples(samples: &[Sample]) -> Vec<String> {
        samples
            .iter()
            .map(|sample| {
                if sample.first == sample.last {
                    sample.first.to_owned()
                } else {
                    format!("{}~{}", sample.first, sample.last)
                }
            })
            .collect()
    }

    /// A `Plural-Forms` header as it is written back, or its error.
    fn plural_forms(read: Result<PluralForms, PluralFormsError>) -> Value {
        read.map_or_else(
            |error| json!([error.kind(), error.span().start, error.span().end]),
            |forms| json!(forms.to_string()),
        )
    }

    /// The value of the expression for each count, or why it has none, and
    /// the form gettext takes. A text that is no count is refused with the
    /// message of `PluralForms::count`, as a language that takes a count as
    /// text refuses it.
    fn plural_evaluate(asked: &Value) -> Value {
        each(asked, |value, counts| {
            let forms = PluralForms::parse(value).unwrap();
            let counts = counts.as_array().unwrap().iter();
            let answers: Map<_, _> = counts
                .map(|count| {
                    let count = count.as_str().unwrap();
                    let number = match PluralForms::count(count) {
                        Ok(number) => number,
                        Err(refused) => return (count.to_owned(), json!(refused.to_string())),
                    };
                    let value = forms
                        .evaluate(number)
                        .map_or_else(|error| error.kind().to_owned(), |value| value.to_string());
                    (count.to_owned(), json!([value, forms.form(number)]))
                })
                .collect();
            Value::Object(answers)
        })
    }

    /// The categories of each form of each header in each locale, the
    /// category that names it, and the findings.
    fn plural_categories(asked: &Value) -> Value {
        each(asked, |locale, values| {
            let locale = locale.parse().unwrap();
            texts(values, |value| {
                let mapping = PluralForms::parse(value).unwrap().categories(&locale);
                let forms: Vec<Vec<_>> = mapping
                    .forms()
                    .iter()
                    .map(|form| form.iter().map(|category| category.name()).collect())
                    .collect();
                let names: Vec<_> = (0..forms.len())
                    .map(|form| mapping.category(form).map(Category::name))
                    .collect();
                let findings: Vec<_> = mapping.findings().iter().map(form_finding).collect();
                json!({ "forms": forms, "names": names, "findings": findings })
            })
        })
    }

    fn form_finding(finding: &FormFinding) -> Value {
        let name = finding.name();
        match finding {
            FormFinding::Unevaluable { count, error } => {
                json!([name, count.to_string(), error.kind()])
            }
            FormFinding::OutOfRange { count, value } => {
                json!([name, count.to_string(), value.to_string()])
            }
            FormFinding::UnusedForm { form } => json!([name, form]),
            FormFinding::SharedForm { form, categories } => {
                let categories: Vec<_> =
                    categories.iter().map(|category| category.name()).collect();
                json!([name, form, categories])
            }
            FormFinding::SplitCategory { category, forms } => {
                json!([name, category.name(), forms])
            }
            other => panic!("{other:?} has no answer yet"),
        }
    }

    /// What `answer` gives for each of the texts, under the text.
    fn texts(texts: &Value, answer: impl Fn(&str) -> Value) -> Value {
        let texts = texts.as_array().unwrap().iter();
        let answers: Map<_, _> = texts
            .map(|text| text.as_str().unwrap())
            .map(|text| (text.to_owned(), answer(text)))
            .collect();
        Value::Object(answers)
    }

    fn errors(errors: &[MessageError]) -> Value {
        errors
            .iter()
            .map(|error| json!([error.kind(), error.span().start, error.span().end]))
            .collect()
    }

    fn parse(text: &str, syntax: Syntax) -> Value {
        Message::parse(text, syntax).map_or_else(|found| errors(&found), |_| json!(true))
    }

    fn arguments(message: &Message) -> Value {
        let arguments = message.arguments().into_iter();
        let answers: Map<_, _> = arguments
            .map(|argument| {
                let kinds: Vec<_> = argument.kinds.iter().map(|kind| kind.name()).collect();
                let Span { start, end } = argument.span;
                (argument.name, json!([kinds, start, end]))
            })
            .collect();
        Value::Object(answers)
    }

    fn findings(findings: &[Finding]) -> Value {
        findings
            .iter()
            .map(|Finding { kind, name, span }| json!([kind.name(), name, span.start, span.end]))
            .collect()
    }

    /// The functions of the conformance suite, which are in the README.
    struct Tested;

    impl Functions for Tested {
        fn call(&self, name: &str, call: &Call) -> Option<Result<Resolved, FunctionErrorKind>> {
            let (writes, chooses) = match name {
                "test:function" => (true, true),
                "test:format" => (true, false),
                "test:select" => (false, true),
                _ => return None,
            };
            Some(tested(call, writes, chooses))
        }
    }

    fn tested(call: &Call, writes: bool, chooses: bool) -> Result<Resolved, FunctionErrorKind> {
        let operand = call.operand.ok_or(FunctionErrorKind::BadOperand)?;
        let number: Number = match &operand.value {
            Given::Number(number) => number.clone(),
            Given::Text(text) => text.parse().map_err(|_| FunctionErrorKind::BadOperand)?,
            Given::List(_) => return Err(FunctionErrorKind::BadOperand),
        };
        let mut options = operand.options.clone();
        options.extend(call.options.clone());
        let option = |name| options.get(name).map_or("", String::as_str);
        let written = number.to_string();
        let (whole, fraction) = written.split_once('.').unwrap_or((&written, "0"));
        let (text, keys) = match option("decimalPlaces") {
            "" | "0" => (whole.to_owned(), vec!["1"]),
            "1" => (format!("{whole}.{}", &fraction[..1]), vec!["1.0", "1"]),
            _ => return Err(FunctionErrorKind::BadOption),
        };
        let keys = keys.into_iter().filter(|_| written == "1");
        let mut errors = Vec::new();
        let (writes, chooses) = match option("fails") {
            "" | "never" => (writes, chooses),
            "format" => (false, chooses),
            "select" => (writes, false),
            "always" => (false, false),
            _ => {
                errors.push(FunctionErrorKind::BadOption);
                (writes, chooses)
            }
        };
        Ok(Resolved {
            value: number.into(),
            text: writes.then_some(text).ok_or(FunctionErrorKind::BadOption),
            chooses: chooses.then(|| keys.map(str::to_owned).collect()),
            options,
            direction: None,
            errors,
        })
    }

    fn given(value: &Value) -> Given {
        match value {
            Value::Number(number) => number.to_string().parse::<Number>().unwrap().into(),
            Value::Array(texts) => {
                let texts = texts.iter().map(|text| text.as_str().unwrap().to_owned());
                texts.collect::<Vec<_>>().into()
            }
            text => text.as_str().unwrap().into(),
        }
    }

    fn part(part: &FormattedPart) -> Value {
        let (mut written, id) = match part {
            FormattedPart::Text(text) => return json!(text),
            FormattedPart::Isolate(mark) => return json!({ "isolate": mark }),
            FormattedPart::Fallback(source) => return json!({ "fallback": source }),
            FormattedPart::Value {
                text,
                id,
                direction,
            } => {
                let mut written = json!({ "value": text });
                if let Some(direction) = direction {
                    let rtl = *direction == Direction::Rtl;
                    written["direction"] = json!(if rtl { "rtl" } else { "ltr" });
                }
                (written, id)
            }
            FormattedPart::Markup {
                kind,
                name,
                id,
                options,
            } => {
                let kind = kind.name();
                let mut written = json!({ kind: name });
                if !options.is_empty() {
                    written["options"] = json!(options);
                }
                (written, id)
            }
        };
        if let Some(id) = id {
            written["id"] = json!(id);
        }
        written
    }

    /// What is asked of a message that is written: all that `expected` has.
    fn written(asked: &Value, syntax: Syntax, expected: &Value) -> Value {
        let missing = [
            (cfg!(feature = "dates"), "dates"),
            (cfg!(feature = "lists"), "lists"),
            (cfg!(feature = "numbers"), "numbers"),
        ];
        if missing.contains(&(false, asked["needs"].as_str().unwrap_or_default())) {
            return expected.clone();
        }
        let locale = asked["locale"].as_str().unwrap_or("en");
        let mut formatter = Formatter::new(locale.parse().unwrap()).with(&Tested);
        if let Some(isolate) = asked["isolate"].as_bool() {
            formatter = formatter.isolating(isolate);
        }
        let mut arguments = Arguments::new();
        for (name, value) in asked["arguments"].as_object().into_iter().flatten() {
            arguments = arguments.with(name, given(value));
        }
        let text = asked["message"].as_str().unwrap();
        let Formatted { parts, errors } = match Message::parse(text, syntax) {
            Ok(message) => formatter.format(&message, &arguments),
            Err(errors) => Formatted {
                parts: Vec::new(),
                errors,
            },
        };
        let kinds: Vec<_> = errors.iter().map(MessageError::kind).collect();
        each(expected, |question, expected| match question {
            "text" => {
                let parts = parts.clone();
                let errors = Vec::new();
                json!(Formatted { parts, errors }.to_string())
            }
            "parts" => parts.iter().map(part).collect(),
            "errors" => self::errors(&errors),
            "an_error" => {
                let mut allowed = expected.as_array().unwrap().iter();
                if allowed.any(|kind| kinds.contains(&kind.as_str().unwrap())) {
                    return expected.clone();
                }
                json!(kinds)
            }
            other => panic!("{other} is nothing to ask"),
        })
    }

    /// What a placeholder refers to: the name of its kind, and its name, key
    /// or place.
    fn refers(kind: &PlaceholderKind) -> [Value; 2] {
        let value = match kind {
            PlaceholderKind::Named(name)
            | PlaceholderKind::Linked(name)
            | PlaceholderKind::Markup(name) => json!(name),
            PlaceholderKind::Positional(place) | PlaceholderKind::Next(place) => json!(place),
            other => panic!("{other:?} has no answer yet"),
        };
        [json!(kind.name()), value]
    }

    /// The placeholders of a text, each its place, what it refers to, its
    /// format and its conversion, or why it is refused.
    fn placeholders(style: Style, text: &str) -> Value {
        style.find(text).map_or_else(
            |error| json!({ "error": [error.kind(), error.span().start, error.span().end] }),
            |found| {
                let found = found.iter().map(|placeholder: &Placeholder| {
                    let [kind, value] = refers(&placeholder.kind);
                    let Span { start, end } = placeholder.span.clone();
                    json!([
                        start,
                        end,
                        kind,
                        value,
                        placeholder.format,
                        placeholder.conversion
                    ])
                });
                found.collect()
            },
        )
    }

    /// What is wrong with a translation's placeholders, each its kind, what
    /// it refers to and its place.
    fn mismatches(style: Style, source: &str, translation: &str) -> Value {
        let asked = style.find(source).unwrap();
        let given = style.find(translation).unwrap();
        let found = placeholder::compare(&asked, &given).into_iter();
        found
            .map(|mismatch| {
                let [kind, value] = refers(&mismatch.placeholder);
                let Span { start, end } = mismatch.span;
                json!([mismatch.kind.name(), kind, value, start, end])
            })
            .collect()
    }

    fn answer(input: &Value, expected: &Value) -> Value {
        let syntax = match input.get("syntax").and_then(Value::as_str) {
            Some("mf1") => Syntax::One,
            _ => Syntax::Two,
        };
        let read = |text: &str| Message::parse(text, syntax).unwrap();
        let style = || Style::named(input["style"].as_str().unwrap()).unwrap();
        let (asked, given) = input
            .as_object()
            .unwrap()
            .iter()
            .find(|(key, _)| *key != "syntax" && *key != "style")
            .unwrap();
        match asked.as_str() {
            "parse" => texts(given, |text| parse(text, syntax)),
            "arguments" => texts(given, |text| arguments(&read(text))),
            "check" => each(given, |locale, messages| {
                let locale = locale.parse().unwrap();
                texts(messages, |text| findings(&read(text).check(&locale)))
            }),
            "compare" => each(given, |source, messages| {
                texts(messages, |text| {
                    findings(&read(text).compare(&read(source)))
                })
            }),
            "format" => {
                let expected = expected.as_array().unwrap();
                let asked = given.as_array().unwrap();
                assert_eq!(asked.len(), expected.len());
                let asked = asked.iter().zip(expected);
                asked
                    .map(|(asked, expected)| written(asked, syntax, expected))
                    .collect()
            }
            "cardinal" => plural(given, PluralRules::cardinal),
            "ordinal" => plural(given, PluralRules::ordinal),
            "plural_forms" => texts(given, |text| plural_forms(PluralForms::parse(text))),
            "plural_header" => texts(given, |text| match PluralForms::from_header(text) {
                Ok(None) => Value::Null,
                read => plural_forms(read.map(Option::unwrap)),
            }),
            "plural_evaluate" => plural_evaluate(given),
            "plural_categories" => plural_categories(given),
            "plural_samples" => plural_samples(given),
            "placeholders" => texts(given, |text| placeholders(style(), text)),
            "placeholder_compare" => each(given, |source, translations| {
                texts(translations, |translation| {
                    mismatches(style(), source, translation)
                })
            }),
            other => panic!("{other} is nothing to ask"),
        }
    }

    #[test]
    fn every_vector_is_answered() {
        answer_every(vectors(), |text| {
            let mut vector: Value = serde_json::from_str(&text).unwrap();
            let answer = json!({ "ok": answer(&vector["input"], &vector["expect"]["ok"]) });
            (vector["expect"].take(), answer)
        })
        .unwrap();
    }
}
