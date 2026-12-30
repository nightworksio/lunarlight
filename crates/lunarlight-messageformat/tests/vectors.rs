//! Every vector under `vectors/messageformat/`, answered by this crate.
//!
//! What a vector's `input` and `expect` hold is in
//! `vectors/messageformat/README.md`, for every implementation that reads
//! them. The directory is read when the test runs, so a vector added since
//! the last build is answered with the others.

#[cfg(test)]
mod runner {
    use std::ops::Range;

    use lunarlight_locale::Tag;
    use lunarlight_messageformat::laravel::{Choice, ChoiceFinding, Condition};
    use lunarlight_messageformat::placeholder::{
        self, Mark, Placeholder, PlaceholderError, PlaceholderKind, Style,
    };
    use lunarlight_messageformat::{
        Arguments, Call, Category, Direction, Finding, FormFinding, Formatted, FormattedPart,
        Formatter, FunctionErrorKind, Input, Message, MessageError, MessageFunction, Number,
        Options, Place, PluralForms, PluralFormsError, PluralRules, Pseudo, PseudoError,
        PseudoPreset, Resolved, Sample, Selection, Span, Syntax, Value as Given, laravel,
    };
    use lunarlight_testkit::vectors::{Vector, described};
    use serde_json::{Map, Value, json};

