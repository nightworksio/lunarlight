# NOTICE

Lunarlight is licensed under the [Hippocratic License 3.0](LICENSE.md), an
ethical source-available licence stewarded by the Organization for Ethical
Source. `LICENSE.md` at the root of this repository holds the full text and
is the legal document. This file only explains the choice in plain language.

## Source-available, not OSI-approved

The Hippocratic License is a **source-available** licence, not an
[OSI-approved open source licence](https://opensource.org/licenses). The
difference matters, so it is stated here:

- **You can read the code.** The full source is in this repository, for
  anyone to audit, learn from or fork.
- **You can run the code.** Build the crates, the PHP extension and the
  WebAssembly module, and use them in your own projects. There are no fees,
  no telemetry and no callbacks.
- **You can modify the code.** Fix a bug, add a vendor, change a behaviour to
  suit your own setup.
- **You cannot use this code in ways that violate human rights.** The
  Hippocratic License binds licensees to conduct standards drawn from
  international human-rights frameworks. That clause is what keeps it from
  OSI approval: the Open Source Definition forbids any restriction on the
  fields of endeavour a program is used in, and an ethical-use clause is such
  a restriction.

If you need an OSI-approved licence, for corporate procurement, for
relicensing downstream under permissive terms, or to ship Lunarlight inside a
permissively licensed bundle, Lunarlight is not the right dependency for you.

## Why the Hippocratic License 3.0

Lunarlight is the code that holds other projects' secrets, scrubs their logs,
decides which hosts they may call, verifies who is calling them, and reads
their users' bank statements. Code with that job earns trust by being
auditable, so the full source is published. Keeping it closed would have been
the simpler legal choice and the wrong one for what it does.

Code that handles credentials and financial records also has a duty not to
be a tool for harm. The Hippocratic License states that duty in the licence
itself: the code is yours to read, run and modify, but not as an instrument
of human-rights abuse.

## Dependents under another licence

A project that takes a Lunarlight component takes it under the Hippocratic
License 3.0, whatever its own licence is, `MIT OR Apache-2.0` included.
Check that this suits your project before you depend on one.

## The `license` fields

Every Cargo manifest, Composer package and npm package names the licence
as `LicenseRef-Hippocratic-3.0`, the form SPDX gives a licence that its
list has no identifier for: version 2.1 of the Hippocratic License is
registered, and 3.0 waits on an open registration request.

`LICENSE.md` is the text the identifier stands for, and this notice is the
attribution. A project that checks the licences of its dependencies, as
`cargo deny` does, allows the identifier once, and needs no clarification
of its own for each crate.

## Attribution

- **Hippocratic License 3.0**, Organization for Ethical Source.
  Licence text: <https://firstdonoharm.dev/version/3/0/full.txt>
- **Code of Conduct**, Contributor Covenant 3.0.
  <https://www.contributor-covenant.org/version/3/0/>
- **WHATWG HTML Living Standard**: the named character references and the
  quirks-mode document type identifiers in `crates/lunarlight-xml/src/html/`,
  under CC BY 4.0. <https://html.spec.whatwg.org/>
- **Unicode CLDR** and the **MessageFormat working group's test suite**, under the
  Unicode License V3. The text is beside each:
  `crates/lunarlight-messageformat/data/`, `crates/lunarlight-locale/data/` (likely
  subtags and aliases, with its PHP and TS copies) and `vectors/messageformat/conformance/`.
- **AWS C Auth's Signature Version 4 test suite**, Copyright Amazon.com, Inc.
  or its affiliates, under the Apache License 2.0: the cases in
  `vectors/aws/sign/suite/`, with the licence and its notice beside them.
  <https://github.com/awslabs/aws-c-auth>
- **Google's Android key attestation library**, under the Apache License
  2.0: the sample chains of its test resources in
  `vectors/webauthn/android-attest/attestation/google/`, with the licence
  beside them. <https://github.com/google/android-key-attestation>
- **W3C's test vectors of Data Integrity EdDSA Cryptosuites v1.0**,
  Copyright © 2025 World Wide Web Consortium, under the W3C Software and
  Document License: the cases in the `w3c/` directories of
  `vectors/signature/proof/`, with the licence beside them.
  <https://github.com/w3c/vc-di-eddsa>
- **The YAML test suite**, Copyright (c) 2016-2020 Ingy döt Net, under the
  MIT licence: the cases of its data release of 2022-01-17 in
  `vectors/yaml/suite/`, with the licence beside them.
  <https://github.com/yaml/yaml-test-suite>
- **The JSON Schema Test Suite**, Copyright (c) 2012 Julian Berman, under
  the MIT licence: the cases of its commit c03f61e of 2026-12-09 in
  `vectors/schema/suite/`, with the licence beside them.
  <https://github.com/json-schema-org/JSON-Schema-Test-Suite>
- **saphyr-parser** 0.4.1, Copyright (c) 2015 Chen Yuheng and Copyright
  (c) 2023 Ethiraric, under the MIT licence: the scanner and the parser of
  `packages/ts/yaml/` are written after its own, with the licence beside
  them. <https://github.com/saphyr-rs/saphyr>
