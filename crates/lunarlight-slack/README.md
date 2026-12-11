# lunarlight-slack

Layer 0, base: where Slack's Web API is, and what it means by the error
codes it answers with.

Slack refuses a call with a code, `{"ok": false, "error": "invalid_auth"}`
from a method of its Web API and the bare word from an incoming webhook,
and what the caller does next depends on which code it is: a refused
token is refused again however often it is sent, a rate limit is waited
out, a channel that is gone stays gone. A component that posts a message
and one that asks for a Socket Mode connection read the same codes, and
the two must stop on the same ones: `Refusal::of` reads a code into
what it means, from one list.

```rust
use lunarlight_slack::{Refusal, is_code};

assert_eq!(Refusal::of("token_revoked"), Some(Refusal::Token));
assert_eq!(Refusal::of("ratelimited"), Some(Refusal::RateLimited));
assert_eq!(Refusal::of("Token_Revoked"), None);
assert!(is_code("channel_not_found"));
assert!(!is_code("channel not found"));
```

A code is compared as Slack writes it, lower case and all; one that is
not listed means nothing more than the status it came with. `is_code`
says whether a word is written as Slack writes a code at all, so that a
caller quotes a code in its own error and never whatever else a body
held.

`API` is where the Web API is, the one base that posting a message and
asking for a connection both write a method's address below.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
