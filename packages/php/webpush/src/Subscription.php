<?php

declare(strict_types=1);

namespace Lunarlight\WebPush;

use Lunarlight\Bytes\Json;
use Lunarlight\Crypto\AgreementPublicKey;
use Lunarlight\Crypto\AuthSecret;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\Subscription as Keys;
use Lunarlight\Secret\Secret;
use SensitiveParameter;
use stdClass;

/**
 * What a browser hands its application when it subscribes to pushes: the push service's URL for
 * the subscription, and the two keys a payload is sealed for, `p256dh` and the `auth` secret.
 */
final readonly class Subscription
{
    /** The most bytes a subscription's JSON is read from: a browser writes well under one. */
    public const int MOST_BYTES = 4096;


    /** The name the auth secret is held under, where the caller gives none. */
    private const string AUTH = 'auth';

    public function __construct(
        /** Where its pushes are posted. */
        public Endpoint $endpoint,
        /** The keys a payload is sealed for. */
        public Keys $keys,
    ) {}

    /**
     * The subscription of the three values a browser writes: the endpoint, and the keys in
     * base64url, the `auth` secret a secret. A key written with base64's padding is the same key.
     *
     * @throws WebPushError as `endpoint`, which is read first, and as `keys` where `p256dh` or then
     *                      `auth` cannot be read, with the key's refusal, which names the secret
     */
    public static function fromBase64Url(
        #[SensitiveParameter]
        string $endpoint,
        #[SensitiveParameter]
        string $p256dh,
        Secret $auth,
    ): self {
        $read = Endpoint::of($endpoint);
        try {
            $public = AgreementPublicKey::fromBase64url(self::unpadded($p256dh));
            $bare = self::unpadded($auth->expose());
            $bare = $auth->name === null ? Secret::of($bare) : Secret::named($auth->name, $bare);
            $secret = AuthSecret::fromBase64url($bare);
        } catch (KeyError $error) {
            throw new WebPushError(Kind::Keys, key: $error);
        }

        return new self($read, new Keys($public, $secret));
    }

    /**
     * The subscription of the JSON a browser's `PushSubscription.toJSON()` writes: an object with
     * the `endpoint` and the `keys` `p256dh` and `auth` as text. Other members, such as
     * `expirationTime`, are passed over. The auth secret is named `auth`.
     *
     * @throws WebPushError as `subscription` where the JSON is longer than
     *                      {@see Subscription::MOST_BYTES}, nested deeper than is read, or not that
     *                      shape, and as {@see Subscription::fromBase64Url()} refuses the values
     */
    public static function fromJson(#[SensitiveParameter] string $json): self
    {
        $refused = new WebPushError(Kind::Subscription);
        if (\strlen($json) > self::MOST_BYTES) {
            throw $refused;
        }
        // Read as the Rust crate reads it, with serde_json: half a character escaped and a number
        // past the largest there is are refused, and a name may start with U+0000.
        $object = Json::tree($json)[0] ?? null;
        $endpoint = $object instanceof stdClass ? $object->endpoint ?? null : null;
        $keys = $object instanceof stdClass ? $object->keys ?? null : null;
        $p256dh = $keys instanceof stdClass ? $keys->p256dh ?? null : null;
        $auth = $keys instanceof stdClass ? $keys->auth ?? null : null;
        if (!\is_string($endpoint) || !\is_string($p256dh) || !\is_string($auth)) {
            throw $refused;
        }

        return self::fromBase64Url($endpoint, $p256dh, Secret::named(self::AUTH, $auth));
    }

    /**
     * `text` without the one or two `=` base64 pads it with. Base64 pads with no more, so a third is
     * no padding, and is left for the key to be refused by.
     */
    private static function unpadded(#[SensitiveParameter] string $text): string
    {
        $once = str_ends_with($text, '=') ? substr($text, 0, -1) : $text;

        return str_ends_with($once, '=') ? substr($once, 0, -1) : $once;
    }
}
