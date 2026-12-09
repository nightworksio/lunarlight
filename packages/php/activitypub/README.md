# nightworksio/lunarlight-activitypub

ActivityPub's documents and deliveries read and checked as a stranger's, as in
the Rust crate `lunarlight-activitypub`: actors and their keys, activities, a
delivery's signature and digests, the outbox's signed requests, WebFinger and
NodeInfo. PHP 8.4 with OpenSSL and sodium, and Lunarlight's `bytes`, `clock`,
`crypto`, `crypto-rustcrypto`, `http`, `json` and `secret`.

```php
use Lunarlight\ActivityPub\Actor;
use Lunarlight\ActivityPub\Claimed;
use Lunarlight\ActivityPub\Delivery;
use Lunarlight\ActivityPub\Fetch;
use Lunarlight\ActivityPub\Inbox;
use Lunarlight\ActivityPub\Rules;
use Lunarlight\Clock\SystemClock;

$rules = new Rules();
$signed = new Inbox('social.example')->check(new Delivery('POST', '/inbox', $headers, $body), new SystemClock());
// `send` is the caller's: any HTTP client that reaches only public addresses.
$found = Actor::key(Fetch::answered(send($signed->fetch($rules, 'social.example/1.0'))), $signed->keyId(), $rules);
$owned = $found instanceof Claimed
    ? $found->confirm(Fetch::answered(send($found->fetch($rules, 'social.example/1.0'))), $rules)
    : $found;
$verified = $signed->verify($owned, $rules);
```

Nothing here sends a request: every URL it hands out was named by a stranger,
so what sends it should reach only public addresses. A refusal is an
`ActivityPubError`, whose `kind` is the same word in every language.

- `Inbox::check` reads a delivery's `Signature` and checks its date, what it
  covers, and each `Digest` and `Content-Digest` it carries against its body.
  `Signed::verify` checks the signature with the key of the actor that sent it.
- `Actor`, `Activity` and `Ids` read documents and ids by the `Rules` given:
  how much is read, whether plain HTTP and ports are taken, whether a
  document must name its context, and whether the media type it is answered
  as is read strictly, as by default, or leniently (`MediaReading`).
- `Outbox::delivery` and `Outbox::sign` deliver an activity, signed by a
  `SigningKey` read from PEM or a JWK held in a `Secret`. `Outbox::outcome`
  says what the inbox's answer means: delivered, gone, later or refused.
- `WebFinger`, `Jrd`, `Account` and `Resource` ask about an account and answer
  for one. `NodeInfo` and `Located` find and read what a server says it is.

Where it differs from the Rust crate:

- A host beyond ASCII, or a label in IDNA's ASCII form, is held to the tables
  of UTS 46 only where ext-intl is loaded, as `lunarlight-http` reads one; where
  it is not, such a name is refused and such a label taken where its Punycode
  decodes.

The answers are those of `vectors/activitypub/`, which every implementation
passes.
