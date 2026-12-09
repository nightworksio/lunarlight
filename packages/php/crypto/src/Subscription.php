<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use Lunarlight\Secret\Secret;
use SensitiveParameter;

/**
 * What a sender is handed of a push subscription to seal messages for it: the browser's public key,
 * `p256dh`, and its `auth` secret, which nothing shows.
 */
final readonly class Subscription
{
    public function __construct(
        /** The browser's public key. */
        public AgreementPublicKey $public,
        /** The browser's authentication secret. */
        public AuthSecret $auth,
    ) {}

    /**
     * The subscription a browser's `p256dh` and `auth` write, each in base64url without padding,
     * as the Push API hands them out.
     *
     * @throws KeyError as either of the two refuses
     */
    public static function fromBase64url(#[SensitiveParameter] string $p256dh, Secret $auth): self
    {
        return new self(AgreementPublicKey::fromBase64url($p256dh), AuthSecret::fromBase64url($auth));
    }
}
