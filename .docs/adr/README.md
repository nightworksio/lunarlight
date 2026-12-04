# Architecture Decision Records

An ADR records a decision where a reasonable engineer could have chosen
otherwise. It gives the alternatives and why they lost, so that revisiting
the decision starts from evidence rather than from scratch.
[SPEC.md](../../SPEC.md) says what Lunarlight is, and these say why it is
shaped that way.

## Rules

1. **An ADR is immutable once Accepted.** To change a decision, write a new
   ADR that supersedes the old one, and link the two both ways.
2. **Numbers are permanent and never reused.**
3. **A pull request that implements a decision names it** in its body, so
   the squash commit on `main` carries the link.

## Index

| # | Decision | Status |
|---|----------|--------|
| [0001](0001-independent-components-in-layers.md) | Independent components in layers, each naming only the layers below it | Accepted |
| [0002](0002-ports-return-send-futures.md) | Ports return `Send` futures, with no `async-trait` and a `Dyn` wrapper per port | Accepted |
| [0003](0003-one-answer-in-three-languages.md) | One answer in three languages, held by shared vectors | Accepted |
| [0004](0004-the-hippocratic-license.md) | Lunarlight is source-available under the Hippocratic License 3.0 | Accepted |
