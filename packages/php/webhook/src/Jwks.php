<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use Lunarlight\Bytes\Extension;
use Lunarlight\Crypto\Base64Url;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Native\Webhook\Jwks as NativeJwks;
use Lunarlight\Webhook\Internal\Json;
use Lunarlight\Webhook\Internal\Rsa;
use SensitiveParameter;

/**
 * An issuer's public keys.
 *
 * They are the caller's to fetch and keep. They change every few weeks, so
 * {@see Reason::UnknownKey} is the sign to fetch them again, and not more than once in a while:
 * anyone can name a key that does not exist.
 */
final readonly class Jwks
{
    /**
     * @param list<mixed>|string $keys the keys, or where the extension read them, the text they
     *                                 are in: the package reads it only once it has to check a
     *                                 token itself
     */
    private function __construct(#[SensitiveParameter] private array|string $keys, private ?NativeJwks $native = null) {}

    /**
     * The keys in `json`, as the issuer publishes them.
     *
     * @throws Refused where it is not a JSON object with a list of `keys`
     */
    public static function read(#[SensitiveParameter] string $json): self
    {
        return Extension::answers('webhook') ? new self($json, NativeJwks::read($json)) : new self(self::keys($json));
    }

    /**
     * @return list<mixed>
     *
     * @throws Refused
     */
    private static function keys(#[SensitiveParameter] string $json): array
    {
        $keys = Json::read($json)['keys'] ?? null;

        return \is_array($keys) && array_is_list($keys) ? $keys : throw new Refused(Reason::UnusableKey);
    }

    /** @internal The extension's own, where it read the keys. */
    public function native(): ?NativeJwks
    {
        return $this->native;
    }

    /**
     * The key `id`, as OpenSSL reads one, where there is one and it is for `algorithm`.
     *
     * @internal
     *
     * @throws Refused
     */
    public function pem(#[SensitiveParameter] string $id, string $algorithm): string
    {
        return self::rsa($this->typed($id, $algorithm));
    }

    /**
     * The key `id` names, or with no id the only key there is, where it is of the type `algorithm`
     * is checked with, and says it is for no other algorithm and no other use.
     *
     * @internal
     *
     * @return array<mixed>
     *
     * @throws Refused
     */
    public function typed(#[SensitiveParameter] ?string $id, string $algorithm): array
    {
        $keys = \is_string($this->keys) ? self::keys($this->keys) : $this->keys;
        $found = $id === null
            ? (\count($keys) === 1 ? $keys : [])
            : array_values(array_filter(
                $keys,
                static fn(mixed $key): bool => \is_array($key) && ($key['kid'] ?? null) === $id,
            ));
        if ($found === []) {
            throw new Refused(Reason::UnknownKey);
        }
        $key = \is_array($found[0]) ? $found[0] : [];
        [$type, $curve] = $algorithm === 'EdDSA' ? ['OKP', 'Ed25519'] : ['RSA', null];
        if (Json::text($key, 'kty') !== $type
            || ($curve !== null && Json::text($key, 'crv') !== $curve)
            || (Json::text($key, 'alg') ?? $algorithm) !== $algorithm
            || (Json::text($key, 'use') ?? 'sig') !== 'sig'
        ) {
            throw new Refused(Reason::Algorithm);
        }

        return $key;
    }

    /**
     * The RSA key `key` writes, as OpenSSL reads one, where it is one worth checking with. Leading
     * zero bytes add no bits, and the key is measured without them: a short key padded with zeros
     * is still short.
     *
     * @internal
     *
     * @param array<mixed> $key
     *
     * @throws Refused
     */
    public static function rsa(#[SensitiveParameter] array $key): string
    {
        $modulus = Base64Url::decoded(Json::text($key, 'n') ?? '');
        $exponent = Base64Url::decoded(Json::text($key, 'e') ?? '');
        try {
            $read = $modulus === null || $exponent === null ? null : PublicKey::rsa($modulus, $exponent);
        } catch (KeyError) {
            $read = null;
        }

        return $read !== null && Rsa::takes($read) ? $read->toPem() : throw new Refused(Reason::UnusableKey);
    }

    /**
     * The Ed25519 key `key` writes. Whether its 32 bytes are a point worth checking with is the
     * signature check's to say, which refuses one that fits more than one message.
     *
     * @internal
     *
     * @param array<mixed> $key
     *
     * @throws Refused
     */
    public static function ed25519(#[SensitiveParameter] array $key): PublicKey
    {
        try {
            return PublicKey::ed25519(Base64Url::decoded(Json::text($key, 'x') ?? '') ?? '');
        } catch (KeyError) {
            throw new Refused(Reason::UnusableKey);
        }
    }
}
