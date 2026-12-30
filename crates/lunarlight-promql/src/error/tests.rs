use super::*;

#[test]
fn a_position_is_a_line_and_a_column_counted_from_one_in_bytes() {
    for (query, at, found) in [
        ("up", 0, (1, 1)),
        ("up", 1, (1, 2)),
        ("a\nbc", 1, (1, 2)),
        ("a\nbc", 2, (2, 1)),
        ("é b", 3, (1, 4)),
        ("a", 9, (1, 2)),
        // A line ends at `\n` alone, as Prometheus counts one.
        ("a\r\nbc", 3, (2, 1)),
        ("a\rbc", 3, (1, 4)),
    ] {
        let place = position(query, at);
        assert_eq!((place.line, place.column), found, "{query:?} {at}");
        let error = Error::at_byte(Kind::Syntax, query, at);
        assert_eq!(error.at(), Some(at));
        assert_eq!(error.line_and_column(), Some(found));
    }
}

#[test]
fn an_error_says_where_and_why_and_its_debug_no_more() {
    let error = Error::at_byte(Kind::UnknownFunction, "1 + f(2)", 4);
    assert_eq!(error.to_string(), "1:5: no function has this name");
    assert_eq!(error.kind(), "unknown_function");
    assert_eq!(error.reason(), Kind::UnknownFunction);
    assert_eq!(
        format!("{error:?}"),
        "Error { kind: UnknownFunction, at: Some(4) }"
    );
    let whole = Error::whole(Kind::TimedOut);
    assert_eq!(whole.to_string(), "the query took longer than it may");
    assert_eq!((whole.at(), whole.line_and_column()), (None, None));
}

/// Holds each kind to its name and its sentence, and to whether it is one of
/// the query itself.
fn held(kinds: &[(Kind, &str, &str)], of_query: bool) {
    for (kind, name, sentence) in kinds {
        assert_eq!(kind.name(), *name);
        assert_eq!(kind.to_string(), *sentence);
        assert_eq!(kind.is_of_query(), of_query, "{name}");
    }
}

#[test]
fn each_kind_of_a_query_that_is_refused_has_its_name_and_its_sentence() {
    held(
        &[
            (Kind::Syntax, "syntax", "the query is not PromQL here"),
            (Kind::Number, "number", "the number is not one"),
            (Kind::Label, "label", "the label has no name"),
            (
                Kind::TooLong { most: 1 },
                "too_long",
                "the query is longer than the 1 bytes that are read",
            ),
            (
                Kind::TooDeep { most: 2 },
                "too_deep",
                "the query nests deeper than the 2 levels that are read",
            ),
            (
                Kind::Duration,
                "duration",
                "the length of time is not one that is read here",
            ),
            (Kind::Text, "text", "the text between quotes is not one"),
            (
                Kind::UnknownFunction,
                "unknown_function",
                "no function has this name",
            ),
            (
                Kind::Experimental { name: "info" },
                "experimental",
                "info is experimental in Prometheus and is not read",
            ),
            (
                Kind::Type,
                "type",
                "the expression is of another type than is wanted here",
            ),
            (
                Kind::Arguments,
                "arguments",
                "the number of arguments is another than is wanted",
            ),
            (
                Kind::Selector,
                "selector",
                "the selector names its metric twice, or would select every series there is",
            ),
            (
                Kind::Modifier,
                "modifier",
                "the modifier means nothing here, or is given twice",
            ),
            (
                Kind::Matching,
                "matching",
                "the operator is not used between such operands in this way",
            ),
            (
                Kind::Regex,
                "regex",
                "the regular expression is not one of RE2's",
            ),
            (
                Kind::RegexTooLarge { most: 3 },
                "regex_too_large",
                "a regular expression compiles to more than the 3 bytes it may take",
            ),
            (
                Kind::TooManyRegexes { most: 8 },
                "too_many_regexes",
                "the query has more regular expressions than the 8 that are read",
            ),
            (
                Kind::Range,
                "range",
                "the end is before the start, or the steps have no length",
            ),
            (
                Kind::TooManySteps { most: 4 },
                "too_many_steps",
                "the query has more steps than the 4 that are answered",
            ),
        ],
        true,
    );
}

#[test]
fn each_kind_of_a_query_that_is_not_answered_has_its_name_and_its_sentence() {
    held(
        &[
            (
                Kind::TooManySeries { most: 5 },
                "too_many_series",
                "the query has more series than the 5 it may",
            ),
            (
                Kind::TooManySamples { most: 6 },
                "too_many_samples",
                "the query needs more samples than the 6 it may",
            ),
            (
                Kind::TooManyReads { most: 7 },
                "too_many_reads",
                "the query looks at more samples in its windows than the 7 it may",
            ),
            (
                Kind::TooMuchWork { most: 9 },
                "too_much_work",
                "the query's regular expressions read more bytes of labels than the 9 they may",
            ),
            (
                Kind::TimedOut,
                "timed_out",
                "the query took longer than it may",
            ),
            (
                Kind::SameLabels,
                "same_labels",
                "two series of the answer have the same labels",
            ),
            (
                Kind::ManyToMany,
                "many_to_many",
                "several series on the one side have the labels that are matched",
            ),
            (
                Kind::MultipleMatches,
                "multiple_matches",
                "several series match one, which group_left or group_right has to allow",
            ),
            (
                Kind::Parameter,
                "parameter",
                "the number of series to keep is not a whole one",
            ),
            (
                Kind::Extended,
                "extended",
                "anchored and smoothed are for the functions that measure growth alone",
            ),
            (
                Kind::Samples(SamplesError::Unavailable),
                "samples",
                "the samples cannot be reached",
            ),
        ],
        false,
    );
}
