# lunarlight-check

The quality baseline a project that builds on Lunarlight runs in its CI,
as one command: `lunarlight-check smoke`.

It runs the checks of the kit's smoke tier, the ones Lunarlight's own
gate runs before anything is built: the spelling (typos), the
repository's workflows (actionlint and zizmor) and scripts (shellcheck
over every script git tracks), and the project's own fast commands, each
whatever the one before it found. A tool the manifest of pins names is
held to the version pinned there first, so what runs is what was read.
The manifest is the kit's `.github/tools.json`, the one its install
script installs from, and a pin in it with no SHA-256 is refused.

What it found is one `lunarlight-doctor` report: lines on the standard
output, annotations where the job runs on GitHub Actions or a CI that
sets its variables, the Markdown of the step's summary where the job's CI
names a file for one, as `lunarlight-ci` reads the job, and a SARIF log
for code scanning where `--sarif` names a file. It exits 1 where a check
failed and 0 where none did, and 2 where it could not look, or could not
write what it found: an argument it cannot read, a manifest it cannot
read, or a summary or log it cannot write.

```text
lunarlight-check smoke [--manifest <file>] [--sarif <file>] [--no-typos] [--no-workflows] [-- <command>...]
```

It is a program above every layer of components, and names `ci` and
`doctor`. Reaching the host is its purpose: it reads its arguments, its
environment and the manifest, starts the tools, and writes the summary
and the log. The smoke tier is the one it runs; the kit's reusable
workflows run the others.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
