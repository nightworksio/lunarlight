# nightworksio/lunarlight-doctor

The checks a doctor command runs, and its report: for a person, for a
program and for a GitHub Actions run. It writes the same bytes as the Rust
crate `lunarlight-doctor`, and the shared vectors in `vectors/doctor` hold
both to that. PHP 8.4 and `nightworksio/lunarlight-secret`.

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
- `Shown::value` and `Shown::lines` are the rule a report's text is
  written by, for a tool that prints text it did not write: every control
  character, and every character that shows as nothing, is written as its
  escape.

No check ships with the package: what is worth checking is a project's own.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
