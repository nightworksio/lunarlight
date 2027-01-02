# @nightworksio/lunarlight-handoff

**Internal.** This package is a part of the Lunarlight packages that hand
their work to the wasm module, `@nightworksio/lunarlight-redact`, `-openid`,
`-webhook`, `-statement`, `-token`, `-session` and `-webauthn`. It is published
because they depend on it, and it promises nothing to anyone else: its exports
change with them, without notice.

It holds the one copy of what those packages share:

- `handoff(engine, version, exported)` keeps the module a package was given,
  and answers the calls every one of those packages exports: `useWasm`,
  `requireWasm` and `whyNot`.
- `through(module, call, own)`, and `settled(module, call, own)` where the
  module may answer with a promise, are the one way a package calls into a
  module. They turn what it throws into what the package's own code throws for
  the same mistake.
- `opened(holding)` reads an answer that holds credentials, each from beside
  its JSON.
- `instantOf(date)` and `dateOf(instant)` turn a `Date` into the instant the
  module's JSON writes, `{ "milliseconds": n }`, and back.

## Taking a module

`useWasm(given)` takes the module's exports, or a promise of them, and answers
whether the package uses it. A module is used where it exports every function
the package asks for and carries the engine at the package's own version.
Where several calls are under way, the one made last decides, whichever
settles first, and the choice in place stays until it has settled. `whyNot()`
says in words why no module answers, for a log.

`requireWasm(given)`, or `useWasm(given, { required: true })`, takes it the
same way and requires a module from then on: where it is refused it rejects
with a `ModuleRequired`, of the kind `module_required`, and so does every later
`module()` that finds none in use, so the package's own code never answers in
the module's place. The requirement stays while the package is loaded.

## What a module throws

`own` is handed the error's kind, its message and its detail, what else it says
by name, from which the package builds its own error.

A trap of the module, what a panic of it comes to, is a `fault`, as in every
language, and so is a stack that ran out within it: `own` may name it, and it
is a `Fault` otherwise. What the module answered next would come from memory
the panic left half written, so it is asked nothing more: every later call is
a `fault` at once, in every package that was handed the same module, and
`whyNot()` says so.

A module started anew is taken as any other is. The glue keeps one start for
as long as it is loaded, so a new one is a second load of the glue. Without
one, `useWasm(undefined)` puts the package's own code back, unless a module is
required.
