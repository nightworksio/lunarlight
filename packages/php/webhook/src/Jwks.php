<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use Lunarlight\Webhook\Internal\Json;
use Lunarlight\Webhook\Internal\Rsa;
use Lunarlight\Webhook\Internal\Text;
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
    /** @param list<array<mixed>> $keys */
    private function __construct(#[SensitiveParameter] private array $keys) {}

    /**
     * The keys in `json`, as the issuer publishes them.
     *
     * @throws Refused where it is not a JSON object with a list of `keys`
     */
    public static function read(#[SensitiveParameter] string $json): self
    {
        $keys = Json::read($json)['keys'] ?? null;

        return \is_array($keys) && array_is_list($keys)
            ? new self(array_values(array_filter($keys, \is_array(...))))
            : throw new Refused(Reason::UnusableKey);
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
        $key = array_find($this->keys, static fn(array $key): bool => ($key['kid'] ?? null) === $id)
            ?? throw new Refused(Reason::UnknownKey);
        if (Json::text($key, 'kty') !== 'RSA'
            || (Json::text($key, 'alg') ?? $algorithm) !== $algorithm
            || (Json::text($key, 'use') ?? 'sig') !== 'sig'
        ) {
            throw new Refused(Reason::Algorithm);
        }

        return Rsa::pem(
            Text::unbase64url(Json::text($key, 'n') ?? '') ?? '',
            Text::unbase64url(Json::text($key, 'e') ?? '') ?? '',
        ) ?? throw new Refused(Reason::UnusableKey);
    }
}
