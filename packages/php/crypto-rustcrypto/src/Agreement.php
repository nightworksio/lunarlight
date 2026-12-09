<?php

declare(strict_types=1);

namespace Lunarlight\CryptoRustCrypto;

use Lunarlight\Crypto\AgreementPrivateKey;
use Lunarlight\Crypto\AgreementPublicKey;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\Failure;
use Lunarlight\CryptoRustCrypto\Internal\Ecdh;
use Lunarlight\Secret\Secret;

/**
 * Elliptic curve Diffie-Hellman on P-256 with OpenSSL, as the Rust implementation of the ports
 * agrees a secret: the `x` coordinate of the point a private scalar makes of a public point.
 *
 * A public point is taken only where OpenSSL reads it as one on the curve, and a private scalar
 * only where it is not zero and is below the curve's order; either otherwise is refused.
 */
final class Agreement
{
    /**
     * The secret `key` agrees with `with`.
     *
     * @throws CryptoError as `refused` where `with` is not on the curve or `key` is not a scalar of it
     */
    public static function agreed(AgreementPrivateKey $key, AgreementPublicKey $with): Secret
    {
        $refused = new CryptoError(Failure::Refused, $key->name());
        $private = Ecdh::private($key->secret()->expose()) ?? throw $refused;
        $public = Ecdh::public($with->bytes) ?? throw $refused;

        return Secret::of(Ecdh::agree($private, $public) ?? throw $refused);
    }

    /**
     * The public half of `key`, uncompressed: what is handed out so that others can agree a secret
     * with it.
     *
     * @throws CryptoError as `refused` where `key` is not a scalar of the curve
     */
    public static function agreementPublic(AgreementPrivateKey $key): AgreementPublicKey
    {
        $private = Ecdh::private($key->secret()->expose()) ?? throw new CryptoError(Failure::Refused, $key->name());

        return Ecdh::half($private);
    }
}
