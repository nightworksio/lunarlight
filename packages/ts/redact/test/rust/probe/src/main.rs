//! Reads one input of `inputs.ts` from each line, and writes the answer of the
//! Rust crate on a line of its own.

#![forbid(unsafe_code)]

use std::io::{BufRead, Write};

use lunarlight_redact::{Keys, Redactor, Report, Shape};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

type Failure = Box<dyn std::error::Error>;

fn main() -> Result<(), Failure> {
    let standard = Redactor::builder()
        .known(vec![Secret::named("n", "one\ntwo"), Secret::new("QUJD")])
        .build()?;
    let settings = Redactor::builder()
        .keys(Keys::credentials().and(Keys::settings()).named(&["pin"]))
        .build()?;
    let odd = Redactor::builder()
        .marker("[X]")
        .keys(Keys::none())
        .known(
            ["ab", "bca", "a\nb", "X", "]a", "b[", "aaa"]
                .map(Secret::new)
                .to_vec(),
        )
        .shapes(vec![
            Shape::new("run", "#([a-c]+)")?,
            Shape::new("end", "c$")?,
            Shape::new("pair", r"b\[?b")?,
            Shape::new("lazy", r"(?:x+?|y{2,3})z*?(a|ab)(c|bcd)?")?,
        ])
        .build()?;
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let input: Value = serde_json::from_str(&line?)?;
        // A field that is left out is nothing, and read as none.
        let field = |name: &str| input.get(name);
        let redactor = match field("rules").and_then(Value::as_str) {
            Some("standard") => &standard,
            Some("settings") => &settings,
            _ => &odd,
        };
        let mut report = Report::default();
        let answer = if let Some(text) = field("text").and_then(Value::as_str) {
            let whole = redactor.text_reported(text, &mut report).into_owned();
            let longest = field("longest")
                .and_then(Value::as_u64)
                .ok_or("no longest line")?;
            let size = field("size").and_then(Value::as_u64).ok_or("no size")?;
            let mut stream = redactor.stream().longest_line(usize::try_from(longest)?);
            let mut all = Vec::new();
            for piece in text.as_bytes().chunks(usize::try_from(size)?) {
                all.extend(stream.push(piece));
            }
            all.extend(stream.finish());
            json!({
                "text": whole,
                "report": report,
                "stream": String::from_utf8_lossy(&all),
                "sreport": stream.report(),
            })
        } else {
            let mut value = field("value").cloned().unwrap_or(Value::Null);
            // The inputs are far below the most values a redactor reads, so a refusal is the
            // probe's failure, and no answer.
            redactor.value_reported(&mut value, &mut report)?;
            json!({ "value": value, "report": report })
        };
        writeln!(out, "{answer}")?;
    }
    Ok(())
}
