<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use Lunarlight\ActivityPub\Internal\Der;
use Lunarlight\Secret\Secret;
use OpenSSLAsymmetricKey;
use SensitiveParameter;

/**
 * A private key a delivery is signed with: an RSA key, an Ed25519 key, or an EC key on P-256 or
 * P-384.
 *
 * It holds the key itself, so it shows only its kind: a dump, a log or a trace of it prints
 * nothing of the key.
 */
final class SigningKey
{
    /** @param OpenSSLAsymmetricKey|non-empty-string $key an Ed25519 key as sodium holds it, or one OpenSSL opened */
    private function __construct(
        private readonly string $kind,
        #[SensitiveParameter]
        private readonly OpenSSLAsymmetricKey|string $key,
    ) {}

    /**
     * The key the PEM `pem` holds: a PKCS #8 `PRIVATE KEY`, an RSA key's PKCS #1
     * `RSA PRIVATE KEY`, or an EC key's `EC PRIVATE KEY` (RFC 5915). One that is none is refused
     * as `bad_key`, and an RSA key the library would not sign with as a signature's `crypto`.
     */
    public static function fromPem(Secret $pem): self
    {
        [$label, $der] = Der::unarmour($pem->expose()) ?? ['', ''];
        $pkcs8 = match ($label) {
            'PRIVATE KEY' => $der,
            'RSA PRIVATE KEY' => self::wrapped(
                Der::write(Der::SEQUENCE, Der::write(Der::OID, Der::RSA_ENCRYPTION) . Der::write(Der::NULL, '')),
                $der,
            ),
            'EC PRIVATE KEY' => self::sec1($der),
            default => null,
        };
        $kind = $pkcs8 === null ? null : self::kindOf($pkcs8);
        if ($pkcs8 === null || $kind === null) {
            throw new ActivityPubError('bad_key');
        }
        if ($kind === 'ed25519') {
            $info = new Der(Der::whole($pkcs8, Der::SEQUENCE) ?? '');
            $info->element(Der::INTEGER);
            $info->element(Der::SEQUENCE);
            $seed = Der::whole($info->element(Der::OCTET_STRING) ?? '', Der::OCTET_STRING) ?? '';

            return self::ed25519($seed);
        }

        return self::opened($kind, $pkcs8);
    }

    /**
     * The private key the JWK `jwk` holds (RFC 7517): an RSA key, an Ed25519 key (RFC 8037), or
     * an EC key on P-256 or P-384. One that is none is refused as `bad_key`, and an RSA key the
     * library would not sign with as a signature's `crypto`.
     */
    public static function fromJwk(Secret $jwk): self
    {
        $read = json_decode($jwk->expose(), true);
        $field = static fn(string $name): string => \is_array($read) && \is_string($read[$name] ?? null)
            ? self::base64url($read[$name])
            : '';
        $kty = \is_array($read) ? ($read['kty'] ?? null) : null;
        $crv = \is_array($read) ? ($read['crv'] ?? null) : null;
        if ($kty === 'RSA') {
            $bits = Der::bits(ltrim($field('n'), "\0"));
            if ($bits < 2048 || $bits > 8192) {
                throw ActivityPubError::signature('crypto', 'the implementation refused the key');
            }
            $numbers = array_map(
                static fn(string $name): string => Der::integer($field($name)),
                ['n', 'e', 'd', 'p', 'q', 'dp', 'dq', 'qi'],
            );
            $pkcs1 = Der::write(Der::SEQUENCE, Der::integer('') . implode('', $numbers));

            return self::opened('rsa', self::wrapped(
                Der::write(Der::SEQUENCE, Der::write(Der::OID, Der::RSA_ENCRYPTION) . Der::write(Der::NULL, '')),
                $pkcs1,
            ));
        }
        if ($kty === 'OKP' && $crv === 'Ed25519') {
            return self::ed25519($field('d'));
        }
        $curve = match (true) {
            $kty === 'EC' && $crv === 'P-256' => Der::P256,
            $kty === 'EC' && $crv === 'P-384' => Der::P384,
            default => throw new ActivityPubError('bad_key'),
        };
        $sec1 = Der::write(
            Der::SEQUENCE,
            Der::write(Der::INTEGER, "\x01")
            . Der::write(Der::OCTET_STRING, $field('d'))
            . Der::write(0xA0, Der::write(Der::OID, $curve))
            . Der::write(0xA1, Der::write(Der::BIT_STRING, "\0\x04" . $field('x') . $field('y'))),
        );

        return self::opened($curve === Der::P256 ? 'ec_p256' : 'ec_p384', self::sec1($sec1) ?? '');
    }

