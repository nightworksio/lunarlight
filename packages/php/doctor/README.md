# nightworksio/lunarlight-doctor

The checks a doctor command runs, and its report: for a person, for a
program and for a CI. It writes the same bytes as the Rust
crate `lunarlight-doctor`, and the shared vectors in `vectors/doctor` hold
both to that. PHP 8.4, `nightworksio/lunarlight-secret` and
`nightworksio/lunarlight-shown`.

```php
use Lunarlight\Doctor\Check;
use Lunarlight\Doctor\ExitCodes;
use Lunarlight\Doctor\Finding;
use Lunarlight\Doctor\Location;
use Lunarlight\Doctor\Report;

$cache = new class ($url) implements Check {
    public function __construct(private \Lunarlight\Secret\SecretText $url) {}

    public function id(): string { return 'cache.url'; }

    public function title(): string { return "The cache's address"; }

    public function run(): Finding
    {
        return Finding::warn(
            'The cache is reached without TLS.',
            'Its password crosses the network in the clear.',
            'Use rediss:// in cache.url.',
        )->at(Location::atLine('config/app.toml', 12))->shown('cache.url', $this->url);
    }
};

$report = Report::run('acme doctor', [$cache]);
echo getenv('GITHUB_ACTIONS') ? $report->github() : $report->text();
exit($report->exitCode(ExitCodes::failures()));
```

- A `Finding` is `ok`, `warn`, `fail` or `skip`. One that warns or
  fails cannot be made without what it means and what to do.
- `Evidence` is what a check saw. A value handed over as a `Secret` or a
  `SecretText` is printed as its redaction, so a report shows
  `redis://cache:[REDACTED:CACHE_PASSWORD]@cache.example` and never the
  password.
- `Report::run` runs the checks one after another. A doctor that finds
  things some other way adds each finding with `push`.
- `text()` is for a person, `json()` follows
  `schemas/doctor-report.schema.json`, and `github()` writes an annotation
  for each check that did not simply hold. Nothing here prints: where the
  output goes is the application's choice.
- `markdown()` is the summary of a CI step, such as the file
  `$GITHUB_STEP_SUMMARY` names: failures first, and never more bytes than a
  step takes (`Report::STEP_SUMMARY`, 1 MiB, or the limit it is given), with
  a last line that says how many checks it left out. Every text in it is
  inert: what Markdown or HTML reads as syntax is written as a character
  reference, so a value adds no markup, HTML, link or mention.
- `sarif()` is a SARIF 2.1.0 log for code scanning, and `codeQuality()` is
  GitLab's Code Quality report. Each finding has the same fingerprint in
  both, made of the doctor's name, the check's id, its file and what it
  found, which stays while lines are added above it. A finding that points
  at no file is placed at the file `unplacedAt` names, since GitHub's code
  scanning and GitLab take none without one. A log kept for an editor names
  the directory its files are in with `rootedAt`.
- A report's text writes every value as `Shown::lines` of
  `nightworksio/lunarlight-shown` writes it: every control character, and
  every character that shows as nothing, is written as its escape. An
  annotation drops the format characters of that package's list instead,
  as a CI's log does.

No check ships with the package: what is worth checking is a project's own.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
