<?php

// The classes ext-lunarlight registers for `webpush`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\WebPush\`. A plain value is a `readonly` property, which the extension
// serves by a getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\WebPush {
    use InvalidArgumentException;
    use Lunarlight\Clock\Clock;
    use Lunarlight\Crypto\Failure;
    use Lunarlight\Crypto\Reason as KeyReason;
    use Lunarlight\Crypto\Subject;
    use Lunarlight\Crypto\Subscription as Keys;
    use Lunarlight\Crypto\VapidKey;
    use Lunarlight\Http\Request;
    use Lunarlight\Http\Response;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use Lunarlight\Secret\Secret;
    use Psr\Clock\ClockInterface;
    use Random\Randomizer;
    use SensitiveParameter;
    use TypeError;

    /** Why a request to a push service was not written, by the name each has in every language. */
    enum Reason: string
    {
        /**
         * The endpoint is not an `https` URL with a host, without a login or a fragment, of at most
         * {@see Endpoint::MOST_BYTES} printable ASCII characters, or its origin is longer than a
         * token names.
         */
        case Endpoint = 'endpoint';

        /** The endpoint is at no push service browsers subscribe through. */
        case Service = 'service';

        /**
         * The subscription's JSON is longer than {@see Subscription::MOST_BYTES}, is not an object,
         * or lacks its `endpoint` or one of its `keys` as text.
         */
        case Subscription = 'subscription';

        /** The browser's `p256dh` or `auth` cannot be read, as `$keyReason` says. */
        case Keys = 'keys';

        /** A topic is not 1 to {@see Topic::MOST_CHARS} characters of base64url's alphabet. */
        case Topic = 'topic';

        /** The time to keep the message is below zero or longer than {@see Message::MOST_TTL} seconds. */
        case Ttl = 'ttl';

        /**
         * The payload and its padding are longer than a push message holds, or the padding is below
         * zero.
         */
        case TooLong = 'too_long';

        /** The VAPID token is asked to last less than a second or longer than a day. */
        case Lifetime = 'lifetime';

        /**
         * The payload could not be sealed for the browser, as `$failure` says: its key is not a point
         * on the curve, or no random bytes were drawn.
         */
        case Sealing = 'sealing';

        /** The VAPID key could not sign, as `$failure` says: its public half is not its own. */
        case Signing = 'signing';
    }

    /**
     * How soon a message is to reach a browser on a device that saves its battery (RFC 8030, section
     * 5.3), by the name its header writes.
     */
    enum Urgency: string
    {
        /** Only on power and Wi-Fi: an advertisement. */
        case VeryLow = 'very-low';

        /** On power or Wi-Fi: news of a topic. */
        case Low = 'low';

        /** On neither: a chat or a calendar message. A message that names no urgency is this one. */
        case Normal = 'normal';

        /** Even on a low battery: a call, or an alert that cannot wait. */
        case High = 'high';
    }

    /** What a push service's answer says of a push, by the name each has in every language. */
    enum AnswerKind: string
    {
        /** The push service took the message: any `2xx`. */
        case Created = 'created';

        /** The subscription is no more, `404` or `410`, and is to be dropped. */
        case Gone = 'gone';

        /** The message is larger than the push service takes, `413`. */
        case TooLarge = 'too_large';

        /**
         * The push service asks the sender to slow down, `429` or a `403` that asks for a wait or says
         * no push is left.
         */
        case RateLimited = 'rate_limited';

        /** The push service refused the VAPID authorization, `401` or any other `403`. */
        case Unauthorized = 'unauthorized';

        /** Any other status. */
        case Other = 'other';
    }

    /**
     * A push service that browsers subscribe through, by the name each has in every language: each
     * maker of a browser runs its own, and an endpoint at any other host was not handed out by a
     * browser's.
     */
    enum PushService: string
    {
        /** Firebase Cloud Messaging, which Chrome and the browsers built on Chromium subscribe through. */
        case Fcm = 'fcm';

        /** Mozilla's autopush, which Firefox subscribes through. */
        case Mozilla = 'mozilla';

        /** The Windows Push Notification Services, which Edge subscribes through. */
        case Windows = 'windows';

        /** Apple's push service, which Safari subscribes through. */
        case Apple = 'apple';
    }

    /**
     * Why a request to a push service was not written. It holds no part of a subscription, a payload
     * or a key. Where the source of random bytes threw, what it threw is the throwable before it.
     */
    final class WebPushError extends InvalidArgumentException implements Explain, Refusal
    {
        /** What was wrong. */
        public readonly Reason $reason;

        /** Why the browser's key could not be read, where that is what was wrong. */
        public readonly ?KeyReason $keyReason;

        /** Why the sealer or the signer refused, where that is what was wrong. */
        public readonly ?Failure $failure;

        private function __construct()
        {
        }

        /** What was wrong. */
        public function reason(): Reason
        {
        }

        /** What was wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /** This error, explained, as the problem `code`. */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /**
     * The URL a push service gave a browser for one subscription, which the application posts each
     * push to. Anyone who holds it can push to that browser, so it leaves through `expose()` alone,
     * and a dump shows its origin and its host.
     */
    final class Endpoint
    {
        /** The most bytes of an endpoint. */
        public const int MOST_BYTES = 2048;

        /**
         * The push service's origin, which a VAPID token names: the scheme and the host in lower case,
         * and the port where it is not 443.
         */
        public readonly string $origin;

        /** The push service's host, in lower case, for the application that posts to the services it knows alone. */
        public readonly string $host;

        /**
         * The push service it is at, by its host, at the port of `https`, or `null` where it is at none
         * that is known.
         */
        public readonly ?PushService $service;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /**
         * The endpoint `text`, as a browser's `PushSubscription` writes it.
         *
         * @throws WebPushError of `endpoint` where it is longer than {@see Endpoint::MOST_BYTES}, or is
         *                      not an `https` URL with a host, without a login or a fragment, of
         *                      printable ASCII
         */
        public static function of(#[SensitiveParameter] string $text): self
        {
        }

        /** The endpoint as it was given, to store or to send to. */
        public function expose(): string
        {
        }
    }

    /**
     * One browser's push subscription: the endpoint its push service gave it, and its keys, the
     * `p256dh` point a push is sealed for and the `auth` secret mixed into the seal. Both are reached
     * through a method, and a dump shows neither.
     */
    final class Subscription
    {
        /** The most bytes of a subscription's JSON. */
        public const int MOST_BYTES = 4096;

        /** The subscription of `endpoint` and `keys`. */
        public function __construct(Endpoint $endpoint, Keys $keys)
        {
        }

        /**
         * The subscription of the three values a browser's `PushSubscription` hands out: the
         * endpoint, and the keys `p256dh` and `auth` in base64url, each read without its padding where
         * it was written with it.
         *
         * @throws WebPushError of `endpoint` where the endpoint is not one, and then of `keys` where
         *                      `p256dh` is not an uncompressed point or `auth` not 16 bytes
         */
        public static function fromBase64url(
            #[SensitiveParameter]
            string $endpoint,
            #[SensitiveParameter]
            string $p256dh,
            #[SensitiveParameter]
            Secret $auth,
        ): self {
        }

        /**
         * The subscription a browser's `PushSubscription.toJSON()` writes: an object whose `endpoint`
         * is the endpoint and whose `keys` hold `p256dh` and `auth`. Every other member is passed
         * over, and the secret is held under the name `auth`.
         *
         * @throws WebPushError of `subscription` where the JSON is longer than
         *                      {@see Subscription::MOST_BYTES}, is not an object, or has no
         *                      `endpoint`, `keys.p256dh` or `keys.auth` as text, and then those of
         *                      `fromBase64url()`
         */
        public static function fromJson(#[SensitiveParameter] string $json): self
        {
        }

        /**
         * The same subscription, where its endpoint is at a push service browsers subscribe through, as
         * {@see Endpoint::$service} says. An endpoint comes from a stranger, and the application posts to
         * it for as long as the subscription lives, so one at any other host is refused before it is
         * stored.
         *
         * @throws WebPushError of `service` where the endpoint is at no push service that is known
         */
        public function known(): self
        {
        }

        /** Where the browser takes its pushes. */
        public function endpoint(): Endpoint
        {
        }

        /** The keys a push to it is sealed for. */
        public function keys(): Keys
        {
        }
    }

    /**
     * The name of a message that a newer message under the same name replaces while the first still
     * waits at the push service (RFC 8030, section 5.4). It travels neither sealed nor signed, so it
     * names a kind of message and not what the message says.
     */
    final class Topic
    {
        /** The most characters of a topic. */
        public const int MOST_CHARS = 32;

        /** The topic as it was given. */
        public readonly string $text;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /**
         * The topic `text`.
         *
         * @throws WebPushError of `topic` where it is empty, longer than {@see Topic::MOST_CHARS}, or
         *                      holds a character that is not a letter, a digit, `-` or `_`
         */
        public static function of(string $text): self
        {
        }
    }

    /**
     * One message to push: a payload, or none to wake the service worker alone, and how the push
     * service is asked to hold it. The payload may say anything, so it is reached through
     * `payload()` alone, and a dump shows how it is held and not what it says. Each setting answers a
     * new message.
     */
    final class Message
    {
        /** The most seconds a push service is asked to keep a message. */
        public const int MOST_TTL = 2147483648;

        /** How many seconds the push service is asked to keep it. */
        public readonly int $ttl;

        /** Its urgency. */
        public readonly Urgency $urgency;

        /** Its topic, where it has one. */
        public readonly ?Topic $topic;

        /** How many zero bytes pad its payload. */
        public readonly int $padding;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /**
         * A message of `payload`, which the push service keeps for `ttl` seconds while the browser is
         * away, of normal urgency, under no topic and not padded. A time that is no time to keep it is
         * refused when its request is written.
         */
        public static function of(#[SensitiveParameter] string $payload, int $ttl): self
        {
        }

        /**
         * A message with no payload, kept for `ttl` seconds, which wakes the service worker alone:
         * nothing it says passes through the push service, and nothing is sealed.
         */
        public static function wake(int $ttl): self
        {
        }

        /** The same message, of `urgency`. */
        public function withUrgency(Urgency $urgency): self
        {
        }

        /** The same message, under `topic`, so that it replaces one under the same topic that still waits. */
        public function withTopic(Topic $topic): self
        {
        }

        /**
         * The same message, its payload followed by `bytes` zero bytes inside the seal, so that its
         * length says less of what it holds. A message with no payload is not padded, and padding
         * below zero is refused when a request with a payload is written.
         */
        public function padded(int $bytes): self
        {
        }

        /** The payload, where there is one. */
        public function payload(): ?string
        {
        }
    }

    /**
     * What sends pushes for one application server: its VAPID key, its contact, and how long each
     * token lasts. It holds the private key, so the key is reached through `key()` alone, and a dump
     * shows how long a token lasts.
     */
    final class Sender
    {
        /** The most bytes of a push service's answer that a request reads. */
        public const int MOST_ANSWER_BYTES = 16384;

        /** How many seconds each token lasts. */
        public readonly int $lifetime;

        /**
         * A sender that signs with `key` and names `subject` as who to contact, each token lasting
         * {@see \Lunarlight\Crypto\Vapid::LIFETIME} seconds.
         */
        public function __construct(#[SensitiveParameter] VapidKey $key, Subject $subject)
        {
        }

        /**
         * The same sender, its tokens lasting `seconds`: from a second to
         * {@see \Lunarlight\Crypto\Vapid::MOST_LIFETIME}, which a request is held to when it is
         * written.
         */
        public function lasting(int $seconds): self
        {
        }

        /** The key it signs with, whose public half a browser subscribes with. */
        public function key(): VapidKey
        {
        }

        /**
         * The request that pushes `message` to `to`, which the caller's own client sends: a `POST` to
         * the endpoint, all of it but its origin held as a secret, with `TTL`, `Urgency`, `Topic`
         * where the message has one, and with a payload `Content-Encoding: aes128gcm`,
         * `Content-Type: application/octet-stream` and the payload sealed for the browser as its
         * body, then the VAPID `Authorization`. It reads at most {@see Sender::MOST_ANSWER_BYTES} of
         * the answer.
         *
         * What is asked is checked before anything is sealed or signed. The payload is sealed under a
         * key pair drawn from `random`, or from `random_bytes()` where it is left out, then the token
         * is signed, made at the second `clock` tells, or PHP's own clock.
         *
         * @throws WebPushError of `ttl`, `too_long`, `lifetime`, `endpoint` for an origin longer than
         *                      a token names, `sealing` and `signing`
         * @throws TypeError for a randomizer or a clock of another type
         */
        public function request(
            Subscription $to,
            Message $message,
            ?Randomizer $random = null,
            Clock|ClockInterface|null $clock = null,
        ): Request {
        }
    }

    /**
     * A push service's answer to a push, read from its status and headers (RFC 8030, RFC 8292). A
     * push service says why it refused in a body of its own making, so the body is not read.
     */
    final class Answer
    {
        /** What it says. */
        public readonly AnswerKind $kind;

        /** The status it was answered with. */
        public readonly int $status;

        /**
         * How long the push service asked to be left alone, in milliseconds, where it is rate limited
         * or answered another status and said.
         */
        public readonly ?int $retryAfter;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /** The answer `response` is. */
        public static function read(Response $response): self
        {
        }

        /** Whether the subscription is to be dropped: the push service said it is gone. */
        public function isGone(): bool
        {
        }
    }
}
