# lunarlight-ci

Layer 2, engines: which CI a job runs in, read from a map of its
variables, and what a job writes to its CI's log and step summary, with
nothing in it read as a command or as markup.

A tool that runs in CI asks the same few things of every CI: which one
it is in, what it builds, for which pull request, and where its outputs
and its summary go. Each CI answers in variables of its own, and a tool
that reads them itself reads one or two CIs and guesses at the rest.
Then it writes to the run's log, where a line that starts with `::` is a
command, and quotes text from outside in it: a test's name, an
analyser's message, a branch's name, any of which can mask a value,
set an output or stop every command after it. Here both are values:

- `Job`, what a job's `Variables` say of its run on GitHub Actions,
  Forgejo and Gitea Actions, GitLab CI, Buildkite, `CircleCI`, Azure
  Pipelines, Bitbucket Pipelines and Jenkins: the `Ci`, the
  repository, the ref and the commit, the default branch, the
  `PullRequest` and whether it comes from a fork, the link to the run
  and the files a step writes to. Nothing here reads the environment or
  a file: the caller hands over the variables, and the event a
  GitHub-style runner names (`Job::with_event`).
- Workflow commands written as the runner reads them: an
  `Annotation`, the `masks` of a secret, and an `output` between
  delimiters, each of which nothing it holds can end early.
- `inert`, `continuing` and `LogLine`: text for a log that starts
  no command, as GitHub, Forgejo, Gitea, Azure and `TeamCity` read them,
  however many writes make a line.
- `Inline` and `Summary`: text quoted in a step's summary that is no
  Markdown, and a summary that keeps within the size a runner takes
  (`STEP_SUMMARY`), saying what it left out.
- `Shown` and `ShownLines`: text from elsewhere written so that a
  terminal shows what it is, every control character and every one
  that shows as nothing written as its escape.

Nothing here prints or decides what is worth printing: each is a
string or a `Display`, and the caller writes it where its CI reads it.

The answers are in `vectors/ci/`, for every implementation that reads
them.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
