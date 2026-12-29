<?php

// The classes ext-lunarlight registers for `activitypub`'s NodeInfo, as PHP declares them, for an
// analysis and for an editor, under `Lunarlight\ActivityPub\NodeInfo\`: where a server says its
// document is, and the document read and written, with its software and its usage. A plain value
// is a `readonly` property, which the extension serves by a getter. It is never loaded: the
// extension defines these classes. The extension's `tests/StubTest.php` holds each class, property
// and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\ActivityPub\NodeInfo {
    use Lunarlight\ActivityPub\ActivityPubError;
    use Lunarlight\ActivityPub\Limits;
    use Lunarlight\Http\Request;
    use TypeError;
    use ValueError;

    /** Where a server's NodeInfo document is, by its discovery document. */
    final class Located
    {
        /** Where a server answers with its discovery document. */
        public const string WELL_KNOWN = '/.well-known/nodeinfo';

        /** The version of its schema. */
        public readonly string $version;

        /** Where it is. */
        public readonly string $href;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /**
         * The versions of the schemas read, newest first.
         *
         * @return list<string>
         */
        public static function versions(): array
        {
        }

        /**
         * The request for `host`'s discovery document, saying it is sent by `agent`, reading no more
         * of the answer than `limits` read, the reader's own where they are left out.
         */
        public static function discover(string $host, string $agent, ?Limits $limits = null): Request
        {
        }

        /**
         * The discovery document of a server whose NodeInfo document, in schema 2.1, is at `href`, to
         * be served at {@see Located::WELL_KNOWN}.
         */
        public static function links(string $href): string
        {
        }

        /**
         * Where the newest schema that `body`, a discovery document read within `limits`, the
         * reader's own where they are left out, lists is.
         *
         * @throws ActivityPubError where the body cannot be read, its links are not of their type, or
         *                          of `no_schema` where it lists no schema that is read
         */
        public static function read(string $body, ?Limits $limits = null): self
        {
        }

        /**
         * The request for it, saying it is sent by `agent`, reading no more of the answer than
         * `limits` read, the reader's own where they are left out.
         */
        public function fetch(string $agent, ?Limits $limits = null): Request
        {
        }
    }

    /** The software a server runs. */
    final class Software
    {
        /** Its name, in lower case as the schema writes it, such as `mastodon`. */
        public readonly string $name;

        /** Its version, where the server says. */
        public readonly ?string $version;

        /** Where its source is, where the server says. */
        public readonly ?string $repository;

        /** Its home page, where the server says. */
        public readonly ?string $homepage;

        /**
         * The software `name` at `version`, its source at `repository` and its home page at
         * `homepage`, each where the server says.
         */
        public function __construct(
            string $name,
            ?string $version = null,
            ?string $repository = null,
            ?string $homepage = null,
        ) {
        }
    }

    /** How many use a server, as far as it says. */
    final class Usage
    {
        /** The greatest count a document states that is read, which every language reads alike. */
        public const int MOST_COUNT = 9007199254740991;

        /** Its users. */
        public readonly ?int $users;

        /** Its users active in the last six months. */
        public readonly ?int $activeHalfYear;

        /** Its users active in the last month. */
        public readonly ?int $activeMonth;

        /** The posts made on it. */
        public readonly ?int $localPosts;

        /**
         * The usage of `users`, of `active_half_year` active in the last six months and
         * `active_month` in the last month, and of `local_posts` made on the server, each where the
         * server says.
         *
         * @throws ValueError where a count is below zero
         */
        public function __construct(
            ?int $users = null,
            ?int $active_half_year = null,
            ?int $active_month = null,
            ?int $local_posts = null,
        ) {
        }
    }

    /** What a server's NodeInfo document says of it, read from a server's or written for its own. */
    final class NodeInfo
    {
        /** The version of the schema it is written in. */
        public readonly string $version;

        /** The software the server runs. */
        public readonly Software $software;

        /**
         * The protocols it speaks, such as `activitypub`.
         *
         * @var list<string>
         */
        public readonly array $protocols;

        /** Whether anyone may sign up, where it says. */
        public readonly ?bool $openRegistrations;

        /** How many use it. */
        public readonly Usage $usage;

        /** Its name, as its `metadata.nodeName` gives it, where it does. */
        public readonly ?string $nodeName;

        /**
         * The document of schema `version`, of `software`, speaking `protocols`, saying whether anyone
         * may sign up where it says, how many use it, none said where it is left out, and its name
         * where it gives one.
         *
         * @param list<string> $protocols
         */
        public function __construct(
            string $version,
            Software $software,
            array $protocols,
            ?bool $open_registrations = null,
            ?Usage $usage = null,
            ?string $node_name = null,
        ) {
        }

        /**
         * The document `body` is, read within `limits`, the reader's own where they are left out. The
         * protocols are a list from version 2.0 on, and before that an object of those taken in and
         * those sent out, read as one list.
         *
         * @throws ActivityPubError where the body cannot be read, names no version or no software's
         *                          name, or a member read is not of its type
         */
        public static function read(string $body, ?Limits $limits = null): self
        {
        }

        /**
         * The document, written in schema 2.1, to be served at the `href` of
         * {@see Located::links()}: its members in the order the schema lists them, the same bytes in
         * every language, with the server's own `metadata` after its `nodeName`, each a pair of a
         * name and its value as JSON text, in the order given. One named `nodeName`, or as one before
         * it, is left out, as readers differ on which of a key written twice they keep.
         *
         * @param list<array{string, string}>|null $metadata
         *
         * @throws TypeError where an entry of the metadata is not a pair of texts
         */
        public function toJson(?array $metadata = null): string
        {
        }

        /**
         * The document as `toJson()` writes it, as RFC 8785 writes it: every object's members, the
         * metadata's included, sorted by key, and numbers as ECMAScript writes them.
         *
         * @param list<array{string, string}>|null $metadata
         *
         * @throws ActivityPubError of `repeated` for an object of the metadata with a key more than
         *                          once, of `shape` for a number past the largest double or an integer
         *                          no double holds, and of `not_json` for a value that is not JSON
         * @throws TypeError as `toJson()` throws it
         */
        public function toJsonSorted(?array $metadata = null): string
        {
        }
    }
}
