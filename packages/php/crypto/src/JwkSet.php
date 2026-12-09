<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use SensitiveParameter;
use stdClass;

/**
 * The keys of a JWK set (RFC 7517), as an issuer publishes them.
 *
 * A member of a type, a curve or a form that is not read here, or one without a member its type
 * needs or with a value out of range, is passed over, as RFC 7517 (section 5) asks, so one new key
 * in a set does not stop the others from being found. {@see JwkSet::skipped()} counts them, and
 * {@see JwkSet::skips()} says whether one of them named itself by an id: a token that names such a
 * key names one that cannot be used, and not one to fetch the set again for. The set is still
 * bounded: what is passed over counts towards the most keys it holds.
 */
final readonly class JwkSet
{
    /** The most bytes of JSON a set is read from, unless the caller says otherwise: 256 KiB. */
    public const int MOST_BYTES = 256 * 1024;

    /** The most keys a set holds, unless the caller says otherwise. */
    public const int MOST_KEYS = 64;

    /**
     * The most lists and objects one may be within, as the Rust crate reads JSON, and one more, as
     * `json_decode` counts.
     */
    private const int DEPTH = 128;

    /**
     * @param list<Jwk> $keys
     * @param list<?string> $skipped the `kid` of each member that was passed over, where it wrote one
     * @param string $json the text the set was read from
     */
    private function __construct(
        #[SensitiveParameter]
        private array $keys,
        #[SensitiveParameter]
        private array $skipped,
        #[SensitiveParameter]
        private string $json,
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
        $set = json_decode($json, false, self::DEPTH);
        $listed = $set instanceof stdClass ? ($set->keys ?? null) : null;
        if (!\is_array($listed)) {
            throw new KeyError(Reason::Json);
        }
        if (\count($listed) > $keys) {
            throw new KeyError(Reason::TooLarge);
        }
        $read = [];
        $skipped = [];
        foreach ($listed as $member) {
            if (!$member instanceof stdClass) {
                $skipped[] = null;
                continue;
            }
            $object = (array) $member;
            try {
                $read[] = Jwk::object($object, null);
            } catch (KeyError) {
                $id = $object['kid'] ?? null;
                $skipped[] = \is_string($id) ? $id : null;
            }
        }

        return new self($read, $skipped, $json);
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

    /** @internal The text the set was read from, which the extension reads again. */
    public function json(): string
    {
        return $this->json;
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
}
