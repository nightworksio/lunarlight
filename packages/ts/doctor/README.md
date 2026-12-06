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
  cannot be made without what it means and what to do, since a problem that
  does not say what to do is a dead end.
- `Evidence` is what a check saw. Its value is a `SecretText`, which keeps each
  `Secret` apart from the plain text around it, so a report prints
  `redis://cache:[REDACTED:CACHE_PASSWORD]@cache.example` and never the
  password. A secret's string, JSON and inspection are all its redaction.
  Both are the types of `@nightworksio/lunarlight-secret`, handed out here as
  well.
- `Report.run` runs the checks one after another, so a check that changes what
  the next one sees behaves the same on every run. A doctor that wants them at
  once runs them itself and adds each finding with `push`.
- `text()` is for a person, `json()` follows the report format of
  `schemas/doctor-report.schema.json`, and `github()` writes an annotation for
  each check that did not simply hold. Nothing here prints: where the output
  goes is the application's choice.
- `markdown()` is the summary of a CI step, such as the file
  `$GITHUB_STEP_SUMMARY` names: failures first, and never more bytes than a
  step takes (`STEP_SUMMARY`, 1 MiB, or the limit it is given), with a last
  line that says how many checks it left out. Every text in it is inert: what
  Markdown or HTML reads as syntax is written as a character reference, so a
  value adds no markup, HTML, link or mention.
- `sarif()` is a SARIF 2.1.0 log for code scanning, and `codeQuality()` is
  GitLab's Code Quality report. Each finding has the same fingerprint in
  both, made of the doctor's name, the check's id, its file and what it
  found, which stays while lines are added above it. A finding that points
  at no file is placed at the file `unplacedAt` names, since GitHub's code
  scanning and GitLab take none without one. A log kept for an editor names
  the directory its files are in with `rootedAt`.

Every value a report quotes is written so that it cannot start a line of its
own, move the cursor or read as another value: a line break continues the
value on a line that begins with ` |`, and control characters and the ones
that show as nothing are written as their escapes. In an annotation, line
breaks, `%`, `:` and `,` are escaped as the runner's toolkit escapes them.

The same rule is there for a tool that prints text it did not write itself,
such as the names of directories in a repository it scanned:

```ts
import { shown, shownLines } from '@nightworksio/lunarlight-doctor';

shown('invoice‮fdp.exe\n'); // 'invoice\\u{202e}fdp.exe\\n'
shownLines('first\r\nsecond​'); // 'first\nsecond\\u{200b}'
```

`shown` writes one value with every control character, line breaks included,
and every character that shows as nothing (bidirectional controls, zero-width
and tag characters) as its escape. `shownLines` keeps the text's own line
breaks, writing each as `\n`, and escapes everything else. Both write the same
text the same way as the Rust crate and the PHP package.

It depends on no other package. A doctor that reports a `Problem` of
`@nightworksio/lunarlight-problem` makes the finding from its `what`, `means`
and `todo`.
