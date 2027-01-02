# @nightworksio/lunarlight-doctor

The checks a doctor command runs, and its report: for a person, for a program
and for a CI. It writes the same bytes as the Rust crate
`lunarlight-doctor`, and the shared vectors in `vectors/doctor` hold both to
that. It runs in Node, in a browser and in a Cloudflare Worker.

```ts
import { FAILURES, Finding, Location, Report, Secret } from '@nightworksio/lunarlight-doctor';

const report = await Report.run('acme doctor', [
    {
        id: 'cache.url',
        title: "The cache's address",
        run: async () =>
            Finding.warn(
                'The cache is reached without TLS.',
                'Its password crosses the network in the clear.',
                'Use rediss:// in cache.url.',
            )
                .at(Location.atLine('config/app.toml', 12))
                .shown('cache.url', url), // a SecretText: its password is redacted
    },
]);

process.stdout.write(process.env.GITHUB_ACTIONS ? report.github() : report.text());
process.exitCode = report.exitCode(FAILURES);
```

- A `Finding` is `ok`, `warn`, `fail` or `skip`. One that warns or fails
  is made with what it means and what to do, since a problem that does not
  say what to do is a dead end; a check written as sentences says all three
  in one, `Finding.said('warn', sentence)`, which every renderer writes as
  its `what`.
- `Evidence` is what a check saw. Its value is a `SecretText`, which keeps each
  `Secret` apart from the plain text around it, so a report prints
  `redis://cache:[REDACTED:CACHE_PASSWORD]@cache.example` and never the
  password. A secret's string, JSON and inspection are all its redaction.
  Both are the types of `@nightworksio/lunarlight-secret`, handed out here as
  well.
- `Report.run` runs the checks one after another, so a check that changes what
  the next one sees behaves the same on every run. A doctor that wants them at
  once runs them itself and adds each finding with `push`.
- `Report.runWithin` gives each check a time to answer within, by a `Timer`
  such as the one of `@nightworksio/lunarlight-clock`; a check that has not
  answered by then fails, saying so, and the next one runs.
- `text()` is for a person, `json()` follows the report format of
  `schemas/doctor-report.schema.json`, and `github()` writes an annotation for
  each check that did not simply hold, as `annotation` of
  `@nightworksio/lunarlight-ci` writes one. Nothing here prints: where the
  output goes is the application's choice.
- `text(say)` and `markdown(within, say)` put the words around the findings,
  such as the name of each part and the count, into a reader's language.
  `say` is handed the id and the arguments of each, and one it answers
  nothing for stays in English.
- Each sentence of a `Finding`, and a check's title, is a text or a `Message`
  of `@nightworksio/lunarlight-said`. `say` puts a message in the reader's
  language too, `translated(say)` does so for every rendering, and `json()`
  writes its id and its public arguments as `said`. A text stays as it was
  written.
- `markdown()` is the summary of a CI step, such as the file
  `$GITHUB_STEP_SUMMARY` names: failures first, and never more bytes than a
  step takes (`STEP_SUMMARY`, 1 MiB, or the limit it is given), with a last
  line that says how many checks it left out, as `summary` of
  `@nightworksio/lunarlight-ci` keeps one. Every text in it is quoted as that
  package's `inline` quotes it: what Markdown or HTML reads as syntax is
  written as a character reference, so a value adds no markup, HTML, link or
  mention.
- `sarif()` is a SARIF 2.1.0 log for code scanning, and `codeQuality()` is
  GitLab's Code Quality report. Each finding has the same fingerprint in
  both, made of the doctor's name, the check's id, its file and what it
  found, which stays while lines are added above it. A finding that points
  at no file is placed at the file `unplacedAt` names, since GitHub's code
  scanning and GitLab take none without one; `codeQualityUnplaced()` names
  each check the Code Quality report then has no issue for. A log kept for
  an editor names the directory its files are in with `rootedAt`.
- `annotated()` is the report as the annotations of a check run: each
  check that did not simply hold, on its line or on line 1 of its file, in
  the shape `updateCheckRun` of `@nightworksio/lunarlight-forge-ci` takes.
  A finding that points at no file is listed apart as `unplaced`, or put
  at the file `unplacedAt` names, so none is left out unsaid.
  `annotations()` writes the same as JSON, for a program that sends them
  by a client of its own.
- `setExtension()` keeps an application's own JSON object beside the checks,
  a section of its own such as a federation's state: `json()` writes it as
  `extension` and `sarif()` as the run's `properties.extension`, as the
  application wrote it with the space between its tokens taken out. It is
  read with each key once, and refused otherwise.
  Nothing in it is redacted, so `setExtensionChecked()` keeps it only once a
  gate, such as the `Gate` of `@nightworksio/lunarlight-redact`, finds none
  of the application's secrets in it.

Every value a report quotes is written so that it cannot start a line of its
own, move the cursor or read as another value: a line break continues the
value on a line that begins with a space and `|`, and control characters and
the ones that show as nothing are written as their escapes. In an annotation,
line breaks, `%`, `:` and `,` are escaped as the runner's toolkit escapes them.

The rule is the one of `@nightworksio/lunarlight-shown`, whose `shown` and
`shownLines` a tool that prints text it did not write itself, such as the
names of directories in a repository it scanned, imports from there. An annotation drops the format characters of that package's list
instead, as a CI's log does.

It depends on `@nightworksio/lunarlight-secret`,
`@nightworksio/lunarlight-shown` and `@nightworksio/lunarlight-ci`. A doctor that reports a `Problem` of
`@nightworksio/lunarlight-problem` makes the finding from its `what`, `means`
and `todo`.
