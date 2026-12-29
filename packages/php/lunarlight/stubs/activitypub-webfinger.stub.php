<?php

// The classes ext-lunarlight registers for `activitypub`'s WebFinger, as PHP declares them, for an
// analysis and for an editor, under `Lunarlight\ActivityPub\WebFinger\`: an account and a resource
// asked about, what a request asks, and the JSON Resource Descriptor answered (RFC 7033). A plain
// value is a `readonly` property, which the extension serves by a getter. It is never loaded: the
// extension defines these classes. The extension's `tests/StubTest.php` holds each class, property
// and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\ActivityPub\WebFinger {
    use Lunarlight\ActivityPub\ActivityPubError;
    use Lunarlight\ActivityPub\Limits;
    use Lunarlight\Http\MediaReading;
    use Lunarlight\Http\Request;
    use TypeError;

    /** An account: a user at a host, as `acct:` URIs (RFC 7565) write one. */
    final class Account
    {
        /** The user. */
        public readonly string $user;

        /** The host, in lower case, with any port. */
        public readonly string $host;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /**
         * The account `text` names: `acct:user@host`, `@user@host` as it is written in a post, or
         * `user@host`. The host is a host name, with any port, read in lower case; the user is kept
         * as it is written.
         *
         * @throws ActivityPubError of `bad_resource` where it is none of these
         */
        public static function parse(string $text): self
        {
        }

        /** The account as an `acct:` URI. */
        public function uri(): string
        {
        }
    }

    /** What WebFinger is asked about: an account, or a URL such as an actor's id. */
    final class Resource
    {
        /** Where a host answers WebFinger. */
        public const string WELL_KNOWN = '/.well-known/webfinger';

        /** The most bytes of a resource read: an account or a URL that names an actor is far shorter. */
        public const int MOST_BYTES = 2048;

        /** The host it is asked of, in lower case, with any port. */
        public readonly string $host;

        /** The account it is, where it is one. */
        public readonly ?Account $account;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /**
         * The resource `text` names: a URL where it is an `https:` or `http:` one on a host name with
         * no login, and an account otherwise, as {@see Account::parse()} reads it.
         *
         * @throws ActivityPubError of `bad_resource` where it is neither
         */
        public static function parse(string $text): self
        {
        }

        /** The resource that is `account`. */
        public static function ofAccount(Account $account): self
        {
        }

        /** The URI a JRD names it by. */
        public function uri(): string
        {
        }

        /**
         * The request asking its host about it, for the links of `rels` alone where any are named,
         * saying it is sent by `agent`, and reading no more of the answer than `limits` read, the
         * reader's own where they are left out. An agent that cannot be written as one header is a
         * fault the request names, which no client sends.
         *
         * @param list<string> $rels
         *
         * @throws TypeError where a relation is not a text of UTF-8
         */
        public function request(array $rels, string $agent, ?Limits $limits = null): Request
        {
        }
    }

    /**
     * What a request to {@see Resource::WELL_KNOWN} asks: its resource, and the relations of the
     * links it asks for, none where it asks for every link.
     */
    final class Asked
    {
        /** The resource it asks about. */
        public readonly Resource $resource;

        /**
         * The relations of the links it asks for, none where it asks for every link.
         *
         * @var list<string>
         */
        public readonly array $rels;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /**
         * What a request with the query `query` asks.
         *
         * @throws ActivityPubError of `missing` where it names no resource, and of `bad_resource` where
         *                          it names one more than once, or one that {@see Resource::parse()}
         *                          refuses
         */
        public static function of(string $query): self
        {
        }
    }

    /** A link of a JRD. Each setting answers a new link. */
    final class Link
    {
        /** The relation of the link that names an actor's document. */
        public const string SELF_REL = 'self';

        /** Its relation. */
        public readonly string $rel;

        /** Its target's media type, where it names one. */
        public readonly ?string $kind;

        /** Its target, where it has one. */
        public readonly ?string $href;

        /** Its template, where it has one. */
        public readonly ?string $template;

        /** A link of relation `rel`, with no type, target or template. */
        public function __construct(string $rel)
        {
        }

        /** The same link, its target of media type `kind`. */
        public function typed(string $kind): Link
        {
        }

        /** The same link, to `href`. */
        public function to(string $href): Link
        {
        }

        /** The same link, with the URI template `template`, as a subscribe link writes where to follow from. */
        public function templated(string $template): Link
        {
        }
    }

    /** A JSON Resource Descriptor: what WebFinger answers of a resource. Each setting answers a new one. */
    final class Jrd
    {
        /** Its subject, where it names one. */
        public readonly ?string $subject;

        /**
         * Its aliases.
         *
         * @var list<string>
         */
        public readonly array $aliases;

        /**
         * Its links.
         *
         * @var list<Link>
         */
        public readonly array $links;

        /** A JRD of `subject`, with no alias and no link. */
        public function __construct(string $subject)
        {
        }

        /**
         * What WebFinger answers of `account`, whose actor has the id `actor`: the actor's id as an
         * alias, and as the target of a `self` link of ActivityPub JSON.
         */
        public static function ofActor(Account $account, string $actor): self
        {
        }

        /**
         * The JRD `body` is, read within `limits`, the reader's own where they are left out. A link
         * that names no relation is refused; members that are not read, such as `properties`, may be
         * anything.
         *
         * @throws ActivityPubError where the body cannot be read, or a member read is not of its type
         */
        public static function read(string $body, ?Limits $limits = null): self
        {
        }

        /** The same JRD, with `alias` among its aliases. */
        public function alias(string $alias): Jrd
        {
        }

        /** The same JRD, with `link` among its links. */
        public function link(Link $link): Jrd
        {
        }

        /**
         * The id of the actor it names: the target of its first `self` link whose type is ActivityPub
         * JSON, each type read as `reading` says.
         *
         * @throws ActivityPubError of `no_actor` where it has no such link
         */
        public function actor(MediaReading $reading = MediaReading::Strict): string
        {
        }

        /**
         * Whether it is an answer about `resource`: its subject or one of its aliases names it, an
         * account in any case and a URL as it is written.
         */
        public function names(Resource $resource): bool
        {
        }

        /**
         * The JRD as JSON text, to be served as {@see \Lunarlight\ActivityPub\Media::JRD_JSON}: its
         * subject, its aliases where it has any, and its links, in the order RFC 7033 lists them, the
         * same bytes in every language.
         */
        public function toJson(): string
        {
        }
    }
}
