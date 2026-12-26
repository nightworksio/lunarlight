# lunarlight-signin-mailer

Layer 3, edges: the notices of a sign-in sent as mail, each written from
the application's own wording.

`lunarlight-signin` hands what a person is sent to a port, and
`lunarlight-mailer` sends mail over an SMTP server or a provider's API.
Each works without the other, and `Notifier` is the one over the
other: the `Notices` a program hands `Passwords` and `MagicLinks`.

It writes each notice of a password's work from the application's
`Wording`, and sends a sign-in link's mail as it was worded. A program
that signs people in by links alone words nothing, and takes
`Notifier::lettering`.

What was not sent is answered as `Unsent`, which holds nothing. Why is
told by the notice's kind to what `Notifier::telling` names.

With the `problem` feature, which is off by default, a mail that was not
sent explains itself as a `lunarlight_problem::Problem` under the
application's code.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
