# lunarlight-check presets

The configurations of the tools `lunarlight-check` runs, for a project
that builds on Lunarlight to extend, so its checks read as Lunarlight's
own do. The same files are the npm package
`@nightworksio/lunarlight-check-presets`, at the version of every
Lunarlight package.

Composer installs no package from a directory of a repository, so a PHP
project takes a file from the commit of Lunarlight it pins, and keeps it
in its own tree:

```sh
curl -sSfL --proto '=https' -o .config/lunarlight/gitleaks.toml \
  https://raw.githubusercontent.com/nightworksio/lunarlight/<commit>/crates/lunarlight-check/presets/gitleaks.toml
```

- `gitleaks.toml`: gitleaks' own rules over every commit, and nothing
  allowed. Extend it with `[extend] path =` and the file's place in
  `node_modules/`, or where a PHP project keeps it. What the project
  must allow goes in its
  own file, each `[[allowlists]]` as narrow as its path, rule and value
  allow, its `description` saying why it is no secret.
- `nextest.toml`: the `ci` and `mutants` profiles the kit's tiers ask
  for. Copy the ones the project runs into its `.config/nextest.toml`,
  since nextest reads one file.
- `renovate.json`: every action pinned by its commit, in
  `.forgejo/workflows/` as in `.github/workflows/`, the lockfiles kept
  fresh, and `LUNARLIGHT_CHECK_VERSION` in a Forgejo or GitLab wrapper
  raised with each `check-v` release. Extend it with
  `github>nightworksio/lunarlight//crates/lunarlight-check/presets/renovate`.
  The pull request asks for the archive's SHA-256 beside the version,
  and fails until it is pinned.

## Lunarlight

Part of [Lunarlight](../../../README.md). It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
