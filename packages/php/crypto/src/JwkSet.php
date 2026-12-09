<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use LogicException;
use Lunarlight\Crypto\Internal\Json;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * The keys of a JWK set (RFC 7517), as an issuer publishes them.
 *
 * A member of a type, a curve or a form that is not read here, or one without a member its type
 * needs or with a value out of range, is passed over, as RFC 7517 (section 5) asks, so one new key
 * in a set does not stop the others from being found. {@see JwkSet::skipped()} counts them, and
 * {@see JwkSet::skips()} says whether one of them named itself by an id: a token that names such a
 * key names one that cannot be used, and not one to fetch the set again for. The set is still
 * bounded: what is passed over counts towards the most keys it holds.
 *
 * A set may hold private and shared keys, so a dump shows how many keys it holds and none of them,
 * nor the text it was read from, and it is not serialised.
 */
final readonly class JwkSet
{
    /** The most bytes of JSON a set is read from, unless the caller says otherwise: 256 KiB. */
    public const int MOST_BYTES = 256 * 1024;

    /** The most keys a set holds, unless the caller says otherwise. */
    public const int MOST_KEYS = 64;

    /**
     * @param list<Jwk> $keys
     * @param list<?string> $skipped the `kid` of each member that was passed over, where it wrote one
     * @param SensitiveParameterValue $json the text the set was read from, which may hold a private
     *                                      key, where neither `var_export` nor a cast to an array reads it
     */
    private function __construct(
        #[SensitiveParameter]
        private array $keys,
        #[SensitiveParameter]
        private array $skipped,
        private SensitiveParameterValue $json,
    ) {}

    /**
     * The keys of the set `json` holds, within `bytes` bytes and `keys` keys.
     *
     * @throws KeyError of {@see Reason::TooLarge} where `json` passes a limit, and of
     *                  {@see Reason::Json} where it is not a JSON object with a list of `keys`
     */
    public static function read(
        #[SensitiveParameter]
        string $json,
        int $bytes = self::MOST_BYTES,
        int $keys = self::MOST_KEYS,
    ): self {
        if (\strlen($json) > $bytes) {
            throw new KeyError(Reason::TooLarge);
        }
        $listed = Json::object($json)['keys'] ?? null;
        if (!\is_array($listed) || !array_is_list($listed) || !Json::listed($json, 'keys')) {
            throw new KeyError(Reason::Json);
        }
        if (\count($listed) > $keys) {
            throw new KeyError(Reason::TooLarge);
        }
        $read = [];
        $skipped = [];
        // A member that is a list holds no `kty`, and is passed over as a value of another type is.
        foreach ($listed as $member) {
            try {
                $read[] = \is_array($member) ? Jwk::object($member, null) : throw new KeyError(Reason::Json);
            } catch (KeyError) {
                $id = \is_array($member) ? $member['kid'] ?? null : null;
                $skipped[] = \is_string($id) ? $id : null;
            }
        }

        return new self($read, $skipped, new SensitiveParameterValue($json));
    }

    /** The first key whose `kid` is `id`. */
    public function find(#[SensitiveParameter] string $id): ?Jwk
    {
        return array_find($this->keys, static fn(Jwk $key): bool => $key->id() === $id);
    }

    /**
     * Every key that was read, in the order of the set.
     *
     * @return list<Jwk>
     */
    public function keys(): array
    {
        return $this->keys;
    }

    /** The one key that was read, where the set holds exactly one. */
    public function only(): ?Jwk
    {
        return \count($this->keys) === 1 ? $this->keys[0] : null;
    }

    /** How many keys of the set were passed over. */
    public function skipped(): int
    {
        return \count($this->skipped);
    }

    /** Whether a member the set passed over has the `kid` `id`. */
    public function skips(#[SensitiveParameter] string $id): bool
    {
        return \in_array($id, $this->skipped, true);
    }

    /**
     * The text the set was read from, which an extension that carries the keys' reader reads again.
     * A set may hold private keys, so its text leaves only through a method whose name says it does.
     */
    public function exposeJson(): string
    {
        /** @var string */
        return $this->json->getValue();
    }

    /**
     * What a dump shows: how many keys were read and passed over, and never a key.
     *
     * @return array<string, int>
     */
    public function __debugInfo(): array
    {
        return ['keys' => \count($this->keys), 'skipped' => \count($this->skipped)];
    }

    /**
     * A set is not serialised: it may hold a private or a shared key, and the text it was read from.
     *
     * @return never
     */
    public function __serialize(): array
    {
        throw new LogicException('a JWK set is not serialised: it may hold a private key');
    }

    /**
     * Nor is one made from a serialised text, which could say anything at all.
     *
     * @param array<mixed> $data
     */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('a JWK set is not made from a serialised text');
    }
}
