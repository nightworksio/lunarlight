<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use Lunarlight\ActivityPub\Internal\Der;
use SensitiveParameter;

/**
 * A public key an actor publishes: what checks a delivery's signature.
 *
 * What is checked of a key before OpenSSL or libsodium is asked is what the Rust crate's library
 * checks: an RSA key of 2048 to 8192 bits, with an odd modulus and an exponent from 2 to
 * 2^33 - 1, and an Ed25519 key or signature that a strict check takes.
 */
final readonly class PublicKey
{
    /**
     * A point that fits more than one message, or one that is spelled as only a lenient verifier
     * reads it: the points of small order, and the numbers past the last of the field. Either
     * sign of a point is here, since the sign is taken out before.
     */
    private const string WEAK = '/^(?:0[01]0{62}|(?:e[c-f]|f.)f{60}7f|'
        . '26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05|'
        . 'c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a)$/D';

    /** The largest exponent the library takes. */
    private const int LARGEST_EXPONENT = (1 << 33) - 1;

    /** @param list<non-empty-string> $numbers */
    private function __construct(private string $kind, #[SensitiveParameter] private array $numbers) {}

    /** The key the PEM `PUBLIC KEY` or `RSA PUBLIC KEY` block `pem` holds; refused as `bad_key` where it holds none that is read. */
    public static function fromPem(#[SensitiveParameter] string $pem): self
    {
        $key = Der::publicKey($pem) ?? throw new ActivityPubError('bad_key');

        return new self($key[0], $key[1]);
    }

    /** The kind of the key, as `lunarlight-crypto` names it: `rsa`, `ed25519`, `ec_p256` or `ec_p384`. */
    public function kind(): string
    {
        return $this->kind;
    }

    /** How many bits the key has: an RSA key's modulus, or the size of its curve. */
    public function bits(): int
    {
        return match ($this->kind) {
            'rsa' => Der::bits($this->numbers[0]),
            'ec_p384' => 384,
            default => 256,
        };
    }

    /** Whether `signature` is this key's of `message`, as a delivery is signed with a key of its kind. */
    public function verifies(string $message, #[SensitiveParameter] string $signature): bool
    {
        $first = $this->numbers[0];
        switch ($this->kind) {
            case 'rsa':
                $exponent = $this->numbers[1] ?? '';
                if (!self::takenRsa($first, $exponent)) {
                    throw ActivityPubError::signature('crypto', 'the implementation refused the key');
                }
                $key = Der::write(Der::SEQUENCE, Der::integer($first) . Der::integer($exponent));

                return self::checked($message, $signature, Der::RSA_ENCRYPTION, Der::write(Der::NULL, ''), $key, OPENSSL_ALGO_SHA256);
            case 'ed25519':
                return \strlen($signature) === SODIUM_CRYPTO_SIGN_BYTES
                    && !self::weak($first)
                    && !self::weak(substr($signature, 0, 32))
                    && sodium_crypto_sign_verify_detached($signature, $message, $first);
            default:
                $length = $this->kind === 'ec_p256' ? 32 : 48;
                $fixed = Der::fromDer($signature, $length);
                $curve = $length === 32 ? Der::P256 : Der::P384;

                return $fixed !== null && self::checked(
                    $message,
                    Der::toDer($fixed),
                    Der::EC_PUBLIC_KEY,
                    Der::write(Der::OID, $curve),
                    $first,
                    $length === 32 ? OPENSSL_ALGO_SHA256 : OPENSSL_ALGO_SHA384,
                );
        }
    }

    /** Whether the numbers of an RSA key make one the library takes. */
    private static function takenRsa(#[SensitiveParameter] string $modulus, #[SensitiveParameter] string $exponent): bool
    {
        $bits = Der::bits($modulus);

        return $bits >= 2048
            && $bits <= 8192
            && (\ord($modulus[-1]) & 1) === 1
            && \strlen($exponent) <= 5
            && hexdec(bin2hex($exponent)) >= 2
            && hexdec(bin2hex($exponent)) <= self::LARGEST_EXPONENT;
    }

    /** Whether OpenSSL takes `signature` as the key's of `message`, the key being of `algorithm` with `parameters`. */
    private static function checked(
        string $message,
        #[SensitiveParameter]
        string $signature,
        string $algorithm,
        #[SensitiveParameter]
        string $parameters,
        #[SensitiveParameter]
        string $key,
        int $hash,
    ): bool {
        $spki = Der::write(
            Der::SEQUENCE,
            Der::write(Der::SEQUENCE, Der::write(Der::OID, $algorithm) . $parameters)
            . Der::write(Der::BIT_STRING, "\0{$key}"),
        );
        $held = openssl_pkey_get_public(Der::pem('PUBLIC KEY', $spki));
        // A point that is not on its curve signed nothing.
        $holds = $held !== false && openssl_verify($message, $signature, $held, $hash) === 1;
        while (openssl_error_string() !== false) {
            // What OpenSSL noted of a refusal is no one else's to read.
        }

        return $holds;
    }

    private static function weak(#[SensitiveParameter] string $point): bool
    {
        $point[31] = \chr(\ord($point[31]) & 0x7F);

        return preg_match(self::WEAK, bin2hex($point)) === 1;
    }
}
