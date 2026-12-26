# lunarlight-moth-mail

Moth's mail: the notices of an application's sign-in sent as mail, each
written from the application's own wording.

The mailer itself is a component, `lunarlight-mailer`, which a program
takes with no crate of Moth: whom its mail is from, the transports it
leaves through, the mail an application composes, what a notice says and
why a mail was not sent. An application that sends mail and signs nobody
in names it alone, and this crate for one thing.

What is here:

- `Notifier`, the `Sender` of `lunarlight-moth-auth` over a mailer,
  which an application hands `Passwords` and `MagicLinks`. It writes each
  notice of a password's work from the application's `Wording`, and
  sends a sign-in link's mail as it was worded.

A feature crate is a part an application may leave out, builds for both
wasm32 targets, and reaches no runtime. This one is the one that names
another: it implements the port of `lunarlight-moth-auth`, so it stands
a rank above the others in the architecture table, and
`lunarlight-moth-auth` does not return the edge. Its row lists no
outside crate.

With the `problem` feature, on by default as Moth's core has it, a mail
that was not sent explains itself as a `lunarlight_problem::Problem`
under the application's code.

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
source-available under the [Hippocratic License 3.0](../../LICENSE.md), which
is not an open-source licence; [NOTICE.md](../../NOTICE.md) says why.
