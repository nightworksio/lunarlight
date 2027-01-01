//! The shared vectors of `vectors/ci/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is the first directory of its case.
//!
//! - `job/…`: `input` is `{ "variables", "event", "as" }`: the job's
//!   variables, an object of a text by its name; the text of the event a
//!   GitHub-style runner names, which may be left out; and the CI the
//!   variables are read as, whatever says which CI it is, left out where
//!   the CI is told from them. `expect` is `{ "ok": { "in_ci", "job" } }`:
//!   whether the variables say the job runs in any CI, and `null` where no
//!   CI here is told, or else `{ "ci", "repository", "ref", "branch",
//!   "tag", "commit", "default_branch", "pull_request", "url", "pipeline",
//!   "output_file", "environment_file", "summary_file", "api_url",
//!   "workflow", "run_id", "run_attempt", "job_id", "event_name",
//!   "event_file" }`,
//!   each `null` where the CI says nothing of it. `pull_request` is
//!   `{ "number", "target", "fork" }`, `fork` `true`, `false` or `null`;
//!   `workflow` is `{ "repository", "path", "reference" }`. A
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
//! - `json/…`: `input` is `{ "text", "limits" }`, any text, and `expect`
//!   the line of a log that holds it as JSON, or `null` where it is no JSON
//!   within `limits`. `limits` is `{ "bytes", "depth" }`, and where it is
//!   left out `json`'s own: 1048576 bytes, 128 deep.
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
//! - `id-token/…`: `input` is `{ "variables", "ask", "answer" }`: the
//!   job's variables as in `job/…`; what is asked, `{ "audience",
//!   "variable", "service_connection" }`, each left out where it is not;
//!   and the CI's answer to the request for the token, `{ "status",
//!   "headers", "body" }`, `headers` `[name, value]` pairs and `body` a
//!   text or `null` where it is longer than is read, beside `most_bytes`,
//!   the most bytes of it that were read, left out where nothing is
//!   answered. `expect` is `{ "ok": { "held" } }`, the token a
//!   variable holds, or `{ "ok": { "request", "token" } }`: the request,
//!   `{ "method", "url", "headers", "body" }` with its headers as `Name:
//!   value` in order and every secret in full, and the token the answer
//!   holds, left out where there is no answer. In place of `variables`,
//!   `github` is `{ "url", "token" }`, GitHub's request URL and request
//!   token as a caller holds them itself, asked with as GitHub Actions is,
//!   whatever the variables say. An error is `no_ci`, `unsupported`,
//!   `unnamed`, `not_set`, `not_granted`, `bad_token`, `address`,
//!   `refused`, `too_long`, `unanswered`, `unreadable` or `audience`;
//!   `too_long` names `most_bytes` beside it, the limit that held, and
//!   `address` the `fault` `http` names in the URL to ask.
//! - `uses/…`: `input` is `{ "text" }`, a `uses:`. `expect` is `{ "ok": {
//!   "form", "pinned", "owner", "repository", "path", "reference",
//!   "image", "digest" } }`, `form` `action`, `local` or `docker` and each
//!   other `null` where the form has none of it, or an error: `empty`,
//!   `expression`, `no_reference` or `malformed`.
//! - `workflow/…`: `input` is `{ "text", "values" }`, `values` the most
//!   values the text is read with, left out for `yaml`'s own. `expect` is
//!   `{ "ok": { "name", "triggers", "permissions", "env", "defaults",
//!   "jobs", "images" } }`: each trigger `{ "event", "filters" }`, the
//!   filters `[key, [values]]` in order; permissions `null`, `read-all`,
//!   `write-all` or `[scope, access]` pairs in order; each job `{ "id",
//!   "line", "name", "if", "needs", "permissions", "env", "defaults",
//!   "runs_on", "environment", "container", "services", "uses", "with",
//!   "secrets", "steps" }` and each step `{ "line", "id", "name", "if",
//!   "run", "run_lines", "shell", "working_directory", "uses", "with",
//!   "env" }`, a `uses` `null` or `{ "text", "line", "pinned", "form",
//!   "error" }`, `run_lines` each line of
//!   `run` as `[line, text]`, `[]` where there is none, and an `env` or a
//!   `with` `null` or `{ "line", "expression", "entries" }`, each entry `{
//!   "name", "value", "line" }`. An error is `{ "error", "line" }`:
//!   `shape`, or the kind `yaml` names.
//!
//!   A `defaults` is `null` or `{ "shell", "working_directory" }`. Each of
//!   these is `null` where the job has none: its `runs_on` is `{ "group",
//!   "labels" }`, its `environment` `{ "name", "url" }`, its `container` an
//!   image, `{ "text", "line", "file", "digest", "pinned" }`, its `services`
//!   `{ "expression", "entries" }`, each entry `{ "id", "line", "image" }`,
//!   and its `secrets` `"inherit"` or as a `with`. The `images` of the
//!   workflow are the text of each, in order.
//! - `action/…`: `input` is `{ "text", "values" }`, an action's
//!   `action.yml`, as in `workflow/…`. `expect` is `{ "ok": { "name",
//!   "using", "image", "steps" } }`, the image as a job's container and each
//!   step as in `workflow/…`, or an error as in `workflow/…`.
//! - `results/request/…`: `input` is `{ "url", "token" }` or `{
//!   "variables" }`, the service, and `call`, `{ "method" }` with its
//!   arguments: `lookup` `key`, `restore`, `version`; `reserve` `key`,
//!   `version`; `finalize` `key`, `version`, `size`; `create_artifact`
//!   `name`, `media`; `finalize_artifact` `name`, `size`, `digest`;
//!   `list_artifacts` `name`; `artifact_address` and `delete_artifact`
//!   `name`. `expect` is the request, as in `id-token/…`, or an error:
//!   `not_set`, `bad_token`, `address` or `no_run`.
//! - `results/answer/…`: `input` is `{ "read", "status", "headers", "body"
//!   }`, the answer as in `id-token/…`, read as the answer to `lookup`
//!   (`{ "key", "address" }` or `null`), `reserved` (`{ "upload" }`,
//!   `taken` or `denied`), `finalized`, `artifact_finalized` or `deleted`
//!   (an id, or `unnamed` where it is done and names none that can be
//!   read), `created` or `address` (a signed address), or `listed`
//!   (each `{ "id", "name", "size", "digest" }`). With `https_only` true
//!   the caller takes a signed address that is `https` alone. An error is `address`,
//!   `refused`, `too_long`, `unanswered`, `unsaid` or `not_kept`, `too_long`
//!   with `most_bytes` as in `id-token/…`, and one about a field of the
//!   answer with its name as `field`. An `address` error of either kind
//!   has its `fault`, as in `id-token/…`.
//!
//! The variables of a job hold no credential: every token here is
//! invented, and so is every JWT, whose signature signs nothing.

