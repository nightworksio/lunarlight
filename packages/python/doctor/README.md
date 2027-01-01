# lunarlight-doctor

A doctor's report, from what its checks found: for a person, for a program
and for a CI, with the engine of the Rust crate `lunarlight-doctor`, reached
through `lunarlight-native`.

```python
from lunarlight.doctor import Check, Evidence, Location, Report, Status
from lunarlight.secret import Secret, SecretText

url = SecretText(["redis://cache:", Secret.named("CACHE_PASSWORD", password), "@cache.example"])
report = Report(
    "acme doctor",
    [
        Check(
            "cache.url",
            "The cache's address",
            Status.WARN,
            "The cache is reached without TLS.",
            "Its password crosses the network in the clear.",
            "Use rediss:// in cache.url.",
            Location("config/app.toml", 12),
            [Evidence("cache.url", url)],
        )
    ],
)
print(report.text())  # the password is written as [REDACTED:CACHE_PASSWORD]
sys.exit(report.exit_code())
```

A `Check` says how it came out, `OK`, `WARN`, `FAIL` or `SKIP`, and what it
found. One that warns or fails says what that means and what to do, or all
three in its `what`, where it is written as sentences.

Its `said` is the JSON text of the messages its sentences are said by, each
an `id` and its `arguments` under `title`, `what`, `means` or `todo`, which
the JSON of the report writes for a reader that has their catalog.

`Evidence` is what a check saw. No rendering shows a secret's value: it is
written as its redaction, and a value that is a credential and nothing else
is `null` in the JSON.

| Rendering | For |
|---|---|
| `text()` | a person |
| `json()` | a program, in the format of `schemas/doctor-report.schema.json` |
| `github()` | the log of a GitHub Actions run |
| `markdown()` | the summary of a CI step, within `STEP_SUMMARY` bytes |
| `sarif()` | code scanning, as SARIF 2.1.0 |
| `code_quality()` | GitLab's Code Quality |
| `annotations()` | a program that annotates a forge's check run |

The last three point at files. `unplaced` names the file a finding with none
is put at, and `root` the directory a SARIF log's files are written from.

`exit_code` takes `FAILURES`, 1 on a failure and 0 on a warning, unless it is
handed `GRADED`, 1 on a warning and 2 on a failure, or `ExitCodes` of your
own.

`extension` is the JSON text of an object of your own, which the JSON and the
SARIF carry as you wrote it.

A file's name that is no UTF-8 is written with `U+FFFD` for what cannot be
read, so a report that names one is still written.

Every answer is the engine's, the answer of the Rust crate and the TypeScript
package to the cases of `vectors/doctor/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
