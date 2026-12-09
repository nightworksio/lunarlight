<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use Lunarlight\Http\Request;
use SensitiveParameter;

/** A delivery that is signed as its inbox demands, whose key is still to be fetched and its signature checked. */
final readonly class Signed
{
    /** @internal */
    public function __construct(
        /** The signature it carries. Its bytes tell this delivery from any other. */
        public Presented $presented,
        private Delivery $delivery,
        #[SensitiveParameter]
        private string $target,
    ) {}

    /** The id of the key it is signed with. */
    public function keyId(): string
    {
        return $this->presented->keyId;
    }

    /** The request for the document of the key it is signed with, as {@see Fetch::request()} makes it. */
    public function fetch(Rules $rules, #[SensitiveParameter] string $agent): Request
    {
        return Fetch::request($this->keyId(), $rules, $agent);
    }

    /**
     * The delivery's sender, where its signature is `owned`'s key's and its activity, read within
     * `rules`, names that key's owner as its actor, with its own id, where it has one, on that
     * actor's origin.
     */
    public function verify(Owned $owned, Rules $rules = new Rules()): Verified
    {
        if ($owned->keyId !== $this->keyId()) {
            throw new ActivityPubError('misnamed');
        }
        $kind = $owned->key->kind();
        $named = $this->presented->algorithm;
        // A name that says the algorithm itself must say the key's.
        $agrees = $named === null
            || $named === 'hs2019'
            || ($named === 'rsa-sha256' && $kind === 'rsa')
            || ($named === 'ecdsa-sha256' && $kind === 'ec_p256');
        if (!$agrees) {
            throw ActivityPubError::signature(
                'algorithm',
                "the signature's algorithm does not name the algorithm its key is used with",
            );
        }
        $string = $this->presented->signingString($this->delivery->method, $this->target, $this->delivery->headers);
        if (!$owned->key->verifies($string, $this->presented->signature)) {
            throw new ActivityPubError('forged');
        }
        $activity = Activity::read($this->delivery->body, $rules);
        $own = $activity->id === null || $rules->ids->sameOrigin($activity->id, $owned->actor);
        if ($activity->actor !== $owned->actor || !$own) {
            throw new ActivityPubError('impersonated');
        }

        return new Verified($owned->actor, $activity);
    }
}