#[cfg(test)]
mod runner {
    use lunarlight_ci::results::{self, Done, Reservation, Results, ResultsError, Signed};
    use lunarlight_ci::workflow::{
        ActionFile, Defaults, Handed, Image, Permissions, Services, Step, Used, Uses, UsesError,
        Values, Workflow,
    };
    use lunarlight_ci::{
        Annotation, Ask, Asking, Found, IdTokenError, Inline, Job, Level, LogLine, PullRequest,
        Summary, Variables, continuing, inert, inert_json, inert_json_within, masks, output,
    };
    use lunarlight_http::base::Fault;
    use lunarlight_http::{Headers, Request, Response};
    use lunarlight_secret::Secret;
    use lunarlight_testkit::vectors::{Vector, error_on_line};
    use lunarlight_yaml::Options;
    use serde_json::{Value, json};

    /// `vectors/ci/`, read when each test runs.
    const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/ci");

    fn vectors() -> Vec<(String, String)> {
        lunarlight_testkit::vectors::read(VECTORS).unwrap()
    }

    fn text<'v>(input: &'v Value, name: &str) -> &'v str {
        input[name]
            .as_str()
            .unwrap_or_else(|| panic!("{name} is no text"))
    }

    /// `json`'s options with the limits a `json/…` vector sets.
    fn within(limits: &Value) -> lunarlight_json::Options {
        let most = |name: &str| {
            usize::try_from(
                limits[name]
                    .as_u64()
                    .unwrap_or_else(|| panic!("{name} is no count")),
            )
            .unwrap()
        };
        lunarlight_json::Options::new().limits(
            lunarlight_json::Limits::new()
                .bytes(most("bytes"))
                .depth(most("depth")),
        )
    }

    fn job(input: &Value) -> Value {
        let variables = variables(input);
        let in_ci = variables.in_ci();
        let read = match input["as"].as_str() {
            Some(name) => {
                let ci = lunarlight_ci::Ci::ALL
                    .into_iter()
                    .find(|ci| ci.name() == name)
                    .unwrap_or_else(|| panic!("{name} is no CI"));
                Some(Job::of(ci, &variables))
            }
            None => Job::read(&variables),
        };
        let Some(mut job) = read else {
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
            "api_url": job.api_url(),
            "workflow": job.workflow().map(|workflow| json!({
                "repository": workflow.repository(),
                "path": workflow.path(),
                "reference": workflow.reference(),
            })),
            "run_id": job.run_id(),
            "run_attempt": job.run_attempt(),
            "job_id": job.job_id(),
            "event_name": job.event_name(),
            "event_file": job.event_file(),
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
            .map_or(lunarlight_ci::MOST_STEP_SUMMARY_BYTES, |within| {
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

    /// A request as a vector writes it: its headers as `Name: value` in
    /// order, every secret in full, and its body as the JSON it holds, as
    /// text, or `null`.
    fn request(request: &Request) -> Value {
        let headers: Vec<String> = request
            .headers
            .iter()
            .map(|(name, value)| format!("{name}: {}", value.expose().as_str()))
            .collect();
        let body = if request.body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&request.body)
                .unwrap_or_else(|_| json!(String::from_utf8(request.body.clone()).unwrap()))
        };
        json!({
            "method": request.method.as_str(),
            "url": request.url.expose().as_str(),
            "headers": headers,
            "body": body,
        })
    }

    /// An error as a vector expects it: its kind, the most bytes read of an
    /// answer too long, and what is wrong with an address, where it names
    /// them.
    fn failed(kind: &str, most: Option<usize>, fault: Option<Fault>) -> Value {
        let mut failed = json!({ "error": kind });
        if let Some(most) = most {
            failed["most_bytes"] = json!(most);
        }
        if let Some(fault) = fault {
            failed["fault"] = json!(fault.kind());
        }
        failed
    }

    /// The answer `answer` writes: `status`, `headers` as `[name, value]`
    /// pairs, and `body`, or `null` for one longer than is read, of which
    /// `most_bytes` were read.
    fn response(answer: &Value) -> Response {
        let status = u16::try_from(answer["status"].as_u64().unwrap()).unwrap();
        let headers = Headers::received(
            answer["headers"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default()
                .iter()
                .map(|pair| (pair[0].as_str().unwrap(), pair[1].as_str().unwrap())),
        );
        match answer["body"].as_str() {
            Some(body) => Response::new(status, headers, body),
            None => Response {
                body: None,
                most: usize::try_from(answer["most_bytes"].as_u64().unwrap()).unwrap(),
                ..Response::new(status, headers, "")
            },
        }
    }

    /// The job's variables, lent by the vector's own text.
    fn variables(input: &Value) -> Variables<'_> {
        input["variables"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str().unwrap()))
            .collect()
    }

    fn id_token(input: &Value) -> Result<Value, Value> {
        let refused = |error: IdTokenError| failed(error.kind(), error.most(), error.fault());
        let mut ask = Ask::new();
        let asked = &input["ask"];
        if let Some(audience) = asked["audience"].as_str() {
            ask = ask.audience(audience);
        }
        if let Some(variable) = asked["variable"].as_str() {
            ask = ask.variable(variable);
        }
        if let Some(connection) = asked["service_connection"].as_str() {
            ask = ask.service_connection(connection);
        }
        let found = match input.get("github") {
            Some(held) => {
                let secret = |name: &str| Secret::new(held[name].as_str().unwrap().to_owned());
                let asking = Asking::github(&secret("url"), secret("token"), &ask);
                Found::Asked(asking.map_err(refused)?)
            }
            None => lunarlight_ci::id_token(&variables(input), &ask).map_err(refused)?,
        };
        match found {
            Found::Held(token) => Ok(json!({ "held": token.expose().as_str() })),
            Found::Asked(asking) => {
                let shown = request(&asking.request());
                let Some(answer) = input.get("answer") else {
                    return Ok(json!({ "request": shown }));
                };
                let token = asking.read(&response(answer)).map_err(refused)?;
                Ok(json!({ "request": shown, "token": token.expose().as_str() }))
            }
            _ => panic!("no other way of handing a token over"),
        }
    }

    fn uses(text: &str) -> Result<Value, &'static str> {
        let uses = Uses::read(text).map_err(|error| error.kind())?;
        let mut found = json!({
            "form": uses.form(), "pinned": uses.pinned(),
            "owner": null, "repository": null, "path": null, "reference": null,
            "image": null, "digest": null,
        });
        match &uses {
            Uses::Action(action) => {
                found["owner"] = json!(action.owner());
                found["repository"] = json!(action.repository());
                found["path"] = json!(action.path());
                found["reference"] = json!(action.reference());
            }
            Uses::Local(local) => found["path"] = json!(local.path()),
            Uses::Docker(docker) => {
                found["image"] = json!(docker.image());
                found["digest"] = json!(docker.digest());
            }
            _ => panic!("no other form"),
        }
        Ok(found)
    }

    fn used(used: Option<&Used>) -> Value {
        used.map_or(Value::Null, |used| {
            json!({
                "text": used.text(),
                "line": used.line(),
                "pinned": used.pinned(),
                "form": used.uses().ok().map(Uses::form),
                "error": used.uses().err().map(UsesError::kind),
            })
        })
    }

    fn permissions(permissions: Option<&Permissions>) -> Value {
        match permissions {
            None => Value::Null,
            Some(Permissions::ReadAll) => json!("read-all"),
            Some(Permissions::WriteAll) => json!("write-all"),
            Some(Permissions::Scopes(scopes)) => json!(
                scopes
                    .iter()
                    .map(|(scope, access)| json!([scope, access.name()]))
                    .collect::<Vec<_>>()
            ),
            Some(_) => panic!("no other permissions"),
        }
    }

    fn values(values: Option<&Values>) -> Value {
        values.map_or(Value::Null, |values| {
            let entries: Vec<Value> = values
                .entries()
                .iter()
                .map(|entry| {
                    json!({ "name": entry.name(), "value": entry.value(), "line": entry.line() })
                })
                .collect();
            json!({
                "line": values.line(),
                "expression": values.expression(),
                "entries": entries,
            })
        })
    }

    fn image(image: Option<&Image>) -> Value {
        image.map_or(Value::Null, |image| {
            json!({
                "text": image.text(), "line": image.line(), "file": image.file(),
                "digest": image.digest(), "pinned": image.pinned(),
            })
        })
    }

    fn services(services: Option<&Services>) -> Value {
        services.map_or(Value::Null, |services| {
            let entries: Vec<Value> = services
                .entries()
                .iter()
                .map(|service| {
                    json!({
                        "id": service.id(), "line": service.line(), "image": image(service.image()),
                    })
                })
                .collect();
            json!({ "expression": services.expression(), "entries": entries })
        })
    }

    fn defaults(defaults: Option<&Defaults>) -> Value {
        defaults.map_or(Value::Null, |defaults| {
            json!({
                "shell": defaults.shell(), "working_directory": defaults.working_directory(),
            })
        })
    }

    fn steps(steps: &[Step]) -> Vec<Value> {
        steps
            .iter()
            .map(|step| {
                let lines: Vec<Value> = step
                    .run_lines()
                    .map(|(line, text)| json!([line, text]))
                    .collect();
                json!({
                    "line": step.line(), "id": step.id(), "name": step.name(),
                    "if": step.condition(), "run": step.run(), "run_lines": lines,
                    "shell": step.shell(), "working_directory": step.working_directory(),
                    "uses": used(step.uses()), "with": values(step.with()),
                    "env": values(step.env()),
                })
            })
            .collect()
    }

    fn options(input: &Value) -> Options {
        let mut options = Options::new();
        if let Some(values) = input["values"].as_u64() {
            options = options.values(usize::try_from(values).unwrap());
        }
        options
    }

    fn action(input: &Value) -> Result<Value, Value> {
        let action = ActionFile::read(text(input, "text"), &options(input))
            .map_err(|error| error_on_line(error.kind(), Some(error.line())))?;
        Ok(json!({
            "name": action.name(), "using": action.using(), "image": image(action.image()),
            "steps": steps(action.steps()),
        }))
    }

    fn workflow(input: &Value) -> Result<Value, Value> {
        let workflow = Workflow::read(text(input, "text"), &options(input))
            .map_err(|error| error_on_line(error.kind(), Some(error.line())))?;
        let triggers: Vec<Value> = workflow
            .triggers()
            .iter()
            .map(|trigger| json!({ "event": trigger.event(), "filters": trigger.filters() }))
            .collect();
        let jobs: Vec<Value> = workflow
            .jobs()
            .iter()
            .map(|job| {
                let steps = steps(job.steps());
                let runs_on = job
                    .runs_on()
                    .map(|runner| json!({ "group": runner.group(), "labels": runner.labels() }));
                let environment = job.environment().map(
                    |environment| json!({ "name": environment.name(), "url": environment.url() }),
                );
                let secrets = match job.secrets() {
                    Some(Handed::Everything) => json!("inherit"),
                    Some(Handed::Named(named)) => values(Some(named)),
                    Some(_) => panic!("no other secrets"),
                    None => Value::Null,
                };
                json!({
                    "id": job.id(), "line": job.line(), "name": job.name(),
                    "if": job.condition(), "needs": job.needs(),
                    "permissions": permissions(job.permissions()),
                    "env": values(job.env()), "uses": used(job.uses()), "steps": steps,
                    "runs_on": runs_on, "environment": environment,
                    "defaults": defaults(job.defaults()), "container": image(job.container()),
                    "services": services(job.services()), "with": values(job.with()),
                    "secrets": secrets,
                })
            })
            .collect();
        Ok(json!({
            "name": workflow.name(),
            "triggers": triggers,
            "permissions": permissions(workflow.permissions()),
            "env": values(workflow.env()),
            "defaults": defaults(workflow.defaults()),
            "jobs": jobs,
            "images": workflow.images().map(Image::text).collect::<Vec<_>>(),
        }))
    }

    /// An error of the results service as a vector expects it: as
    /// [`failed`] writes one, with the field it is about, where it names it.
    fn results_failed(error: &ResultsError) -> Value {
        let mut failed = failed(error.kind(), error.most(), error.fault());
        if let Some(field) = error.field() {
            failed["field"] = json!(field);
        }
        failed
    }

    /// What the service did, as a vector expects it.
    fn done(done: Done) -> Value {
        done.id().map_or_else(|| json!("unnamed"), |id| json!(id))
    }

    /// The results service of `results/…`: `request/…` asks for the
    /// request of a `call`, and `answer/…` reads an answer as `read` says.
    fn results(case: &str, input: &Value) -> Result<Value, Value> {
        let refused = |error: ResultsError| results_failed(&error);
        let shown =
            |made: Result<Request, ResultsError>| made.map(|made| request(&made)).map_err(refused);
        if case.starts_with("results/request/") {
            let service = match input.get("variables") {
                Some(_) => Results::from_variables(&variables(input)),
                None => Results::new(
                    text(input, "url"),
                    Secret::new(text(input, "token").to_owned()),
                ),
            }
            .map_err(refused)?;
            let call = &input["call"];
            let name = |key: &str| call[key].as_str().unwrap();
            let texts = |key: &str| -> Vec<&str> {
                call[key]
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_default()
                    .iter()
                    .map(|one| one.as_str().unwrap())
                    .collect()
            };
            return match name("method") {
                "lookup" => Ok(request(&service.lookup(
                    name("key"),
                    &texts("restore"),
                    name("version"),
                ))),
                "reserve" => Ok(request(&service.reserve(name("key"), name("version")))),
                "finalize" => Ok(request(&service.finalize(
                    name("key"),
                    name("version"),
                    call["size"].as_u64().unwrap(),
                ))),
                "create_artifact" => shown(service.create_artifact(name("name"), name("media"))),
                "finalize_artifact" => shown(service.finalize_artifact(
                    name("name"),
                    call["size"].as_u64().unwrap(),
                    call["digest"].as_str(),
                )),
                "list_artifacts" => shown(service.list_artifacts(call["name"].as_str())),
                "artifact_address" => shown(service.artifact_address(name("name"))),
                "delete_artifact" => shown(service.delete_artifact(name("name"))),
                other => panic!("{other} is no method"),
            };
        }
        results_answer(input)
    }

    /// An answer of the results service, read as `read` says.
    fn results_answer(input: &Value) -> Result<Value, Value> {
        let refused = |error: ResultsError| results_failed(&error);
        let response = response(input);
        let https_only = input["https_only"].as_bool().unwrap_or_default();
        let signed = |signed: &Signed| {
            let signed = signed.clone();
            let taken = if https_only {
                signed.https_only().map_err(refused)?
            } else {
                signed
            };
            Ok::<Value, Value>(json!(taken.expose().expose()))
        };
        match text(input, "read") {
            "lookup" => match results::read_lookup(&response).map_err(refused)? {
                Some(hit) => Ok(json!({ "key": hit.key(), "address": signed(hit.address())? })),
                None => Ok(Value::Null),
            },
            "reserved" => Ok(match results::read_reserved(&response).map_err(refused)? {
                Reservation::Upload(address) => json!({ "upload": signed(&address)? }),
                Reservation::Taken => json!("taken"),
                Reservation::Denied => json!("denied"),
                _ => panic!("no other reservation"),
            }),
            "finalized" => results::read_finalized(&response)
                .map(done)
                .map_err(refused),
            "created" => signed(&results::read_created(&response).map_err(refused)?),
            "artifact_finalized" => results::read_artifact_finalized(&response)
                .map(done)
                .map_err(refused),
            "deleted" => results::read_deleted(&response).map(done).map_err(refused),
            "address" => signed(&results::read_address(&response).map_err(refused)?),
            "listed" => Ok(json!(
                results::read_listed(&response)
                    .map_err(refused)?
                    .iter()
                    .map(|artifact| json!({
                        "id": artifact.id(), "name": artifact.name(),
                        "size": artifact.size(), "digest": artifact.digest(),
                    }))
                    .collect::<Vec<_>>()
            )),
            other => panic!("{other} is no answer read"),
        }
    }

    fn answer(case: &str, input: &Value) -> Result<Value, Value> {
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
                .map_err(|error| json!({ "error": error.kind() }))?
            ),
            "inert" => json!(inert(text(input, "text"))),
            "continuing" => json!(continuing(text(input, "line"), text(input, "text"))),
            "json" => json!(match input.get("limits") {
                None => inert_json(text(input, "text")),
                Some(limits) => inert_json_within(text(input, "text"), &within(limits)),
            }),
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
            "id-token" => id_token(input)?,
            "uses" => uses(text(input, "text")).map_err(|kind| json!({ "error": kind }))?,
            "workflow" => workflow(input)?,
            "action" => action(input)?,
            "results" => results(case, input)?,
            other => panic!("{other} is no kind of case"),
        })
    }

    #[test]
    fn every_vector_is_answered() {
        lunarlight_testkit::vectors::answer_vectors(VECTORS, "ci", |vector: Vector| {
            let answer = match answer(&vector.case, &vector.input) {
                Ok(answer) => json!({ "ok": answer }),
                Err(error) => error,
            };
            (vector.expect, answer)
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
