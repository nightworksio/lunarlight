<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use Lunarlight\ActivityPub\Internal\Read;
use Lunarlight\Bytes\Lists;
use Lunarlight\Json\JsonObject;
use SensitiveParameter;

/**
 * An actor, as its own document describes it, and the key a signature names, read from the
 * document its id names.
 *
 * A signature names its key by an id, and the key is fetched from that id's document. What the
 * document says is believed only of itself: a document is the one it was fetched as only where its
 * `id` is that URL, and a key is an actor's only where that actor's own document lists it. Servers
 * publish a key in one of three ways, and each is read:
 *
 * - in the actor's own document, under `publicKey`, the key's id being the actor's with a fragment
 *   such as `#main-key`;
 * - in a document of the key's own, which names its `owner`; the owner's document must then list
 *   the key before the owner is taken to hold it;
 * - at a URL of the key's own that answers a stub of its actor, whose id is the actor's and not the
 *   key's; that actor's own document must then list the key, as for a key's own document.
 *
 * A key's owner is on the key's own origin: no document can hand a key to an actor on another
 * server.
 */
final readonly class Actor
{
    /** The types Activity Streams gives an actor. */
    public const array TYPES = ['Application', 'Group', 'Organization', 'Person', 'Service'];

    /** @param list<ActorKey> $keys */
    private function __construct(
        #[SensitiveParameter]
        public string $id,
        /** Its type: one of {@see Actor::TYPES}. */
        public string $kind,
        #[SensitiveParameter]
        public ?string $preferredUsername,
        public ?string $name,
        /** Its own inbox, which an answer to it alone goes to. */
        #[SensitiveParameter]
        public string $inbox,
        /** Its server's shared inbox, where its server has one on its origin. */
        #[SensitiveParameter]
        public ?string $sharedInbox,
        #[SensitiveParameter]
        public ?string $outbox,
        #[SensitiveParameter]
        public ?string $followers,
        #[SensitiveParameter]
        public ?string $following,
        #[SensitiveParameter]
        public array $keys,
    ) {}

    /**
     * The actor whose document `body` is, fetched from `id`, read within `rules`.
     *
     * Its inbox is taken only on the actor's own origin, so no document can have its reader
     * deliver elsewhere; its shared inbox is taken where it is on that origin too, from
     * `endpoints.sharedInbox` or, as some servers write it, from `sharedInbox`. A key it lists
     * without an id or a PEM is passed over.
     */
    public static function read(
        #[SensitiveParameter]
        string $body,
        #[SensitiveParameter]
        string $id,
        Rules $rules = new Rules(),
    ): self {
        $root = Read::streams($body, $rules);
        if ($rules->ids->origin($id) === null) {
            throw new ActivityPubError('bad_id');
        }
        if (Read::text($root, 'id') !== $id) {
            throw new ActivityPubError('misnamed');
        }
        $kind = Read::required($root, 'type');
        if (!\in_array($kind, self::TYPES, true)) {
            throw new ActivityPubError('not_actor');
        }
        $own = static fn(
            #[SensitiveParameter]
            ?string $found,
        ): ?string => $found !== null
            && $rules->ids->sameOrigin($found, $id) ? $found : null;
        $inbox = $own(Read::text($root, 'inbox')) ?? throw new ActivityPubError('no_inbox');
        $endpoints = Read::member($root, 'endpoints');
        if ($endpoints !== null && !$endpoints instanceof JsonObject) {
            throw new ActivityPubError('shape');
        }
        $shared = Read::text($endpoints, 'sharedInbox') ?? Read::text($root, 'sharedInbox');
        $keys = [];
        foreach (self::listed($root) as $key) {
            $keyId = self::keyIdOf($key);
            $pem = Read::member($key, 'publicKeyPem');
            if ($keyId !== null && \is_string($pem)) {
                $keys[] = new ActorKey($keyId, self::ownerOf($key), $pem);
            }
        }

        return new self(
            $id,
            $kind,
            Read::text($root, 'preferredUsername'),
            Read::text($root, 'name'),
            $inbox,
            $own($shared),
            Read::reference($root, 'outbox'),
            Read::reference($root, 'followers'),
            Read::reference($root, 'following'),
            $keys,
        );
    }

    /** Where what is addressed to its followers is delivered to it: its server's shared inbox, or else its own. */
    public function delivered(): string
    {
        return $this->sharedInbox ?? $this->inbox;
    }

    /**
     * What `body`, the document `keyId` names, fetched from {@see Ids::documentOf()} it, says of
     * the key, read within `rules`: held by the actor whose document it is, or claimed by an owner
     * who must confirm it.
     */
    public static function key(
        #[SensitiveParameter]
        string $body,
        #[SensitiveParameter]
        string $keyId,
        Rules $rules = new Rules(),
    ): Owned|Claimed {
        $root = Read::streams($body, $rules);
        if ($rules->ids->origin($keyId) === null) {
            throw new ActivityPubError('bad_id');
        }
        $fetched = Ids::documentOf($keyId);
        $id = Read::text($root, 'id') ?? throw new ActivityPubError('misnamed');
        if (Read::member($root, 'publicKey') === null) {
            // The key's own document, naming its owner.
            if ($id !== $fetched) {
                throw new ActivityPubError('misnamed');
            }
            $owner = Read::reference($root, 'owner') ?? throw new ActivityPubError('no_key');
            if (!$rules->ids->sameOrigin($owner, $keyId)) {
                throw new ActivityPubError('misnamed');
            }
            $pem = Read::text($root, 'publicKeyPem') ?? throw new ActivityPubError('no_key');

            return new Claimed($keyId, $owner, PublicKey::fromPem($pem));
        }
        if (!self::acting($root)) {
            throw new ActivityPubError('not_actor');
        }
        // A key it does not list is found as nothing, which has no PEM, and is refused as `no_key`
        // with a key it lists without one.
        $found = Lists::find(self::listed($root), static fn(
            #[SensitiveParameter]
            mixed $one,
        ): bool => self::keyIdOf($one) === $keyId);
        $owner = self::ownerOf($found);
        if ($owner !== null && $owner !== $id) {
            throw new ActivityPubError('misnamed');
        }
        $pem = Read::text($found, 'publicKeyPem') ?? throw new ActivityPubError('no_key');
        $publicKey = PublicKey::fromPem($pem);
        if ($id === $fetched) {
            return new Owned($keyId, $id, $publicKey);
        }
        // A stub of the actor, served at the key's own URL: the actor it names must list the key
        // in its own document.
        if (!$rules->ids->sameOrigin($id, $keyId)) {
            throw new ActivityPubError('misnamed');
        }

        return new Claimed($keyId, $id, $publicKey);
    }

    /**
     * Whether `node` is an actor, by its `type`.
     *
     * @internal
     */
    public static function acting(JsonObject $node): bool
    {
        return \in_array(Read::member($node, 'type'), self::TYPES, true);
    }

    /**
     * The keys `actor` lists under `publicKey`: one object, or a list of them.
     *
     * @return list<mixed>
     *
     * @internal
     */
    public static function listed(JsonObject $actor): array
    {
        $keys = Read::member($actor, 'publicKey');

        return match (true) {
            $keys === null => [],
            \is_array($keys) => array_values($keys),
            $keys instanceof JsonObject => [$keys],
            default => throw new ActivityPubError('shape'),
        };
    }

    /**
     * The id a listed key has, where it is an object with one.
     *
     * @internal
     */
    public static function keyIdOf(#[SensitiveParameter] mixed $key): ?string
    {
        $id = Read::member($key, 'id');

        return \is_string($id) ? $id : null;
    }

    /**
     * The owner a listed key names, where it names one.
     *
     * @internal
     */
    public static function ownerOf(#[SensitiveParameter] mixed $key): ?string
    {
        return $key instanceof JsonObject ? Read::idOf($key->member('owner')) : null;
    }
}
