<?php

// The classes ext-lunarlight registers for `activitypub`, as PHP declares them, for an analysis and
// for an editor, under `Lunarlight\ActivityPub\`: what a document is read with, why one is refused,
// and the documents themselves. An inbox and an outbox are in `activitypub-delivery.stub.php`,
// WebFinger in `activitypub-webfinger.stub.php` and NodeInfo in `activitypub-nodeinfo.stub.php`. A
// plain value is a `readonly` property, which the extension serves by a getter. It is never loaded:
// the extension defines these classes. The extension's `tests/StubTest.php` holds each class,
// property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\ActivityPub {
    use InvalidArgumentException;
    use Lunarlight\Crypto\PublicKey;
    use Lunarlight\Http\MediaReading;
    use Lunarlight\Http\Request;
    use Lunarlight\Http\Response;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use ValueError;

    /** Why a document, a delivery or an answer was refused, by the name each has in every language. */
    enum Reason: string
    {
        /**
         * A document is longer than is read, or a server's answer longer than its request reads, as
         * `$most` says.
         */
        case TooLarge = 'too_large';

        /** A document nests deeper than is read. */
        case TooDeep = 'too_deep';

        /** A document is not JSON, or not UTF-8. */
        case NotJson = 'not_json';

        /** An object of a document has a key more than once, which two readers could each read as another. */
        case Repeated = 'repeated';

        /** A document is not a JSON object. */
        case NotObject = 'not_object';

        /** A document does not name the Activity Streams context. */
        case Context = 'context';

        /** A member that is read is missing. */
        case Missing = 'missing';

        /** A member that is read is not of the type it must be. */
        case Shape = 'shape';

        /** An id, an inbox or a URL is not one the {@see Ids} take. */
        case BadId = 'bad_id';

        /**
         * A document is not the one it was fetched as, or names another actor as a key's owner than
         * the one it is.
         */
        case Misnamed = 'misnamed';

        /** A document that must be an actor's is of another type. */
        case NotActor = 'not_actor';

        /** A document lists no key under the id asked for, or with no PEM. */
        case NoKey = 'no_key';

        /** A key's PEM is not a public key that is read. */
        case BadKey = 'bad_key';

        /** The actor a key names as its owner does not list the key. */
        case Unconfirmed = 'unconfirmed';

        /** An actor names no inbox on its own origin. */
        case NoInbox = 'no_inbox';

        /** A server answered a document as another media type than ActivityPub's. */
        case NotActivityJson = 'not_activity_json';

        /** A server answered with a status that is not a success, as `$status` says. */
        case Status = 'status';

        /** A delivery's `Host` is not the host the inbox serves. */
        case Misdirected = 'misdirected';

        /**
         * A delivery's signature names an algorithm no actor's key is used with, or a key is of a kind
         * no delivery is signed with.
         */
        case Algorithm = 'algorithm';

        /** A delivery's digest names another body. */
        case DigestMismatch = 'digest_mismatch';

        /** A delivery's digest names no algorithm that is checked. */
        case DigestUnknown = 'digest_unknown';

        /** A delivery's digest is longer than {@see Inbox::MOST_DIGEST} bytes. */
        case DigestTooLong = 'digest_too_long';

        /** A delivery's digest cannot be read. */
        case DigestMalformed = 'digest_malformed';

        /** A delivery's signature is not the key's. */
        case Forged = 'forged';

        /** A delivery's signature names no key, so no key can be fetched to check it. */
        case Keyless = 'keyless';

        /**
         * An activity names another actor than the owner of the key that signed it, or has its own id
         * on another origin than that actor.
         */
        case Impersonated = 'impersonated';

        /**
         * A delivery's signature is refused by RFC 9421 or the draft it is written by, or could not
         * be made or checked, as `kind()` names it.
         */
        case Signature = 'signature';

        /** A WebFinger resource is neither an account nor a URL that is read. */
        case BadResource = 'bad_resource';

        /** A WebFinger answer names no ActivityPub actor. */
        case NoActor = 'no_actor';

        /** A NodeInfo discovery document lists no schema that is read. */
        case NoSchema = 'no_schema';
    }

    /** Whether a document must name the Activity Streams context, by the name each has in every language. */
    enum Context: string
    {
        /** A document that names no Activity Streams context is refused. */
        case Required = 'required';

        /** A document that names no context is read as Activity Streams, as some servers write theirs. */
        case Assumed = 'assumed';
    }

    /**
     * Why a document, a delivery or an answer was refused: its reason, with the status a server
     * answered or the most bytes of an answer read, where either is the reason. It holds no part of
     * a document, a key, a signature or a header.
     */
    final class ActivityPubError extends InvalidArgumentException implements Explain, Refusal
    {
        /** What went wrong. */
        public readonly Reason $reason;

        /** The status the server answered, where that is the reason. */
        public readonly ?int $status;

        /** The most bytes of a server's answer that were read, where it was longer: the limit that held. */
        public readonly ?int $most;

        private function __construct()
        {
        }

        /** What went wrong. */
        public function reason(): Reason
        {
        }

        /**
         * What went wrong, in `snake_case`, the same in every language: the name of the reason, and
         * for a signature that is refused, the kind its own refusal names, such as `stale`,
         * `uncovered` or `unsigned`.
         */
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
     * What an id may be: an `https` URL on a host name with no port, unless it is taken over plain
     * HTTP or with a port, as a server under test is. An id is taken only as the URL parser writes
     * it, so ids are compared as they are written. Each setting answers new ids.
     */
    final class Ids
    {
        /** Whether an id over plain HTTP is taken. */
        public readonly bool $http;

        /** Whether an id with a port is taken. */
        public readonly bool $ports;

        /** Ids over `https`, on a host name with no port. */
        public function __construct()
        {
        }

        /** The same ids, taken over plain HTTP too. */
        public function withHttp(): Ids
        {
        }

        /** The same ids, taken with a port too. */
        public function withPorts(): Ids
        {
        }

        /** The origin of `id`, its scheme, host and any port, where it is an id these take. */
        public function origin(string $id): ?string
        {
        }

        /** Whether `one` and `other` are ids these take, on the same origin. */
        public function sameOrigin(string $one, string $other): bool
        {
        }
    }

    /** How much of a document is read: how many bytes, and how deep. One past a limit is refused whole. */
    final class Limits
    {
        /** The most bytes of a document that are read unless the limits say otherwise: 256 KiB. */
        public const int MOST_BYTES = 262144;

        /** How deep a document is read unless the limits say otherwise. */
        public const int MOST_DEPTH = 32;

        /** The reader's own limits, each its `MOST_` constant. */
        public function __construct()
        {
        }

        /** @throws ValueError where `bytes` is below 0 */
        public function bytes(int $bytes): Limits
        {
        }

        /** @throws ValueError where `depth` is below 0 */
        public function depth(int $depth): Limits
        {
        }

        public function mostBytes(): int
        {
        }

        public function mostDepth(): int
        {
        }
    }

    /**
     * What a document is read with: the ids it may name, the limits it is read within, whether it
     * must name the Activity Streams context, and how strictly the media type a server answers it
     * as is read.
     */
    final class Rules
    {
        /** The ids a document may name. */
        public readonly Ids $ids;

        /** How much of a document is read. */
        public readonly Limits $limits;

        /** Whether a document must name the Activity Streams context. */
        public readonly Context $context;

        /** How strictly the media type a server answers a document as is read. */
        public readonly MediaReading $media;

        /**
         * The rules of `ids`, `https` alone where they are left out, `limits`, the reader's own where
         * they are left out, `context`, and `media`.
         */
        public function __construct(
            ?Ids $ids = null,
            ?Limits $limits = null,
            Context $context = Context::Required,
            MediaReading $media = MediaReading::Strict,
        ) {
        }
    }

    /** The media types and the names ActivityPub's documents are served and written with. */
    final class Media
    {
        /** The media type an activity is sent as and a document is served and asked for as. */
        public const string ACTIVITY_JSON = 'application/activity+json';

        /** The other media type a document is served as: JSON-LD under the Activity Streams profile. */
        public const string LD_JSON = 'application/ld+json; profile="https://www.w3.org/ns/activitystreams"';

        /** The media type a WebFinger answer is served as (RFC 7033). */
        public const string JRD_JSON = 'application/jrd+json';

        /** The Activity Streams context, which a document names as its `@context`, alone or among others. */
        public const string STREAMS = 'https://www.w3.org/ns/activitystreams';

        /** The same context written over plain HTTP, which some servers write. */
        public const string STREAMS_HTTP = 'http://www.w3.org/ns/activitystreams';

        /** Everyone, as an activity addresses them. */
        public const string PUBLIC = 'https://www.w3.org/ns/activitystreams#Public';

        private function __construct()
        {
        }

        /**
         * Whether a document answered with the `Content-Type` `contentType` is an ActivityPub
         * document: `application/activity+json` with any parameters, or `application/ld+json` with a
         * `profile` that names the Activity Streams context among its URIs, read as `reading` says. A
         * field that is none is no document.
         */
        public static function isActivityJson(
            ?string $contentType = null,
            MediaReading $reading = MediaReading::Strict,
        ): bool {
        }
    }

    /**
     * A document fetched by its id, and the server's answer read. The request reaches whatever host
     * the id names, which a stranger chose, so send it through a client that reaches only public
     * addresses, such as `egress`'s.
     */
    final class Document
    {
        private function __construct()
        {
        }

        /** The document `id` is in: the id without its fragment, as a key's id names its actor's document. */
        public static function of(string $id): string
        {
        }

        /**
         * The request for the document `id` names: a `GET` of the id without its fragment, asking for
         * ActivityPub JSON, saying it is sent by `agent`, and reading no more of the answer than
         * `rules` read of a document. An agent that cannot be written as one header is a fault the
         * request names, which no client sends.
         *
         * @throws ActivityPubError of `bad_id` where `id` is no id the rules take
         */
        public static function fetch(string $id, Rules $rules, string $agent): Request
        {
        }

        /**
         * The body of `response`, the answer to a fetch, where it is a document, its `Content-Type`
         * read as `rules` say.
         *
         * @throws ActivityPubError of `status` where the server did not answer with a success, of
         *                          `not_activity_json` where it answered another media type, and of
         *                          `too_large` where the body was longer than was read
         */
        public static function answered(Response $response, ?Rules $rules = null): string
        {
        }
    }

    /** A key an actor lists, as its document writes it. It is published, so it is shown. */
    final class ActorKey
    {
        /** Its id. */
        public readonly string $id;

        /** The owner it names, where it names one. */
        public readonly ?string $owner;

        /** Its PEM, as the document writes it. */
        public readonly string $pem;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /** @throws ActivityPubError of `bad_key` where the PEM is no public key that is read */
        public function publicKey(): PublicKey
        {
        }
    }

    /** An actor, as its own document describes it. Its document is published, so what is read of it is shown. */
    final class Actor
    {
        /** Its id. */
        public readonly string $id;

        /** Its type, one of {@see Actor::types()}. */
        public readonly string $kind;

        /** The name it is known by on its server, where it gives one. */
        public readonly ?string $preferredUsername;

        /** The name it shows, where it gives one. */
        public readonly ?string $name;

        /** Its inbox, on its own origin. */
        public readonly string $inbox;

        /** The inbox its server shares among its actors, on the actor's origin, where it names one. */
        public readonly ?string $sharedInbox;

        /** Its outbox, where it names one. */
        public readonly ?string $outbox;

        /** The collection of its followers, where it names one. */
        public readonly ?string $followers;

        /** The collection of those it follows, where it names one. */
        public readonly ?string $following;

        /**
         * The keys it lists, in the order it lists them.
         *
         * @var list<ActorKey>
         */
        public readonly array $keys;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /**
         * The types Activity Streams gives an actor.
         *
         * @return list<string>
         */
        public static function types(): array
        {
        }

        /**
         * The actor whose document `body` is, fetched from `id`, read within `rules`. Its inbox is
         * taken only on the actor's own origin, and its shared inbox where it is on that origin too; a
         * key it lists without an id or a PEM is passed over.
         *
         * @throws ActivityPubError where the document cannot be read, is not the one fetched or not an
         *                          actor's, names no inbox of its own origin, or a member read is not
         *                          of its type
         */
        public static function read(string $body, string $id, ?Rules $rules = null): self
        {
        }

        /** Where an activity for it is delivered: its shared inbox where it names one, and its own inbox otherwise. */
        public function delivered(): string
        {
        }
    }

    /**
     * A key held by an actor whose document lists it: read from the actor's own document, confirmed
     * by it, or kept by the caller from an earlier delivery. The key is published, so it is shown.
     */
    final class Owned
    {
        /** The key's id. */
        public readonly string $keyId;

        /** The actor that holds it. */
        public readonly string $actor;

        /** The key. */
        public readonly PublicKey $key;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /**
         * The key `key`, whose id is `keyId`, held by `actor`, as the caller kept it from an earlier
         * delivery and vouches for it: no document is read. A delivery that does not hold under it is
         * checked with the key fetched again before it is refused.
         *
         * @throws ActivityPubError of `bad_id` where the key's id is no id `rules` take, and of
         *                          `misnamed` where the actor is not on the key's origin
         */
        public static function kept(string $keyId, string $actor, PublicKey $key, ?Rules $rules = null): self
        {
        }

        /** Whether the caller kept it from an earlier delivery, rather than a document said so now. */
        public function isKept(): bool
        {
        }
    }

    /** A key whose document names another actor as its owner, whose own document must list it. */
    final class Claimed
    {
        /** The key's id. */
        public readonly string $keyId;

        /** The actor it names as its owner. */
        public readonly string $owner;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /**
         * The request for the owner's document, saying it is sent by `agent`, as
         * {@see Document::fetch()} makes it.
         *
         * @throws ActivityPubError as {@see Document::fetch()} throws it
         */
        public function fetch(Rules $rules, string $agent): Request
        {
        }

        /**
         * The key as its owner's, where `body`, the owner's document read within `rules`, lists it.
         *
         * @throws ActivityPubError where the document cannot be read, is not the owner's or not an
         *                          actor's, or does not list the key
         */
        public function confirm(string $body, ?Rules $rules = null): Owned
        {
        }
    }

    /** What reads the document a signature's key id names. */
    final class Key
    {
        private function __construct()
        {
        }

        /**
         * What `body`, the document `keyId` names, read within `rules`, says of that key: an
         * {@see Owned} where the document is the actor's that holds it, and a {@see Claimed} where it
         * is the key's own and names its owner, whose document must list it.
         *
         * @throws ActivityPubError where the document cannot be read, the key's id is no id `rules`
         *                          take, the document is not the one it names, it lists no such key,
         *                          or the key is no public key that is read
         */
        public static function read(string $body, string $keyId, ?Rules $rules = null): Owned|Claimed
        {
        }
    }

    /** What an activity is about: an id alone, or an object it carries, read one level deep. */
    final class ActivityObject
    {
        /** Its id, where it has one. */
        public readonly ?string $id;

        /** Its type, where it is carried and has one. */
        public readonly ?string $kind;

        /** The actor it names, where it is carried and names one. */
        public readonly ?string $actor;

        /** The id of what it is about in turn, where it is carried and names one. */
        public readonly ?string $object;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }
    }

    /** An activity: who sends it, and what it is about. Before its delivery is verified, it is nobody's word. */
    final class Activity
    {
        /** Its type. */
        public readonly string $kind;

        /** Its id, where it has one. */
        public readonly ?string $id;

        /** The actor that sends it. */
        public readonly string $actor;

        /** What it is about, where it names anything. */
        public readonly ?ActivityObject $object;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /**
         * The activity `body` is, read within `rules`.
         *
         * @throws ActivityPubError where the document cannot be read, has no `type` or `actor`, or a
         *                          member read is not of its type
         */
        public static function read(string $body, ?Rules $rules = null): self
        {
        }
    }
}
