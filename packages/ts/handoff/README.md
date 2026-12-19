# @nightworksio/lunarlight-handoff

**Internal.** This package is a part of the Lunarlight packages that hand
their work to the wasm module, `@nightworksio/lunarlight-redact`, `-webhook`,
`-statement`, `-token`, `-session` and `-webauthn`. It is published because they depend on it, and it promises
nothing to anyone else: its exports change with them, without notice.

It holds the one copy of what those packages share:

- `handoff(engine, version, exported)` keeps the module a package was given.
  `use(given)` takes the module's exports, or a promise of them, and answers
  whether the package uses it. A module is used where it exports every
  function the package asks for and carries the engine at the package's own
  version. Where several calls are under way, the one made last decides,
  whichever settles first, and the choice in place stays until it has settled.
  `whyNot()` says in words why the module in question was refused, for a log.
  `require(given)` takes it the same way and requires a module from then on:
  where it is refused it rejects with a `ModuleRequired`, of the kind
  `module_required`, and so does every later `module()` that finds none in
  use, so the package's own code never answers in the module's place. The
  requirement stays while the package is loaded.
- `through(call, own)` and `translated(error, own)` turn what the module
  throws into what the package's own code throws for the same mistake. `own`
  is handed the error's kind, its message and its detail, what else it says
  by name, from which the package builds its own error. A trap of the
  module, what a panic of it comes to, is a `fault`, as in every language:
  `own` may name it, and it is a `Fault` otherwise.
