<?php

declare(strict_types=1);

namespace Lunarlight\CryptoRustCrypto;

use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\PublicKey;
use SensitiveParameter;

/**
 * Ed25519 with sodium, checked as strictly as the Rust implementation of the ports checks it.
 *
 * RFC 8032 leaves a verifier room: it may take a key or a signature's point of small order, and a
 * point written with a coordinate that is not reduced. Each of those lets one signature fit more
 * than one message, or one message have more than one signature, which a verifier that remembers
 * what it has seen must not allow. So they are refused here before sodium is asked, whatever the
 * version of the library it was built with.
 */
final class Ed25519
{
    /**
     * A point that fits more than one message, or one that is spelled as only a lenient verifier
     * reads it: the points of small order, and the numbers past the last of the field. Either sign
     * of a point is here, since the sign is taken out before.
     */
    private const string WEAK = '/^(?:0[01]0{62}|(?:e[c-f]|f.)f{60}7f|'
        . '26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05|'
        . 'c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a)$/D';

    /** The bytes of a signature: a point and a scalar. */
    private const int SIGNATURE_LENGTH = 64;

    /**
     * Whether the 32 bytes `point` are a point a strict verifier refuses, in a key or as the first
     * half of a signature: one of small order, or one whose coordinate is not reduced.
     */
    public static function weak(#[SensitiveParameter] string $point): bool
    {
        if (\strlen($point) !== PublicKey::ED25519_LENGTH) {
            return false;
        }
        $point[31] = \chr(\ord($point[31]) & 0x7F);

        return preg_match(self::WEAK, bin2hex($point)) === 1;
    }

    /**
     * Whether `signature` is the Ed25519 signature of `message` by `key`. A key of another kind
     * signed nothing.
     */
    public static function verifies(
        PublicKey $key,
        #[SensitiveParameter]
        string $message,
        #[SensitiveParameter]
        string $signature,
    ): bool {
        $material = $key->material();
        if ($material['kind'] !== 'ed25519' || \strlen($signature) !== self::SIGNATURE_LENGTH) {
            return false;
        }

        // @infection-ignore-all equivalent: sodium from 1.0.16 refuses these points as well, and
        // this holds a build with an older one to the same answer
        if (self::weak($material['key']) || self::weak(substr($signature, 0, 32))) {
            return false;
        }

        return sodium_crypto_sign_verify_detached($signature, $message, $material['key']);
    }

    /**
     * The Ed25519 signature of `message` by `key`, and nothing where it is a key of another kind.
     * The copy of the key's seed it signs with is wiped once it has signed.
     */
    public static function signed(PrivateKey $key, #[SensitiveParameter] string $message): ?string
    {
        $seed = $key->exposeEd25519Seed()?->expose() ?? '';

        return \strlen($seed) === PrivateKey::ED25519_SEED_LENGTH ? self::sign($seed, $message) : null;
    }

    /**
     * The signature of `message` by the key whose seed is `seed`, which is wiped with every other
     * copy of the key sodium made once it has signed.
     *
     * @param non-empty-string $seed
     */
    private static function sign(#[SensitiveParameter] string $seed, #[SensitiveParameter] string $message): string
    {
        $pair = sodium_crypto_sign_seed_keypair($seed);
        $secret = sodium_crypto_sign_secretkey($pair);
        $signature = sodium_crypto_sign_detached($message, $secret);
        // @infection-ignore-all equivalent: a wiped copy is one nothing reads again
        sodium_memzero($pair);
        // @infection-ignore-all equivalent: a wiped copy is one nothing reads again
        sodium_memzero($secret);
        // @infection-ignore-all equivalent: a wiped copy is one nothing reads again
        sodium_memzero($seed);

        return $signature;
    }
}
