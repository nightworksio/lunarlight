//! The shared vectors of `vectors/ci/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is the first directory of its case.
//!
//! - `job/…`: `input` is `{ "variables", "event" }`: the job's variables, an
//!   object of a text by its name, and the text of the event a GitHub-style
//!   runner names, which may be left out. `expect` is `{ "ok": { "in_ci",
//!   "job" } }`: whether the variables say the job runs in any CI, and
//!   `null` where no CI here is told, or else `{ "ci", "repository", "ref",
//!   "branch", "tag", "commit", "default_branch", "pull_request", "url",
//!   "pipeline", "output_file", "environment_file", "summary_file" }`,
//!   each `null` where the CI says nothing of it. `pull_request` is
//!   `{ "number", "target", "fork" }`, `fork` `true`, `false` or `null`. A
//!   CI is `github_actions`, `forgejo_actions`, `gitea_actions`,
//!   `gitlab_ci`, `buildkite`, `circleci`, `azure_pipelines`,
//!   `bitbucket_pipelines` or `jenkins`.
//! - `annotation/…`: `input` is `{ "level", "message" }`, with `title`,
//!   `file`, `line`, `end_line`, `column` and `end_column` where the
//!   annotation has them. `expect` is `{ "ok": <the command> }`, one line
//!   without its end.
//! - `mask/…`: `input` is `{ "secret" }`, and `expect` the list of the
//!   commands that mask it.
//! - `output/…`: `input` is `{ "name", "value", "delimiter" }`, and
//!   `expect` what is appended to the file, or an error: `name`,
//!   `delimiter` or `delimiter_in_value`.
//! - `inert/…`: `input` is `{ "text" }`, and `expect` the text as a log
//!   that starts no command holds it.
//! - `continuing/…`: `input` is `{ "line", "text" }`: `text` written to
//!   continue a line that holds `line`.
//! - `log/…`: `input` is `{ "writes" }`, a list of `[text, ended]`, each
//!   written in turn to one line of a log, `ended` where a line break is
//!   written after it. `expect` is the list of what each wrote.
//! - `inline/…`: `input` is `{ "text" }`, and `expect` the text as Markdown
//!   that shows it.
//! - `summary/…`: `input` is `{ "head", "sections", "within", "left_out" }`:
//!   `within` is the most bytes, 1048576 where it is left out, and
//!   `left_out` the line that says what was left out, in which `{limit}`,
//!   `{left}` and `{total}` stand for the most bytes, the sections left out
//!   and the sections handed. `expect` is the summary.
//!
//! The variables of a job hold no credential: every token here is
//! invented.

#[cfg(test)]
mod runner {
    use lunarlight_ci::{
        Annotation, Inline, Job, Level, LogLine, PullRequest, Summary, Variables, continuing,
        inert, masks, output,
    };
    use lunarlight_secret::Secret;
    use lunarlight_testkit::vectors::answer_every;
    use serde_json::{Value, json};