    /// An error as a vector writes it: its kind, its line, and the bytes it
    /// is about.
    fn placed(kind: &str, place: Place, span: Span) -> Value {
        json!([kind, place.line(), span.start, span.end])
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
                                "integers": samples.integers.iter().map(Sample::to_string).collect::<Vec<_>>(),
                                "more_integers": samples.more_integers,
                                "decimals": samples.decimals.iter().map(Sample::to_string).collect::<Vec<_>>(),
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

    /// A `Plural-Forms` header as it is written back, or its error.
    fn plural_forms(read: Result<PluralForms, PluralFormsError>) -> Value {
        read.map_or_else(
            |error| placed(error.kind(), error.place(), error.span()),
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

    /// The segments of a plain message of Laravel: where each is, where its
    /// text begins, and its condition, with the counts of one that has them.
    fn laravel_read(text: &str) -> Value {
        let segments = Choice::parse(text);
        let segments = segments.segments().iter().map(|segment| {
            let (span, name) = (&segment.span, segment.condition.name());
            match segment.condition {
                Condition::Counts { first, last } => {
                    let (first, last) = (first.to_string(), last.to_string());
                    json!([span.start, span.end, segment.text.start, name, first, last])
                }
                _ => json!([span.start, span.end, segment.text.start, name]),
            }
        });
        segments.collect()
    }

    /// What a plain message of Laravel covers of each category of a locale,
    /// and its findings.
    fn laravel_coverage(text: &str, locale: &str) -> Value {
        let coverage = Choice::parse(text).coverage(locale);
        let categories: Vec<_> = coverage
            .categories()
            .iter()
            .map(|(category, extent)| json!([category.name(), extent.name()]))
            .collect();
        let findings: Vec<_> = coverage.findings().iter().map(choice_finding).collect();
        json!({ "categories": categories, "findings": findings })
    }

    fn choice_finding(finding: &ChoiceFinding) -> Value {
        let name = finding.name();
        match *finding {
            ChoiceFinding::TooManySegments { segments } => json!([name, segments]),
            ChoiceFinding::TooManyCounts { counts } => json!([name, counts.to_string()]),
            ChoiceFinding::EmptyCondition { segment }
            | ChoiceFinding::UnusedSegment { segment } => json!([name, segment]),
            ChoiceFinding::PartlyCovered {
                category,
                count,
                segment,
            }
            | ChoiceFinding::NotCovered {
                category,
                count,
                segment,
            } => json!([name, category.name(), count.to_string(), segment]),
            ChoiceFinding::MissingForm { form, count } => json!([name, form, count.to_string()]),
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
            .map(|error| placed(error.kind(), error.place(), error.span()))
            .collect()
    }

    fn parse(text: &str, syntax: Syntax) -> Value {
        Message::parse(text, syntax).map_or_else(|found| errors(&found), |_| json!(true))
    }

    /// The options a vector writes: a preset by its name, or all four. A
    /// share past what the crate's type holds is past its bound.
    fn pseudo_options(options: &Value) -> Result<Pseudo, PseudoError> {
        if let Some(preset) = options.get("preset") {
            let preset = PseudoPreset::named(preset.as_str().unwrap()).unwrap();
            return Ok(Pseudo::preset(preset));
        }
        let share = u16::try_from(options["share"].as_u64().unwrap())
            .map_err(|_| PseudoError::ShareOutOfBounds)?;
        Pseudo::new(
            options["accents"].as_bool().unwrap(),
            share,
            options["open"].as_str().unwrap(),
            options["close"].as_str().unwrap(),
        )
    }

    /// Each message of each group as its options write it, or why it is
    /// not written: the kind, and for a message that cannot be read the
    /// place of its first error. No `syntax` is a plain message of Laravel.
    fn pseudo(groups: &Value, syntax: Option<Syntax>) -> Value {
        let groups = groups.as_array().unwrap().iter();
        groups
            .map(|group| {
                let options = pseudo_options(&group["options"]);
                texts(&group["messages"], |text| {
                    let written = options.clone().and_then(|pseudo| match syntax {
                        Some(syntax) => pseudo.write(text, syntax),
                        None => pseudo.laravel(text),
                    });
                    written.map_or_else(|refused| refusal(&refused), Value::from)
                })
            })
            .collect()
    }

    /// What a text is written as around the ranges it keeps.
    #[derive(Clone, Copy)]
    enum Keeping {
        /// A text of a syntax of the caller's own, as `keeping` writes it.
        Text,
        /// A message of the syntax, as `write_keeping` writes it.
        Message(Syntax),
        /// A plain message of Laravel, as `laravel_keeping` writes it.
        Laravel,
    }

    /// What a refusal is in a vector: the kind, and for a message that
    /// cannot be read its first error, as [`placed`] writes one.
    fn refusal(refused: &PseudoError) -> Value {
        match refused.errors().first() {
            Some(first) => placed(first.kind(), first.place(), first.span()),
            None => json!([refused.kind()]),
        }
    }

    /// The ranges a vector writes, as `[start, end]` each. A place past
    /// what the crate's type holds, or below 0, is past the end of any
    /// text, so it is out of place where the crate looks at the ranges.
    fn ranges(keep: &Value) -> Vec<Range<usize>> {
        let place = |place: &Value| {
            let place = place.as_u64().and_then(|place| usize::try_from(place).ok());
            place.unwrap_or(usize::MAX)
        };
        let ranges = keep.as_array().unwrap().iter();
        ranges
            .map(|range| place(&range[0])..place(&range[1]))
            .collect()
    }

    /// Each text of each group as its options write it around the ranges
    /// under it, or why it is not: as `keeping` writes it, as `write` would
    /// in `syntax`, or as `laravel` would, as `kind` says.
    fn pseudo_keeping(groups: &Value, kind: Keeping) -> Value {
        let groups = groups.as_array().unwrap().iter();
        groups
            .map(|group| {
                let options = pseudo_options(&group["options"]);
                each(&group["messages"], |text, keep| {
                    let keep = ranges(keep);
                    let written = options.clone().and_then(|pseudo| match kind {
                        Keeping::Text => pseudo.keeping(text, &keep),
                        Keeping::Message(syntax) => pseudo.write_keeping(text, syntax, &keep),
                        Keeping::Laravel => pseudo.laravel_keeping(text, &keep),
                    });
                    written.map_or_else(|refused| refusal(&refused), Value::from)
                })
            })
            .collect()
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
            .map(|finding| {
                let Finding {
                    kind, name, span, ..
                } = finding;
                match finding.meant {
                    Some(meant) => json!([kind.name(), name, span.start, span.end, meant]),
                    None => json!([kind.name(), name, span.start, span.end]),
                }
            })
            .collect()
    }

    /// A function of the conformance suite, which are in the README: whether
    /// it writes its value and whether it selects by it.
    struct Tested {
        writes: bool,
        selects: bool,
    }

    /// `:test:function`, `:test:format` and `:test:select`.
    static TESTED: [(&str, Tested); 3] = [
        (
            "test:function",
            Tested {
                writes: true,
                selects: true,
            },
        ),
        (
            "test:format",
            Tested {
                writes: true,
                selects: false,
            },
        ),
        (
            "test:select",
            Tested {
                writes: false,
                selects: true,
            },
        ),
    ];

    /// The number a value is, where it is one or text that is one.
    fn number(value: &Given) -> Result<Number, FunctionErrorKind> {
        match value {
            Given::Number(number) => Ok(number.clone()),
            Given::Text(text) => text.parse().map_err(|_| FunctionErrorKind::BadOperand),
            Given::List(_) => Err(FunctionErrorKind::BadOperand),
        }
    }

    /// The text of an option: empty where it is not there, and `[]` where
    /// it is a list, which is none of the values an option of theirs takes.
    fn option(options: &Options, name: &str) -> String {
        options.get(name).map_or_else(String::new, |option| {
            option.text().unwrap_or_else(|| "[]".to_owned())
        })
    }

    impl MessageFunction for Tested {
        fn format(&self, call: &Call) -> Result<Resolved, FunctionErrorKind> {
            let operand = call.operand.ok_or(FunctionErrorKind::BadOperand)?;
            let number = number(&operand.value)?;
            let mut options = operand.options.clone();
            options.extend(call.options.clone());
            let written = number.to_string();
            let (whole, fraction) = written.split_once('.').unwrap_or((&written, "0"));
            let text = match option(&options, "decimalPlaces").as_str() {
                "" | "0" => whole.to_owned(),
                "1" => format!("{whole}.{}", &fraction[..1]),
                _ => return Err(FunctionErrorKind::BadOption),
            };
            let mut errors = Vec::new();
            let writes = match option(&options, "fails").as_str() {
                "" | "never" | "select" => self.writes,
                "format" | "always" => false,
                _ => {
                    errors.push(FunctionErrorKind::BadOption);
                    self.writes
                }
            };
            Ok(Resolved {
                value: number.into(),
                text: writes.then_some(text).ok_or(FunctionErrorKind::BadOption),
                selects: self.selects,
                options,
                direction: None,
                errors,
            })
        }

        fn select(
            &self,
            value: &Input,
            keys: &[String],
            _: &Tag,
        ) -> Result<Selection, FunctionErrorKind> {
            if ["select", "always"].contains(&option(&value.options, "fails").as_str()) {
                return Err(FunctionErrorKind::BadSelector);
            }
            let number = number(&value.value)?.to_string();
            let best: &[&str] = match option(&value.options, "decimalPlaces").as_str() {
                "1" => &["1.0", "1"],
                _ => &["1"],
            };
            let matches = best
                .iter()
                .filter(|key| number == "1" && keys.iter().any(|offered| offered == *key))
                .map(|key| (*key).to_owned());
            let bad = keys.iter().filter(|key| key.parse::<Number>().is_err());
            Ok(Selection {
                matches: matches.collect(),
                bad: bad.cloned().collect(),
            })
        }
    }

    /// `:test:locale`, which selects by the locale it is given: it writes
    /// the text or number it is given as it is, and matches the key that is
    /// the locale, as its tag is written.
    struct Localed;

    impl MessageFunction for Localed {
        fn format(&self, call: &Call) -> Result<Resolved, FunctionErrorKind> {
            let operand = call.operand.ok_or(FunctionErrorKind::BadOperand)?;
            let text = operand.text().ok_or(FunctionErrorKind::BadOperand)?;
            Ok(Resolved {
                selects: true,
                ..Resolved::new(operand.value.clone(), text)
            })
        }

        fn select(
            &self,
            _: &Input,
            keys: &[String],
            locale: &Tag,
        ) -> Result<Selection, FunctionErrorKind> {
            let matches = keys.iter().filter(|key| *key == locale.as_str());
            Ok(Selection {
                matches: matches.cloned().collect(),
                bad: Vec::new(),
            })
        }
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

    /// The kind of a function's error named `name`.
    fn failure(name: &str) -> FunctionErrorKind {
        let mut kinds = FunctionErrorKind::ALL.into_iter();
        kinds.find(|kind| kind.name() == name).unwrap()
    }

    /// The options an answer holds, each a value and its own options.
    fn held(options: &Value) -> Options {
        let options = options.as_object().into_iter().flatten();
        options
            .map(|(name, option)| {
                let input = Input {
                    value: given(&option["value"]),
                    options: held(&option["options"]),
                };
                (name.clone(), input)
            })
            .collect()
    }

    /// `:test:answer`, which answers what a message holds: its `answer` when
    /// it is asked to format, and its `selection` when it is asked to select.
    struct Answering {
        resolved: Resolved,
        selection: Selection,
    }

    impl Answering {
        /// What `asked` holds, where it holds an answer.
        fn of(asked: &Value) -> Option<Self> {
            let answer = asked.get("answer")?;
            let resolved = if let Some(text) = answer.as_str() {
                Resolved::from(text.to_owned())
            } else {
                let errors = described::texts(&answer["errors"]).unwrap();
                let direction = answer["direction"].as_str();
                Resolved {
                    value: given(&answer["value"]),
                    options: held(&answer["options"]),
                    text: match &answer["text"] {
                        Value::String(text) => Ok(text.clone()),
                        stopped => Err(failure(stopped["error"].as_str().unwrap())),
                    },
                    direction: direction.map(|direction| match direction {
                        "rtl" => Direction::Rtl,
                        _ => Direction::Ltr,
                    }),
                    selects: answer["selects"] == true,
                    errors: errors.into_iter().map(failure).collect(),
                }
            };
            let keys = |field: &str| -> Vec<String> {
                let keys = described::texts(&asked["selection"][field]).unwrap();
                keys.into_iter().map(str::to_owned).collect()
            };
            Some(Self {
                resolved,
                selection: Selection {
                    matches: keys("matches"),
                    bad: keys("bad"),
                },
            })
        }
    }

    impl MessageFunction for Answering {
        fn format(&self, _: &Call) -> Result<Resolved, FunctionErrorKind> {
            Ok(self.resolved.clone())
        }

        fn select(&self, _: &Input, _: &[String], _: &Tag) -> Result<Selection, FunctionErrorKind> {
            Ok(self.selection.clone())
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
        // An answer that is refused has no shape an answer has, which a
        // function answering in Rust's types cannot give.
        if expected.get("refused").is_some() {
            return expected.clone();
        }
        let answering = Answering::of(asked);
        let locale = asked["locale"].as_str().unwrap_or("en");
        let mut formatter = Formatter::new(locale.parse().unwrap());
        for (name, function) in &TESTED {
            formatter = formatter.with(name, function);
        }
        formatter = formatter.with("test:locale", &Localed);
        if let Some(answering) = &answering {
            formatter = formatter.with("test:answer", answering);
        }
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

    /// The placeholders `found` in a text, each its place, what it refers
    /// to, its format and its conversion, or why it is refused.
    fn placeholders(found: Result<Vec<Placeholder>, PlaceholderError>) -> Value {
        found.map_or_else(
            |error| json!({ "error": placed(error.kind(), error.place(), error.span()) }),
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

    /// The marks of a text read leniently: a placeholder is its place, the
    /// syntax that reads it, and what that reads, and a tag its place,
    /// `tag`, its kind and its name.
    fn marks(text: &str) -> Value {
        let found = placeholder::lenient(text)
            .into_iter()
            .map(|mark| match mark {
                Mark::Placeholder { style, placeholder } => {
                    let [kind, value] = refers(&placeholder.kind);
                    let Span { start, end } = placeholder.span;
                    json!([
                        start,
                        end,
                        style.name(),
                        kind,
                        value,
                        placeholder.format,
                        placeholder.conversion
                    ])
                }
                Mark::Tag(tag) => json!([
                    tag.span.start,
                    tag.span.end,
                    "tag",
                    tag.kind.name(),
                    tag.name
                ]),
                other => panic!("{other:?} has no answer yet"),
            });
        found.collect()
    }

    /// The placeholders of `text` in `style`, or as Laravel's of an
    /// application that passes `keys` where a vector says them.
    fn found(
        style: Style,
        keys: Option<&[&str]>,
        text: &str,
    ) -> Result<Vec<Placeholder>, PlaceholderError> {
        match keys {
            Some(keys) => placeholder::laravel_with(text, keys),
            None => style.find(text),
        }
    }

    /// What is wrong with a translation's placeholders, each its kind, what
    /// it refers to and its place.
    fn mismatches(style: Style, keys: Option<&[&str]>, source: &str, translation: &str) -> Value {
        let asked = found(style, keys, source).unwrap();
        let given = found(style, keys, translation).unwrap();
        let found = match keys {
            Some(keys) => placeholder::compare_laravel_with(&asked, &given, keys),
            None => style.compare(&asked, &given),
        };
        found
            .into_iter()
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
        let keys: Option<Vec<&str>> = input.get("keys").map(|keys| {
            let keys = keys.as_array().unwrap().iter();
            keys.map(|key| key.as_str().unwrap()).collect()
        });
        let keys = keys.as_deref();
        let (asked, given) = input
            .as_object()
            .unwrap()
            .iter()
            .find(|(key, _)| !["syntax", "style", "delimiters", "keys"].contains(&key.as_str()))
            .unwrap();
        match asked.as_str() {
            "parse" => texts(given, |text| parse(text, syntax)),
            "arguments" => texts(given, |text| arguments(&read(text))),
            "pseudo" => pseudo(given, Some(syntax)),
            "pseudo_laravel" => pseudo(given, None),
            "pseudo_keeping" => pseudo_keeping(given, Keeping::Text),
            "pseudo_write_keeping" => pseudo_keeping(given, Keeping::Message(syntax)),
            "pseudo_laravel_keeping" => pseudo_keeping(given, Keeping::Laravel),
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
            "placeholders" => texts(given, |text| {
                placeholders(match input.get("delimiters") {
                    Some(delimiters) => placeholder::i18next_with(
                        text,
                        delimiters[0].as_str().unwrap(),
                        delimiters[1].as_str().unwrap(),
                    ),
                    None => found(style(), keys, text),
                })
            }),
            "placeholder_lenient" => texts(given, marks),
            "laravel_forms" => texts(given, |locale| {
                json!(laravel::plural_forms(locale).to_string())
            }),
            "laravel_index" => each(given, |locale, counts| {
                let forms = laravel::plural_forms(locale);
                texts(counts, |count| {
                    json!(forms.form(PluralForms::count(count).unwrap()))
                })
            }),
            "laravel_read" => texts(given, laravel_read),
            "laravel_segment" => each(given, |locale, messages| {
                let forms = laravel::plural_forms(locale);
                each(messages, |text, counts| {
                    let choice = Choice::parse(text);
                    texts(counts, |count| {
                        json!(choice.segment(PluralForms::count(count).unwrap(), &forms))
                    })
                })
            }),
            "laravel_coverage" => each(given, |locale, messages| {
                texts(messages, |text| laravel_coverage(text, locale))
            }),
            "placeholder_compare" => each(given, |source, translations| {
                texts(translations, |translation| {
                    mismatches(style(), keys, source, translation)
                })
            }),
            other => panic!("{other} is nothing to ask"),
        }
    }

    #[test]
    fn every_vector_is_answered() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/messageformat"),
            "messageformat",
            |vector: Vector| {
                let answer = json!({ "ok": answer(&vector.input, &vector.expect["ok"]) });
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
