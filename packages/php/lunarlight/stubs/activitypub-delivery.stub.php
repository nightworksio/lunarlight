<?php

// The classes ext-lunarlight registers for `activitypub`'s deliveries, as PHP declares them, for an
// analysis and for an editor, under `Lunarlight\ActivityPub\`: what an inbox checks of a delivery,
// and an activity delivered and signed, with what the inbox's answer means. A plain value is a
// `readonly` property, which the extension serves by a getter. It is never loaded: the extension
// defines these classes. The extension's `tests/StubTest.php` holds each class, property and
// method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\ActivityPub {
    use Error;
    use Lunarlight\Clock\Clock;
    use Lunarlight\Crypto\PrivateKey;
    use Lunarlight\Http\Headers;
    use Lunarlight\Http\Request;
    use Lunarlight\Http\Response;
    use Psr\Clock\ClockInterface;
    use SensitiveParameter;
    use TypeError;

    /**
     * An inbox, and what it demands of a delivery: that its signature covers the request's target,
     * its `Host`, its `Date` and a digest where it has a body, and was made within five minutes of
     * now either way, unless it is told otherwise. Each setting answers a new inbox.
     */
    final class Inbox
    {
        /** The most bytes of a `Digest` or a `Content-Digest` header read. */
        public const int MOST_DIGEST = 1024;

        /** The host it serves. */
        public readonly string $host;

        /** The inbox of the server that serves `host`, its name and any port, as a delivery's `Host` names it. */
        public function __construct(string $host)
        {
        }

        /**
         * The same inbox, demanding that a signature covers `covered`, names in any case, in place of
         * `(request-target)`, `host` and `date`, and a digest still where a delivery has a body.
         *
         * @param list<string> $covered
         */
        public function covering(array $covered): Inbox
        {
        }

        /** The same inbox, taking a delivery signed within `milliseconds` of now either way. */
        public function within(int $milliseconds): Inbox
        {
        }

        /**
         * The delivery of `method` to `path`, its path and query, with `headers` and `body` as they
         * were received, signed as the inbox demands at the time `clock` tells, or PHP's own clock,
         * before any key is fetched.
         *
         * @throws ActivityPubError where the signature is missing or cannot be read, names an
         *                          algorithm no actor's key is used with, leaves out a name the inbox
         *                          demands, was signed outside the window, or covers a header the
         *                          delivery lacks; where the `Host` is another host than the inbox's;
         *                          or where it carries no digest of its body, or one that names
         *                          another body or no algorithm that is checked
         * @throws TypeError for a clock of another type
         */
        public function check(
            string $method,
            #[SensitiveParameter]
            string $path,
            #[SensitiveParameter]
            Headers $headers,
            #[SensitiveParameter]
            string $body,
            Clock|ClockInterface|null $clock = null,
        ): Signed {
        }
    }

    /**
     * A delivery that is signed as its inbox demands, whose key is still to be fetched and its
     * signature checked. Its headers and its body are not yet anyone's word, so a dump shows the id
     * of the key it names alone.
     */
    final class Signed
    {
        /** The id of the key it is signed with. */
        public readonly string $keyId;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /**
         * The request for the document of the key it is signed with, saying it is sent by `agent`, as
         * {@see Document::fetch()} makes it.
         *
         * @throws ActivityPubError as {@see Document::fetch()} throws it
         */
        public function fetch(Rules $rules, string $agent): Request
        {
        }

        /**
         * The delivery's sender, where its signature is `owned`'s key's, as aws-lc checks it, and its
         * activity, read within `rules`, names that key's owner as its actor, with its own id, where it
         * has one, on that actor's origin.
         *
         * @throws ActivityPubError of `misnamed` where `owned` is another key than the one the
         *                          signature names, of `algorithm` where it is of a kind no delivery
         *                          is signed with or the signature names another algorithm than the
         *                          key is used with, of `forged` where the signature is not the key's,
         *                          of `impersonated` where the activity names another actor or has
         *                          its id on another origin, and the reasons the activity is not read
         *                          for
         */
        public function verify(Owned $owned, ?Rules $rules = null): Verified
        {
        }
    }

    /**
     * A delivery that passed every check: its sender, its activity, and its name, by which an inbox
     * knows one it has seen.
     */
    final class Verified
    {
        /** The actor that sent it, which holds the key it is signed with. */
        public readonly string $actor;

        /** Its activity. */
        public readonly Activity $activity;

        /**
         * The delivery's name in hexadecimal: a digest of what its sender signed and nothing else, so
         * one delivery has one name however much of what no signature covers is changed. Keep it for
         * twice the inbox's window from when the delivery came, and act on a delivery whose name was
         * not kept yet.
         */
        public readonly string $name;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }
    }

    /** What an inbox's answer to a delivery means, by the name each has in every language. */
    enum OutcomeKind: string
    {
        /** It took the activity: any success. */
        case Delivered = 'delivered';

        /** The inbox is gone for good, `410`: its follower can be let go. */
        case Gone = 'gone';

        /**
         * It could not take the activity now: a timeout, a rate limit or a server's fault. Deliver it
         * again later, after the wait it names.
         */
        case Later = 'later';

        /** It refused the activity, and delivering it again changes nothing. */
        case Refused = 'refused';
    }

    /** What an inbox's answer to a delivery means, read from its status and its headers. */
    final class Outcome
    {
        /** What it means. */
        public readonly OutcomeKind $kind;

        /**
         * How long to wait before delivering it again, in milliseconds, where the inbox is to be tried
         * again later and its `Retry-After` names a wait.
         */
        public readonly ?int $retryAfter;

        /** The status the inbox answered, where it refused the activity. */
        public readonly ?int $status;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }
    }

    /**
     * An activity delivered to an inbox, as a signed request, and the inbox's answer read. The
     * request reaches whatever inbox a follower's document named, so send it through a client that
     * reaches only public addresses, such as `egress`'s.
     */
    final class Outbox
    {
        /** The most bytes of an inbox's answer read: only its status and its headers are used. */
        public const int MOST_ANSWER_BYTES = 65536;

        /** The label a signature of RFC 9421 is written under. */
        public const string LABEL = 'sig1';

        private function __construct()
        {
        }

        /**
         * The request delivering `activity`, an activity's JSON, to `inbox`, saying it is sent by
         * `agent`, still to be signed. An agent that cannot be written as one header is a fault the
         * request names, which no client sends.
         *
         * @throws ActivityPubError of `bad_id` where `inbox` is no id `ids` take, so that nothing is
         *                          delivered to an inbox a follower's document could not have named
         */
        public static function delivery(string $inbox, string $activity, Ids $ids, string $agent): Request
        {
        }

        /**
         * `request` signed by the draft RFC 9421 came of with `key`, whose id is `keyId`, dated the
         * second `clock` tells, or PHP's own clock: with its `Date`, with the `Digest` of its body
         * where it has one, and with its `Signature` over its target, its host, its date, and its
         * digest and its `Content-Type` where it has a body, the signature held as a secret. An RSA
         * key names its algorithm `rsa-sha256`, and any other `hs2019`. It is signed with aws-lc,
         * which draws an ECDSA signature's nonce from the system's source of random bytes.
         *
         * @throws ActivityPubError of `bad_id` where the request's URL names no host, of `algorithm`
         *                          where the key is of a kind no delivery is signed with, and of
         *                          `signature` where `keyId` cannot be written in the header or the
         *                          key cannot sign
         * @throws TypeError for a clock of another type
         */
        public static function sign(
            Request $request,
            string $keyId,
            #[SensitiveParameter]
            PrivateKey $key,
            Clock|ClockInterface|null $clock = null,
        ): Request {
        }

        /**
         * `request` signed by RFC 9421 with `key`, whose id is `key_id`, made at the time `clock`
         * tells, or PHP's own clock: with the `Content-Digest` of its body where it has one, and with
         * its `Signature-Input` and its `Signature` under `LABEL`, over its method and its target
         * URI, and its digest and its `Content-Type` where it has a body, the signature held as a
         * secret. Sign by `sign()` for an inbox that refuses it. It is signed with aws-lc, as
         * `sign()` is.
         *
         * @throws ActivityPubError of `bad_id` where the request's URL names no host, of `algorithm`
         *                          where the key is of a kind no delivery is signed with, and of
         *                          `signature` where `key_id` cannot be written in a field or the key
         *                          cannot sign
         * @throws TypeError for a clock of another type
         */
        public static function signMessage(
            Request $request,
            string $key_id,
            #[SensitiveParameter]
            PrivateKey $key,
            Clock|ClockInterface|null $clock = null,
        ): Request {
        }

        /**
         * What `response`, an inbox's answer to a delivery, means: a success is delivered, `410` gone,
         * a timeout, a rate limit or a server's fault to be tried again, and any other status refused.
         *
         * @throws Error where the crate answers an outcome PHP has no case for, which no build of the
         *               extension's own crate does
         */
        public static function outcome(Response $response): Outcome
        {
        }
    }
}
