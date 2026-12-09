# nightworksio/lunarlight-webpush

A Web Push message as the whole request a push service takes, and the push
service's answer read, as the Rust crate `lunarlight-webpush` writes and
reads them. PHP 8.4 with ext-openssl.

```php
use Lunarlight\Clock\SystemClock;
use Lunarlight\Crypto\Subject;
use Lunarlight\Crypto\VapidKey;
use Lunarlight\Secret\Secret;
use Lunarlight\WebPush\Answer;
use Lunarlight\WebPush\Message;
use Lunarlight\WebPush\Sender;
use Lunarlight\WebPush\Subscription;
use Lunarlight\WebPush\Urgency;

$key = VapidKey::fromBase64Url($public, Secret::named('VAPID_PRIVATE_KEY', $private));
$sender = new Sender(new SystemClock(), $key, Subject::of('mailto:push@example.com'));

$to = Subscription::fromJson($stored); // what the browser's PushSubscription.toJSON() wrote
$request = $sender->request($to, Message::of('{"title":"Hello"}', 3600)->withUrgency(Urgency::High));
// send $request with the client the application has, then:
$answer = Answer::read($response);
if ($answer->isGone()) {
    // drop the subscription: the push service will never take another push for it
}
```

- `Sender::request` writes one `POST` to the subscription's endpoint: the
  payload sealed for the browser in RFC 8291's `aes128gcm` coding with its
  `Content-Encoding`, `TTL`, `Urgency` and, where one is asked, `Topic`
  (RFC 8030), and `Authorization: vapid t=…, k=…` (RFC 8292), whose token
  names the endpoint's origin, is counted from the clock and lasts 12
  hours unless `lasting` says otherwise, up to 24. A message without a
  payload wakes the service worker and carries no body. Nothing is sent:
  the caller's own client sends it, and reads at most 16 KiB of the answer.
- The token is signed with `Ecdsa::signed` and the payload sealed with
  `Push::sealedPush` from `nightworksio/lunarlight-crypto-rustcrypto`,
  under a message key drawn for each push, unless the caller hands in its
  own `sign` or `seal`.
- An endpoint is a URL from a stranger that the application posts to, so
  it is read within 2048 bytes, over `https` only, with a host and no
  login or fragment; a subscription's JSON within 4096 bytes. Which push
  services to post to is the caller's to say, by `Endpoint::host()`.
- `Answer::read` names the answer `created` (any `2xx`), `gone` (`404`,
  `410`), `too_large` (`413`), `rate_limited` (`429`), `unauthorized`
  (`401`, `403`) or `other`, with the `Retry-After` of a rate limit or
  another status, in seconds.
- Each refusal is a `WebPushError` of the kind Rust names: `endpoint`,
  `subscription`, `keys`, `topic`, `ttl`, `too_long`, `lifetime`, `sealing`
  or `signing`, which explains itself as a problem. Neither it nor a dump
  of an endpoint, a subscription, a message or a sender shows the path of
  an endpoint, an `auth` secret, a payload or the private key.

Its runner answers every case of `vectors/webpush/`. An ECDSA signature
is random, so a token's is checked by the key and not compared.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