    fn vectors() -> Vec<(String, String)> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/ci");
        lunarlight_testkit::vectors::read(directory).unwrap()
    }

    fn text<'v>(input: &'v Value, name: &str) -> &'v str {
        input[name]
            .as_str()
            .unwrap_or_else(|| panic!("{name} is no text"))
    }

    fn job(input: &Value) -> Value {
        let variables: Variables = input["variables"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, value)| (name.clone(), value.as_str().unwrap().to_owned()))
            .collect();
        let in_ci = variables.in_ci();
        let Some(mut job) = Job::read(&variables) else {
            return json!({ "in_ci": in_ci, "job": null });
        };
        if let Some(event) = input["event"].as_str() {
            job = job.with_event(event);
        }
        let pull = job.pull_request().map(|pull: &PullRequest| {
            json!({ "number": pull.number(), "target": pull.target(), "fork": pull.fork() })
        });
        json!({ "in_ci": in_ci, "job": {
            "ci": job.ci().name(),
            "repository": job.repository(),
            "ref": job.reference(),
            "branch": job.branch(),
            "tag": job.tag(),
            "commit": job.commit(),
            "default_branch": job.default_branch(),
            "pull_request": pull,
            "url": job.url(),
            "pipeline": job.pipeline(),
            "output_file": job.output_file(),
            "environment_file": job.environment_file(),
            "summary_file": job.summary_file(),
        } })
    }

    fn annotation(input: &Value) -> Value {
        let level = match text(input, "level") {
            "notice" => Level::Notice,
            "warning" => Level::Warning,
            "error" => Level::Error,
            other => panic!("{other} is no level"),
        };
        let mut annotation = Annotation::new(level, text(input, "message"));
        if let Some(title) = input["title"].as_str() {
            annotation = annotation.title(title);
        }
        if let Some(file) = input["file"].as_str() {
            annotation = annotation.file(file);
        }
        let number = |name: &str| input[name].as_u64();
        if let Some(line) = number("line") {
            annotation = annotation.line(line);
        }
        if let Some(line) = number("end_line") {
            annotation = annotation.end_line(line);
        }
        if let Some(column) = number("column") {
            annotation = annotation.column(column);
        }
        if let Some(column) = number("end_column") {
            annotation = annotation.end_column(column);
        }
        json!(annotation.to_string())
    }

    fn summary(input: &Value) -> Value {
        let sections: Vec<&str> = input["sections"]
            .as_array()
            .unwrap()
            .iter()
            .map(|section| section.as_str().unwrap())
            .collect();
        let within = input["within"]
            .as_u64()
            .map_or(lunarlight_ci::STEP_SUMMARY, |within| {
                usize::try_from(within).unwrap()
            });
        let template = text(input, "left_out");
        let summary = Summary::new(text(input, "head"), &sections).within(within);
        json!(summary.written(|cut| {
            template
                .replace("{limit}", &cut.limit.to_string())
                .replace("{left}", &cut.left.to_string())
                .replace("{total}", &cut.total.to_string())
        }))
    }

    fn answer(case: &str, input: &Value) -> Result<Value, String> {
        let kind = case.split('/').next().unwrap();
        Ok(match kind {
            "job" => job(input),
            "annotation" => annotation(input),
            "mask" => {
                let secret = Secret::new(text(input, "secret").to_owned());
                let masks: Vec<String> = masks(&secret)
                    .iter()
                    .map(|mask| mask.expose().clone())
                    .collect();
                json!(masks)
            }
            "output" => json!(
                output(
                    text(input, "name"),
                    text(input, "value"),
                    text(input, "delimiter")
                )
                .map_err(|error| error.kind().to_owned())?
            ),
            "inert" => json!(inert(text(input, "text"))),
            "continuing" => json!(continuing(text(input, "line"), text(input, "text"))),
            "log" => {
                let mut line = LogLine::default();
                let written: Vec<String> = input["writes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|write| {
                        line.written(write[0].as_str().unwrap(), write[1].as_bool().unwrap())
                    })
                    .collect();
                json!(written)
            }
            "inline" => json!(Inline(text(input, "text")).to_string()),
            "summary" => summary(input),
            other => panic!("{other} is no kind of case"),
        })
    }

    #[test]
    fn every_vector_is_answered() {
        answer_every(vectors(), |text| {
            let mut vector: Value = serde_json::from_str(&text).unwrap();
            let case = vector["case"].as_str().unwrap().to_owned();
            let answer = match answer(&case, &vector["input"]) {
                Ok(answer) => json!({ "ok": answer }),
                Err(kind) => json!({ "error": kind }),
            };
            (vector["expect"].take(), answer)
        })
        .unwrap();
    }

    #[test]
    fn every_ci_is_told_by_a_vector() {
        let vectors: Vec<Value> = vectors()
            .into_iter()
            .map(|(_, text)| serde_json::from_str(&text).unwrap())
            .collect();
        for ci in lunarlight_ci::Ci::ALL {
            let told = vectors
                .iter()
                .any(|vector| vector["expect"]["ok"]["job"]["ci"] == ci.name());
            assert!(told, "{} is told by no vector", ci.name());
        }
    }
}
