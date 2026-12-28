//! What is done before the pages, a sign-in most of all, read from a file
//! that names each value it fills in and holds none.

use std::path::Path;

use lunarlight_browser::Step;
use lunarlight_secret::Secret;
use serde_json::{Map, Value as Json};

/// What each step of a file is.
const SHAPE: &str = "is none of {\"go\": URL}, {\"fill\": SELECTOR, \"with\": VARIABLE}, \
     {\"click\": SELECTOR}, {\"wait\": SELECTOR} and {\"at\": URL}";

/// The steps the JSON `text` lists, each value read by `variable` from the
/// environment under the name the step gives it.
///
/// ```json
/// [
///   { "go": "https://app.example/login" },
///   { "fill": "#email", "with": "APP_EMAIL" },
///   { "fill": "#password", "with": "APP_PASSWORD" },
///   { "click": "button[type=submit]" },
///   { "at": "https://app.example/home" }
/// ]
/// ```
///
/// A value goes into the browser and nowhere else: it is held as a secret
/// called by its variable's name, which is all that is ever shown of it.
///
/// # Errors
///
/// What is wrong with the file, by the number of the step, from 0; or the
/// variable that is not set. Neither quotes the file, whose addresses may
/// hold a token.
pub fn steps(text: &str, variable: impl Fn(&str) -> Option<String>) -> Result<Vec<Step>, String> {
    let listed: Vec<Map<String, Json>> = serde_json::from_str(text)
        .map_err(|_| "the steps are no JSON list of objects".to_owned())?;
    let numbered = listed.iter().enumerate();
    numbered
        .map(|(at, listed)| step(listed, &variable).map_err(|why| format!("step {at} {why}")))
        .collect()
}

/// The one step `listed` is.
fn step(
    listed: &Map<String, Json>,
    variable: impl Fn(&str) -> Option<String>,
) -> Result<Step, String> {
    let members: Option<Vec<(&str, &str)>> = listed
        .iter()
        .map(|(key, value)| Some((key.as_str(), value.as_str()?)))
        .collect();
    let read = match members.as_deref() {
        Some([("go", url)]) => Step::go(url),
        Some([("at", url)]) => Step::wait_at(url),
        Some([("click", on)]) => Step::click(on),
        Some([("wait", there)]) => Step::wait_for(there),
        Some([("fill", into), ("with", name)] | [("with", name), ("fill", into)]) => {
            let value = variable(name)
                .ok_or_else(|| format!("is filled with the variable {name}, which is not set"))?;
            Step::fill(into, Secret::named(*name, value))
        }
        _ => return Err(SHAPE.to_owned()),
    };
    read.map_err(|why| format!("is refused: {why}"))
}

/// The steps of the file at `path`.
///
/// # Errors
///
/// Those of [`steps`], and that the file cannot be read.
pub(crate) fn read(
    path: &Path,
    variable: impl Fn(&str) -> Option<String>,
) -> Result<Vec<Step>, String> {
    let text =
        std::fs::read_to_string(path).map_err(|why| format!("the steps cannot be read: {why}"))?;
    steps(&text, variable)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<Vec<Step>, String> {
        steps(text, |name| {
            (name == "APP_WORD").then(|| "hunter2".to_owned())
        })
    }

    #[test]
    fn each_step_is_read_and_no_value_is_shown() {
        let read = read(
            r##"[{"go":"https://a.example/in?t=t-1"},{"fill":"#w","with":"APP_WORD"},
                {"with":"APP_WORD","fill":"#v"},{"click":"b"},{"wait":"h1"},{"at":"https://a.example/"}]"##,
        )
        .unwrap();
        let names: Vec<_> = read.iter().map(Step::name).collect();
        assert_eq!(names, ["go", "fill", "fill", "click", "wait", "address"]);
        let shown = format!("{read:?}");
        assert!(shown.contains("APP_WORD"), "{shown}");
        assert!(
            !shown.contains("hunter2") && !shown.contains("t-1"),
            "{shown}"
        );
    }

    #[test]
    fn what_is_wrong_is_said_by_the_steps_number_and_quotes_nothing() {
        let none = "the steps are no JSON list of objects";
        for (text, said) in [
            ("{}", none.to_owned()),
            ("[1]", none.to_owned()),
            ("t-1", none.to_owned()),
            (r#"[{"wait":"a"},{"tap":"t-1"}]"#, format!("step 1 {SHAPE}")),
            ("[{}]", format!("step 0 {SHAPE}")),
            (r#"[{"click":1}]"#, format!("step 0 {SHAPE}")),
            (r#"[{"click":"a","wait":"b"}]"#, format!("step 0 {SHAPE}")),
            (r##"[{"fill":"#w"}]"##, format!("step 0 {SHAPE}")),
            (
                r##"[{"fill":"#w","with":"APP_MAIL"}]"##,
                "step 0 is filled with the variable APP_MAIL, which is not set".to_owned(),
            ),
            (
                r#"[{"go":"file:///t-1"}]"#,
                "step 0 is refused: the page's address is no http or https URL a run takes"
                    .to_owned(),
            ),
        ] {
            assert_eq!(read(text).unwrap_err(), said, "{text}");
        }
    }
}