    /** Its kind, as `lunarlight-crypto` names it: `rsa`, `ed25519`, `ec_p256` or `ec_p384`. */
    public function kind(): string
    {
        return $this->kind;
    }

    /**
     * Its signature of `message`, as the `Signature` header carries it: an ECDSA one as DER.
     *
     * @internal
     */
    public function sign(string $message): string
    {
        if (\is_string($this->key)) {
            return sodium_crypto_sign_detached($message, $this->key);
        }
        $hash = $this->kind === 'ec_p384' ? OPENSSL_ALGO_SHA384 : OPENSSL_ALGO_SHA256;
        $signed = openssl_sign($message, $signature, $this->key, $hash);
        while (openssl_error_string() !== false) {
            // What OpenSSL noted is of the key, and no one else's to read.
        }

        return $signed && \is_string($signature)
            ? $signature
            : throw ActivityPubError::signature('crypto', 'the implementation refused the key');
    }

    /** @return array{kind: string} */
    public function __debugInfo(): array
    {
        return ['kind' => $this->kind];
    }

    public function __serialize(): array
    {
        throw new ActivityPubError('bad_key');
    }

    /** The Ed25519 key whose seed is `seed`. */
    private static function ed25519(#[SensitiveParameter] string $seed): self
    {
        if (\strlen($seed) !== SODIUM_CRYPTO_SIGN_SEEDBYTES) {
            throw new ActivityPubError('bad_key');
        }

        return new self('ed25519', sodium_crypto_sign_secretkey(sodium_crypto_sign_seed_keypair($seed)));
    }

    /** The key of `kind` OpenSSL reads from the PKCS #8 `pkcs8`. */
    private static function opened(string $kind, #[SensitiveParameter] string $pkcs8): self
    {
        $key = openssl_pkey_get_private(Der::pem('PRIVATE KEY', $pkcs8));
        while (openssl_error_string() !== false) {
            // What OpenSSL noted is of the key, and no one else's to read.
        }

        return $key === false ? throw new ActivityPubError('bad_key') : new self($kind, $key);
    }

    /** A PKCS #8 key of `algorithm` around the private key `der`. */
    private static function wrapped(string $algorithm, #[SensitiveParameter] string $der): string
    {
        return Der::write(Der::SEQUENCE, Der::integer('') . $algorithm . Der::write(Der::OCTET_STRING, $der));
    }

    /** The PKCS #8 key around the EC private key `der`, on the curve its parameters name. */
    private static function sec1(#[SensitiveParameter] string $der): ?string
    {
        $key = new Der(Der::whole($der, Der::SEQUENCE) ?? '');
        $key->element(Der::INTEGER);
        $key->element(Der::OCTET_STRING);
        $curve = Der::whole($key->element(0xA0) ?? '', Der::OID);

        return $curve === null
            ? null
            : self::wrapped(
                Der::write(Der::SEQUENCE, Der::write(Der::OID, Der::EC_PUBLIC_KEY) . Der::write(Der::OID, $curve)),
                $der,
            );
    }

    /** The kind of the PKCS #8 key `der`, where it is one a delivery is signed with. */
    private static function kindOf(#[SensitiveParameter] string $der): ?string
    {
        $info = new Der(Der::whole($der, Der::SEQUENCE) ?? '');
        $info->element(Der::INTEGER);
        $algorithm = new Der($info->element(Der::SEQUENCE) ?? '');
        $oid = $algorithm->element(Der::OID) ?? '';
        $key = $info->element(Der::OCTET_STRING) ?? '';
        if ($oid === Der::RSA_ENCRYPTION) {
            $numbers = new Der(Der::whole($key, Der::SEQUENCE) ?? '');
            $numbers->element(Der::INTEGER);
            $bits = Der::bits(ltrim($numbers->unsigned() ?? '', "\0"));
            if ($bits < 2048 || $bits > 8192) {
                // The key is read, and the library refuses to sign with one of its size.
                throw ActivityPubError::signature('crypto', 'the implementation refused the key');
            }

            return 'rsa';
        }
        if ($oid === Der::EC_PUBLIC_KEY) {
            return Der::curveOf($algorithm->element(Der::OID) ?? '');
        }

        return $oid === Der::ED25519 ? 'ed25519' : null;
    }

    /** The bytes of the base64url `text`, or none where it is not. */
    private static function base64url(#[SensitiveParameter] string $text): string
    {
        $decoded = base64_decode(strtr($text, '-_', '+/'), true);

        return \is_string($decoded) ? $decoded : '';
    }
}
