<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

use InvalidArgumentException;
use Lunarlight\OAuth\Internal\Base64Url;
use Lunarlight\Secret\Secret;
use OpenSSLAsymmetricKey;
use SensitiveParameter;

/**
 * A {@see Signer} with a private key or a shared secret written as a JWK (RFC 7517, RFC 8037),
 * signing with what PHP has: `hash_hmac` for HMAC, OpenSSL for RSA and ECDSA, and sodium for
 * Ed25519.
 *
 * The JWK is a {@see Secret}, as every key is, and is read again each time it signs, so nothing
 * of it is held outside the secret.
 */
final readonly class JwkSigner implements Signer
{
    /** The members a key of each `kty` must have. */
    private const array MEMBERS = ['oct' => ['k'], 'RSA' => ['n', 'e', 'd'], 'EC' => ['crv', 'x', 'y', 'd'], 'OKP' => ['crv', 'x', 'd']];

    /** What OpenSSL calls a curve of JOSE, and how long each of its numbers is. */
    private const array CURVES = ['P-256' => ['prime256v1', 32], 'P-384' => ['secp384r1', 48]];

    /** What OpenSSL calls an RSA key's members, by their names in a JWK. */
    private const array RSA = ['n' => 'n', 'e' => 'e', 'd' => 'd', 'p' => 'p', 'q' => 'q', 'dp' => 'dmp1', 'dq' => 'dmq1', 'qi' => 'iqmp'];

    private function __construct(private Secret $jwk) {}

    /**
     * The signer with the key `jwk`, a JWK's JSON.
     *
     * @throws InvalidArgumentException where it is not a JWK of a key type with every member that
     *                                  type needs, each a text
     */
    public static function of(Secret $jwk): self
    {
        self::members($jwk);

        return new self($jwk);
    }

    public function sign(Algorithm $algorithm, #[SensitiveParameter] string $input): string
    {
        $key = self::members($this->jwk);
        [$type, $curve] = self::kind($algorithm);
        if ($key['kty'] !== $type || ($curve !== null && $key['crv'] !== $curve)) {
            throw Unsigned::wrongKey($algorithm);
        }
        $hash = $algorithm->hash();

        return match ($type) {
            'oct' => hash_hmac($hash, $input, self::bytes($key['k']), true),
            'RSA' => self::rsa($algorithm, $hash, self::rsaKey($key), $input),
            'EC' => self::ecdsa($hash, $key, $curve ?? '', $input),
            default => self::ed25519($key, $input),
        };
    }

    /**
     * The kind of key `algorithm` signs with: its `kty`, and for a curve its `crv`.
     *
     * @return array{string, ?string}
     */
    private static function kind(Algorithm $algorithm): array
    {
        return match ($algorithm) {
            Algorithm::HS256, Algorithm::HS384, Algorithm::HS512 => ['oct', null],
            Algorithm::ES256 => ['EC', 'P-256'],
            Algorithm::ES384 => ['EC', 'P-384'],
            Algorithm::EdDSA => ['OKP', 'Ed25519'],
            default => ['RSA', null],
        };
    }

    /**
     * The members of `jwk`, each a text.
     *
     * @return array<string, string>
     *
     * @throws InvalidArgumentException
     */
    private static function members(Secret $jwk): array
    {
        $members = json_decode($jwk->expose(), true);
        $type = \is_array($members) ? $members['kty'] ?? null : null;
        $needed = \is_string($type) ? self::MEMBERS[$type] ?? null : null;
        if (!\is_array($members) || $needed === null
            || array_any($needed, static fn(string $name): bool => !\is_string($members[$name] ?? null))) {
            throw new InvalidArgumentException('it is not a JWK of a key type with every member that type needs');
        }

        $texts = [];
        foreach ($members as $name => $value) {
            if (\is_string($value)) {
                $texts[(string) $name] = $value;
            }
        }

        return $texts;
    }

    /** @throws Unsigned */
    private static function bytes(#[SensitiveParameter] string $member): string
    {
        return Base64Url::decoded($member) ?? throw Unsigned::refused();
    }

    /**
     * @param array<string, string> $key
     *
     * @throws Unsigned
     */
    private static function rsaKey(#[SensitiveParameter] array $key): OpenSSLAsymmetricKey
    {
        $numbers = [];
        foreach (self::RSA as $name => $called) {
            if (isset($key[$name])) {
                $numbers[$called] = self::bytes($key[$name]);
            }
        }
        $made = openssl_pkey_new(['rsa' => $numbers]);
        $bits = $made === false ? 0 : self::bits($made);
        // RFC 7518 asks for 2048 bits at least, in section 3.3, and the Rust crate signs with
        // 4096 at most.
        if ($made === false || $bits < 2048 || $bits > 4096) {
            throw Unsigned::refused();
        }

        return $made;
    }

    /** @throws Unsigned */
    private static function rsa(Algorithm $algorithm, #[SensitiveParameter] string $hash, OpenSSLAsymmetricKey $key, #[SensitiveParameter] string $input): string
    {
        $signature = '';
        $signed = str_starts_with($algorithm->value, 'RS')
            ? openssl_sign($input, $signature, $key, $hash)
            : openssl_private_encrypt(self::pss($hash, $input, intdiv(self::bits($key) + 7, 8)), $signature, $key, OPENSSL_NO_PADDING);

        return $signed && \is_string($signature) ? $signature : throw Unsigned::refused();
    }

    /** How many bits the modulus of the RSA key `key` has. */
    private static function bits(OpenSSLAsymmetricKey $key): int
    {
        $details = openssl_pkey_get_details($key);
        $bits = \is_array($details) ? $details['bits'] ?? 0 : 0;

        return \is_int($bits) ? $bits : 0;
    }

    /**
     * The encoded message of RSASSA-PSS (RFC 8017, section 9.1.1) for a key of `length` bytes, with
     * MGF1 over the same hash and a salt as long as the hash, as RFC 7518 asks in section 3.5.
     */
    private static function pss(#[SensitiveParameter] string $hash, #[SensitiveParameter] string $input, int $length): string
    {
        $digest = hash($hash, $input, true);
        $salt = random_bytes(\strlen($digest));
        $h = hash($hash, str_repeat("\0", 8) . $digest . $salt, true);
        $db = str_repeat("\0", $length - 2 * \strlen($digest) - 2) . "\x01" . $salt;
        $mask = '';
        for ($counter = 0; \strlen($mask) < \strlen($db); ++$counter) {
            $mask .= hash($hash, $h . pack('N', $counter), true);
        }
        $masked = $db ^ substr($mask, 0, \strlen($db));
        // The first bit of the message is cleared, so it is a number below the modulus.
        $masked[0] = \chr(\ord($masked[0]) & 0x7F);

        return $masked . $h . "\xbc";
    }

    /**
     * @param array<string, string> $key
     *
     * @throws Unsigned
     */
    private static function ecdsa(#[SensitiveParameter] string $hash, #[SensitiveParameter] array $key, #[SensitiveParameter] string $curve, #[SensitiveParameter] string $input): string
    {
        [$name, $length] = self::CURVES[$curve];
        $numbers = ['x' => self::bytes($key['x']), 'y' => self::bytes($key['y']), 'd' => self::bytes($key['d'])];
        $made = array_all($numbers, static fn(string $number): bool => \strlen($number) === $length)
            ? openssl_pkey_new(['ec' => ['curve_name' => $name, ...$numbers]])
            : false;
        $der = '';
        if ($made === false || !openssl_sign($input, $der, $made, $hash) || !\is_string($der)) {
            throw Unsigned::refused();
        }
        // A key whose public half is not its own is refused, as it would sign what no one checks:
        // OpenSSL takes the halves as they are given.
        $public = openssl_pkey_new(['ec' => ['curve_name' => $name, 'x' => $numbers['x'], 'y' => $numbers['y']]]);
        if ($public === false || openssl_verify($input, $der, $public, $hash) !== 1) {
            throw Unsigned::refused();
        }

        return self::raw($der, $length);
    }

    /** The two numbers of the DER signature `der`, side by side, each `length` bytes long. */
    private static function raw(#[SensitiveParameter] string $der, int $length): string
    {
        // A sequence of two integers, each short enough that its length is one byte.
        $at = 2;
        $raw = '';
        for ($number = 0; $number < 2; ++$number) {
            $size = \ord($der[$at + 1]);
            $raw .= str_pad(ltrim(substr($der, $at + 2, $size), "\0"), $length, "\0", STR_PAD_LEFT);
            $at += 2 + $size;
        }

        return $raw;
    }

    /**
     * @param array<string, string> $key
     *
     * @throws Unsigned
     */
    private static function ed25519(#[SensitiveParameter] array $key, #[SensitiveParameter] string $input): string
    {
        $seed = self::bytes($key['d']);
        if (\strlen($seed) !== SODIUM_CRYPTO_SIGN_SEEDBYTES) {
            throw Unsigned::refused();
        }
        $pair = sodium_crypto_sign_seed_keypair($seed);
        // A key whose public half is not its own is refused, as it would sign what no one checks.
        if (!hash_equals(sodium_crypto_sign_publickey($pair), self::bytes($key['x']))) {
            throw Unsigned::refused();
        }

        return sodium_crypto_sign_detached($input, sodium_crypto_sign_secretkey($pair));
    }
}
