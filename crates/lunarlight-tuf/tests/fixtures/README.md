# Fixtures

Sigstore's own TUF repository, for the tests of this crate. All of it is
public: keys, signatures, and files anybody can fetch. None holds a private
key.

The files are copied unchanged from
[`https://tuf-repo-cdn.sigstore.dev`][served], which serves the repository
[`sigstore/root-signing`][source], Copyright 2021 The Sigstore Authors, under
the Apache License 2.0, which `LICENSE.txt` beside this file holds.

| File | What it is |
|------|------------|
| `11.root.json` | The root of version 11, which lists a key under an id that is not the key's hash |
| `12.root.json` | The root of version 12, the first a client can start from |
| `sigstore.cassette` | What the repository answered on 2026-12-27: the roots after version 12, the timestamp, the snapshot, the targets file, `trusted_root.json`, and the role and the target npm's keys are in |

The cassette holds one header of each answer, its `Content-Type`: the others
say which server answered and when.

[served]: https://tuf-repo-cdn.sigstore.dev
[source]: https://github.com/sigstore/root-signing
