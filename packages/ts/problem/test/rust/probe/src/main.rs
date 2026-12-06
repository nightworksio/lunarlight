//! Reads one line of `inputs.ts` from each line, as a JSON string, and writes
//! what the Rust crate makes of it on a line of its own.

#![forbid(unsafe_code)]

use std::io::{BufRead, Write};

use lunarlight_secret::withheld::{
    Withholder, is_secret, login, withheld, withheld_by, withheld_text, without_credentials,
    without_query,
};
use serde_json::json;

type Failure = Box<dyn std::error::Error>;

fn main() -> Result<(), Failure> {
    let worded = Withholder::new("(set, not shown)").ok_or("a marker that is blank")?;
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let given: String = serde_json::from_str(&line?)?;
        let given = given.as_str();
        let answer = json!({
            "withheld": withheld(given),
            "text": withheld_text(given),
            "query": without_query(given),
            "credentials": without_credentials(given),
            "none": withheld_by(given, &|_| false),
            "all": withheld_by(given, &|_| true),
            "secret": is_secret(given),
            "login": login(given),
            "worded": worded.withheld_text(given),
            "marker": Withholder::new(given).is_some(),
        });
        writeln!(out, "{answer}")?;
    }
    out.flush()?;
    Ok(())
}
