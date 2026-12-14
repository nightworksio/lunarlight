//! How many parameters a text of Postgres's has.

/// How many parameters Postgres gives the statement `sql`: as many as the
/// highest `$n` it names, or none. One below that which it does not name is
/// a parameter all the same, which Postgres refuses, as nothing tells its
/// type.
pub(super) fn parameters(sql: &str) -> usize {
    let mut rest = sql;
    let mut highest = 0;
    while let Some(first) = rest.chars().next() {
        rest = if rest.starts_with("--") {
            rest.split_once('\n').map_or("", |(_, after)| after)
        } else if rest.starts_with("/*") {
            commented(rest)
        } else if first == '$' {
            let after = rest.strip_prefix('$').unwrap_or_default();
            let digits = after.find(|char: char| !char.is_ascii_digit());
            let (number, after) = after.split_at(digits.unwrap_or(after.len()));
            if number.is_empty() {
                dollar_quoted(after)
            } else {
                highest = highest.max(parameter(number));
                after
            }
        } else if first == '\'' || first == '"' {
            quoted(rest.strip_prefix(first).unwrap_or_default(), first, false)
        } else if begins_a_word(first) || first.is_ascii_digit() {
            // A name may hold a dollar, which begins no parameter there: `a$1`
            // is one name. So may a number, which Postgres refuses.
            let end = rest.find(|char: char| !in_a_word(char));
            let (word, after) = rest.split_at(end.unwrap_or(rest.len()));
            match after.strip_prefix('\'') {
                Some(inside) if word.eq_ignore_ascii_case("e") => quoted(inside, '\'', true),
                _ => after,
            }
        } else {
            rest.strip_prefix(first).unwrap_or_default()
        };
    }
    highest
}

/// Whether `char` begins a name or a keyword: a letter, an underscore, or
/// any character past ASCII, as Postgres reads one.
fn begins_a_word(char: char) -> bool {
    char == '_' || char.is_ascii_alphabetic() || !char.is_ascii()
}

/// Whether `char` goes on with a name, a keyword or a number.
fn in_a_word(char: char) -> bool {
    begins_a_word(char) || char.is_ascii_digit() || char == '$'
}

/// The number that `digits` write, or the most there is where it is past
/// it, which no statement has as many parameters as.
fn parameter(digits: &str) -> usize {
    digits
        .chars()
        .try_fold(0_usize, |number, char| {
            let digit = usize::try_from(char.to_digit(10)?).ok()?;
            number.checked_mul(10)?.checked_add(digit)
        })
        .unwrap_or(usize::MAX)
}

/// What follows the string or the quoted name whose inside begins
/// `inside`, which `quote` closes, or nothing where it is not closed. A
/// quote written twice is one of its own, and with `escapes` a backslash
/// takes what follows it as its own as well.
fn quoted(inside: &str, quote: char, escapes: bool) -> &str {
    let mut rest = inside;
    loop {
        let Some(at) = rest.find(|char: char| char == quote || (escapes && char == '\\')) else {
            return "";
        };
        let (_, from) = rest.split_at(at);
        if let Some(escaped) = from.strip_prefix('\\').filter(|_| escapes) {
            let taken = escaped.chars().next().map_or(0, char::len_utf8);
            rest = escaped.get(taken..).unwrap_or_default();
            continue;
        }
        let after = from.strip_prefix(quote).unwrap_or_default();
        match after.strip_prefix(quote) {
            Some(again) => rest = again,
            None => return after,
        }
    }
}

/// What follows the comment that `rest` begins with, or nothing where it is
/// not closed. A comment of Postgres's may hold comments of its own.
fn commented(rest: &str) -> &str {
    let mut rest = rest;
    let mut depth: usize = 0;
    loop {
        let Some(closes) = rest.find("*/") else {
            return "";
        };
        match rest.find("/*") {
            Some(opens) if opens < closes => {
                depth = depth.saturating_add(1);
                rest = past(rest, opens);
            }
            _ => {
                depth = depth.saturating_sub(1);
                rest = past(rest, closes);
                if depth == 0 {
                    return rest;
                }
            }
        }
    }
}

/// What follows the two characters at `at` of `rest`, a comment's opening
/// or its end.
fn past(rest: &str, at: usize) -> &str {
    let (_, from) = rest.split_at(at);
    from.get(2..).unwrap_or_default()
}

/// What follows the body between dollar quotes whose tag begins `after`,
/// what follows its first `$`: `$$ … $$` or `$tag$ … $tag$`, or nothing
/// where it is not closed. Where no tag and `$` follow, the `$` was one on
/// its own, and `after` is what follows it.
fn dollar_quoted(after: &str) -> &str {
    let end = after.find(|char: char| char == '$' || !in_a_word(char));
    let (tag, past) = after.split_at(end.unwrap_or(after.len()));
    let Some(body) = past.strip_prefix('$') else {
        return after;
    };
    let closing = format!("${tag}$");
    body.split_once(closing.as_str())
        .map_or("", |(_, after)| after)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_has_as_many_parameters_as_the_highest_it_names() {
        for (sql, parameters) in [
            ("SELECT 1", 0),
            ("", 0),
            ("INSERT INTO notes VALUES ($1, $2)", 2),
            ("INSERT INTO notes VALUES ($2, $1, $2)", 2),
            ("SELECT $10", 10),
            ("SELECT $2", 2),
            ("SELECT 'a' || $1", 1),
            ("SELECT $1::bigint, CAST($3 AS TEXT)", 3),
            ("SELECT x.y FROM notes x WHERE x.id=$1", 1),
        ] {
            assert_eq!(super::parameters(sql), parameters, "{sql}");
        }
    }

    #[test]
    fn a_dollar_in_a_string_a_name_or_a_comment_is_no_parameter() {
        for (sql, parameters) in [
            ("SELECT '$1', \"$2\"", 0),
            ("SELECT 'it''s $1', \"a\"\"$2\"", 0),
            ("SELECT E'\\'$1', e'\\\\' || $2", 2),
            ("SELECT '\\' || $1", 1),
            ("SELECT 1 -- $1\n, $2", 2),
            ("SELECT 1 -- $1", 0),
            ("SELECT /* $1 /* $2 */ $3 */ $4", 4),
            ("SELECT /* $1 /* $2 */ $3", 0),
            ("SELECT /**/ $1, /*/ $2 */ $3", 3),
            ("SELECT $$ $1 $$, $tag$ $2 $$ $3 $tag$, $4", 4),
            ("SELECT $a$ $1", 0),
            ("SELECT a$1, h\u{e9}llo$2, _$3 FROM notes", 0),
            ("SELECT 1$1", 0),
            ("SELECT 'unclosed $1", 0),
            ("SELECT \"unclosed $1", 0),
            ("SELECT $", 0),
            ("SELECT $ 1, $a", 0),
            ("SELECT U&'d\\0061t$1', B'1', X'$2' || $3", 3),
            ("SELECT date'2020-01-01' + $1", 1),
        ] {
            assert_eq!(super::parameters(sql), parameters, "{sql}");
        }
    }

    #[test]
    fn a_number_past_the_most_is_the_most() {
        assert_eq!(
            super::parameters("SELECT $1, $99999999999999999999999999"),
            usize::MAX
        );
        assert_eq!(parameter("007"), 7);
    }
}
