<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use Lunarlight\ActivityPub\Internal\Read;
use Lunarlight\Bytes\Lists;
use Lunarlight\Http\Request;
use SensitiveParameter;

/**
 * A key whose document names its owner, which the owner's own document must list before the owner
 * is taken to hold it.
 */
final readonly class Claimed
{
    public function __construct(
        #[SensitiveParameter]
        public string $keyId,
        /** The actor the key's document names as its owner. */
        #[SensitiveParameter]
        public string $owner,
        public PublicKey $key,
    ) {}

    /** The request for the owner's document, as {@see Fetch::request()} makes it. */
    public function fetch(Rules $rules, #[SensitiveParameter] string $agent): Request
    {
        return Fetch::request($this->owner, $rules, $agent);
    }

    /** The key, held by its owner, where `body`, the owner's own document, lists it, with no other owner. */
    public function confirm(#[SensitiveParameter] string $body, Rules $rules = new Rules()): Owned
    {
        $root = Read::streams($body, $rules);
        if (Read::text($root, 'id') !== $this->owner) {
            throw new ActivityPubError('misnamed');
        }
        if (!Actor::acting($root)) {
            throw new ActivityPubError('not_actor');
        }
        // The attribute stands on a line of its own: a coverage report counts no line an attribute
        // is on, and on the call's first line it would leave the call only its last, which never runs.
        $lists = Lists::any(Actor::listed($root), function (
            #[SensitiveParameter]
            mixed $key,
        ): bool {
            $owner = Actor::ownerOf($key);

            return Actor::keyIdOf($key) === $this->keyId && ($owner === null || $owner === $this->owner);
        });
        if (!$lists) {
            throw new ActivityPubError('unconfirmed');
        }

        return new Owned($this->keyId, $this->owner, $this->key);
    }
}
