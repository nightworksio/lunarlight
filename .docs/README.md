# Lunarlight's documentation

[README.md](../README.md) is the overview. These pages hold the detail.

## Start here

- [components.md](components.md): every component by layer, which
  language carries each, and how to take one, a few or all of them.
- [languages.md](languages.md): how PHP, TypeScript, WebAssembly, C,
  Python and Go carry the engines, and how the vectors hold them alike.
- [SPEC.md](../SPEC.md): the design, its layers and its rules.
- [layout.md](layout.md): where each crate, binding, package and tool
  lives in the repository.
- [vectors/README.md](../vectors/README.md): the shared test vectors, the
  contract every implementation passes.

## The specification

[SPEC.md](../SPEC.md) holds the whole and links each layer's page:

| Page | What it describes |
|---|---|
| [l0.md](spec/l0.md) | L0, the base |
| [l1.md](spec/l1.md) | L1, the values |
| [l1-formats.md](spec/l1-formats.md) | L1, the formats |
| [l1-crypto.md](spec/l1-crypto.md) | L1, crypto |
| [l2.md](spec/l2.md) | L2, the engines |
| [l2-text.md](spec/l2-text.md) | L2, the engines that read what people write |
| [l2-web.md](spec/l2-web.md) | L2, the engines that read the web |
| [l2-services.md](spec/l2-services.md) | L2, the engines that speak to services |
| [l3.md](spec/l3.md) | L3, the edges |
| [l3-storage.md](spec/l3-storage.md) | L3, the edges that keep data |
| [l4.md](spec/l4.md) | L4, proof |
| [moth.md](spec/moth.md) | Moth, the framework above the kit |
| [moth-hosts.md](spec/moth-hosts.md) | Moth's hosts |

## Decisions

[adr/README.md](adr/README.md) indexes the Architecture Decision Records:
each decision where a reasonable engineer could have chosen otherwise,
with the alternatives and why they lost.

## Guides and notes

- [guides/ci-baseline.md](guides/ci-baseline.md): the CI baseline for a
  project that builds on Lunarlight.
- [guides/release-train.md](guides/release-train.md): the release train,
  which cuts a release from the newest green commit, for Lunarlight and
  for a project that calls the kit.
- [webhook-vendors.md](webhook-vendors.md): how each vendor proves that a
  delivery is its own.
- [nativephp.md](nativephp.md): whether a NativePHP application can load
  `ext-lunarlight`.

## Brand

[brand/](brand) holds the marks, headings and social images of Lunarlight
and Moth, and `brand.py`, which draws them.

## Work in progress

[TODO.md](../TODO.md) says what is built and what is being built, and
[todo/](todo) holds its lists.
