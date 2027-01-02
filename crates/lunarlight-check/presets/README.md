# lunarlight-check presets

The configurations of the tools `lunarlight-check` runs, for a project
that builds on Lunarlight to extend, so its checks read as Lunarlight's
own do.

From 0.1.0 each `check-v<version>` release carries them as two packages
of the same files, `lunarlight-check-presets`, each with its SHA-256
beside it and an attestation of the run that packed it. npm installs the
one from the release's address:

```sh
npm install --save-dev --save-exact \
  https://github.com/nightworksio/lunarlight/releases/download/check-v<version>/lunarlight-check-presets-check-v<version>.tgz
```

The files are then in `node_modules/@nightworksio/lunarlight-check-presets/`.
Composer installs the other through a repository of its own, in the
project's `composer.json`, and puts the files in
`vendor/nightworksio/lunarlight-check-presets/`:

```json
{
  "repositories": [{
    "type": "package",
    "package": {
      "name": "nightworksio/lunarlight-check-presets",
      "version": "<version>",
      "dist": {
        "type": "zip",
        "url": "https://github.com/nightworksio/lunarlight/releases/download/check-v<version>/lunarlight-check-presets-check-v<version>.zip"
      }
    }
  }],
  "require-dev": { "nightworksio/lunarlight-check-presets": "<version>" }
}
```

A project may instead take a file from the commit of Lunarlight it pins,
and keep it in its own tree:

```sh
curl -sSfL --proto '=https' -o .config/lunarlight/gitleaks.toml \
  https://raw.githubusercontent.com/nightworksio/lunarlight/<commit>/crates/lunarlight-check/presets/gitleaks.toml
```

- `gitleaks.toml`: gitleaks' own rules over every commit, and nothing
  allowed. Extend it with `[extend] path =` and the place the project
  keeps it. What the project must allow goes in its own file, each
  `[[allowlists]]` as narrow as its path, rule and value allow, its
  `description` saying why it is no secret.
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

Part of [Lunarlight](../../../README.md). It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
