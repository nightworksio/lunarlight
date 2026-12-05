<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use DateTimeImmutable;
use DateTimeInterface;
use Lunarlight\Webhook\Internal\Algorithm;
use Lunarlight\Webhook\Internal\Claim;
use Lunarlight\Webhook\Internal\Delivery;
use Lunarlight\Webhook\Internal\Headers;
use Lunarlight\Webhook\Internal\Text;
use SensitiveParameter;

/**
 * Whether a delivery is from the vendor it says it is from.
 *
 * ```php
 * $webhook = new Verifier(Vendor::Stripe, $secret);
 * $webhook->verify(getallheaders(), file_get_contents('php://input'));
 * ```
 */
final readonly class Verifier
{
    private Scheme $scheme;

    /** @var list<Key> */
    private array $keys;

    /**
     * @param Key|string ...$keys the keys that are active now. More than one, because a key is
     *                            replaced without refusing a delivery only when the old and the new
     *                            one are both accepted for a while.
     */
    public function __construct(Vendor|Scheme $vendor, #[SensitiveParameter] Key|string ...$keys)
    {
        $this->scheme = $vendor instanceof Vendor ? $vendor->scheme() : $vendor;
        $this->keys = array_map(
            static fn(#[SensitiveParameter] Key|string $key): Key => \is_string($key) ? new Key($key) : $key,
            array_values($keys),
        );
    }

    /**
     * What was proven of a delivery, which is not the same for every vendor: see {@see Proof}.
     *
     * @param array<array<?string>|string> $headers each header's value, or its values, by its name
     * @param string $body the body as it was received, byte for byte. One that a framework parsed and
     *                     wrote out again is another body, and is refused.
     * @param ?Sent $sent how it was sent, for a vendor that signs that
     * @param ?DateTimeInterface $now when the delivery was received, which is not when a queue got to
     *                                it. This moment, where it is left out.
     *
     * @throws Refused why the delivery is refused
     */
    public function verify(
        #[SensitiveParameter]
        array $headers,
        #[SensitiveParameter]
        string $body,
        ?Sent $sent = null,
        ?DateTimeInterface $now = null,
    ): Verified {
        $delivery = new Delivery($this->scheme, $headers, $body, $sent);
        if ($this->keys === []) {
            throw new Refused(Reason::NoKey);
        }
        if ($delivery->unaddressed()) {
            throw new Refused(Reason::Unaddressed);
        }
        $claim = $delivery->claim();
        if ($delivery->anotherBody()) {
            throw new Refused(Reason::WrongSignature);
        }
        [$algorithm, $keys] = $this->chosen($headers);
        $refused = Reason::WrongSignature;
        foreach ($keys as $key) {
            $content = $delivery->content($claim, $key);
            $secret = $this->secret($key);
            if ($content === null || $secret === '') {
                $refused = Reason::UnusableKey;
                continue;
            }
            // Not `array_any()`: a stack trace shows what a closure holds.
            foreach ($claim->signatures as $signature) {
                if (self::holds($algorithm, $secret, $content, $signature)) {
                    return $this->verified($algorithm, $claim, $content, $now ?? new DateTimeImmutable());
                }
            }
        }

        throw new Refused($refused);
    }

    /** The time is judged once it is known to be the vendor's, so a refusal for it always means a clock
     * or a replay. */
    private function verified(
        Algorithm $algorithm,
        #[SensitiveParameter]
        Claim $claim,
        #[SensitiveParameter]
        string $content,
        DateTimeInterface $now,
    ): Verified {
        $until = null;
        if ($claim->at !== null && $this->scheme->time !== null) {
            $tolerance = $this->scheme->time->tolerance;
            $micros = $now->getTimestamp() * 1_000_000 + (int) $now->format('u');
            if (abs($micros - $claim->at) > $tolerance * 1_000_000) {
                throw new Refused(Reason::OutsideTolerance);
            }
            $until = DateTimeImmutable::createFromTimestamp($claim->at / 1_000_000 + $tolerance);
        }
        if ($algorithm === Algorithm::Token) {
            return new Verified(Proof::Presented);
        }
        // Without an id, a delivery is known by what was signed and not by its signature: one signed with
        // two keys has two signatures, and sending the other would make it a new delivery.
        $id = $claim->id ?? hash('sha256', $content);

        return new Verified(Proof::Signed, "{$this->scheme->name}:{$id}", $until);
    }

    /**
     * The algorithm, and the keys that may have signed the delivery.
     *
     * A vendor that lets its customer choose them names both in a header. The header is not signed, and
     * it only narrows the choice: the key it names still has to have made the signature.
     *
     * @param array<array<?string>|string> $headers
     *
     * @return array{Algorithm, list<Key>}
     *
     * @throws Refused where no key, or an algorithm nobody knows, is chosen
     */
    private function chosen(#[SensitiveParameter] array $headers): array
    {
        $settings = $this->scheme->settings;
        if ($settings === null) {
            return [$this->scheme->algorithm, $this->keys];
        }
        $algorithm = $this->scheme->algorithm;
        $id = null;
        $written = Headers::maybe($headers, $settings);
        if ($written !== null) {
            $chosen = [];
            foreach (explode(',', $written) as $entry) {
                [$name, $value] = explode('=', trim($entry), 2) + [1 => null];
                if ($value !== null) {
                    $chosen[$name] ??= $value;
                }
            }
            $algorithm = match ($chosen['algorithm'] ?? null) {
                'HMAC_SHA256' => Algorithm::HmacSha256,
                'HMAC_SHA1' => Algorithm::HmacSha1,
                default => throw new Refused(Reason::Algorithm),
            };
            $id = $chosen['key'] ?? null;
        }
        $keys = array_values(array_filter($this->keys, static fn(Key $key): bool => $key->id === $id));

        return $keys === [] ? throw new Refused(Reason::UnknownKey) : [$algorithm, $keys];
    }

    /** The bytes of `key`, or nothing where it is not written as its vendor writes one. Anyone can sign
     * with an empty key, so that is none either. */
    private function secret(Key $key): string
    {
        $written = $key->expose();
        $prefix = $this->scheme->keyPrefix;

        return Text::decoded(
            $this->scheme->key,
            str_starts_with($written, $prefix) ? substr($written, \strlen($prefix)) : $written,
        ) ?? '';
    }

    /** Whether `signature` is `key`'s over `content`, in time that says nothing of where the two differ. */
    private static function holds(
        Algorithm $algorithm,
        #[SensitiveParameter]
        string $key,
        #[SensitiveParameter]
        string $content,
        #[SensitiveParameter]
        string $signature,
    ): bool {
        return match ($algorithm) {
            Algorithm::HmacSha1 => hash_equals(hash_hmac('sha1', $content, $key, true), $signature),
            Algorithm::HmacSha256 => hash_equals(hash_hmac('sha256', $content, $key, true), $signature),
            Algorithm::Ed25519 => self::signed($key, $content, $signature),
            Algorithm::Ed25519OfSha256 => self::signed($key, hash('sha256', $content, true), $signature),
            // The hashes are compared, so not even the length of the key shows.
            Algorithm::Token => hash_equals(hash('sha256', $key, true), hash('sha256', $signature, true)),
        };
    }

    /** Sodium refuses what a lenient verifier accepts: an altered signature, and a key or a point that
     * fits more than one message. */
    private static function signed(
        #[SensitiveParameter]
        string $key,
        #[SensitiveParameter]
        string $content,
        #[SensitiveParameter]
        string $signature,
    ): bool {
        return \strlen($key) === SODIUM_CRYPTO_SIGN_PUBLICKEYBYTES
            && \strlen($signature) === SODIUM_CRYPTO_SIGN_BYTES
            && sodium_crypto_sign_verify_detached($signature, $content, $key);
    }
}
