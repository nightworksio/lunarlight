<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Pcre;
use SensitiveParameter;
use Stringable;

/**
 * The name of one attempt at a change, as an `Idempotency-Key` carries it and as the Rust crate's
 * `IdempotencyKey` holds it, so that a service that receives a request twice carries it out once.
 *
 * It is printable ASCII and spaces, with no space at either end and no `"` first, so that it cannot
 * end the header it travels in and every service reads it as written: a key written bare that
 * started with a quote would be read as a quoted string. It is no credential, so it is shown.
 */
final readonly class IdempotencyKey implements Stringable
{
    /** The header a key travels in. */
    public const string HEADER = 'Idempotency-Key';

    /** The most bytes of a key. */
    public const int MOST_BYTES = 255;

    private function __construct(#[SensitiveParameter] private string $key) {}

    /**
     * `key`, checked.
     *
     * @throws IdempotencyKeyError where it is empty, longer than {@see IdempotencyKey::MOST_BYTES},
     *                             or holds a byte that is not printable ASCII or a space, a space at
     *                             an end or a `"` first, naming the byte it is at
     */
    public static function new(#[SensitiveParameter] string $key): self
    {
        if ($key === '') {
            throw new IdempotencyKeyError(IdempotencyKeyKind::Empty, 0);
        }
        if (\strlen($key) > self::MOST_BYTES) {
            throw new IdempotencyKeyError(IdempotencyKeyKind::TooLong, self::MOST_BYTES);
        }
        // The first byte refused: a space or a `"` first, a byte that is no printable ASCII or a space,
        // or a space last.
        $refused = Pcre::at('/\A[ "]|[^\x20-\x7E]| \z/', $key);
        if ($refused !== null) {
            throw new IdempotencyKeyError(IdempotencyKeyKind::Character, $refused);
        }

        return new self($key);
    }

    /**
     * A key made of sixteen `bytes` drawn at random, written as a version 4 UUID, its version and
     * variant bits set.
     */
    public static function fromRandom(#[SensitiveParameter] string $bytes): self
    {
        \assert(\strlen($bytes) === 16);
        $bytes[6] = \chr((\ord($bytes[6]) & 0x0F) | 0x40);
        $bytes[8] = \chr((\ord($bytes[8]) & 0x3F) | 0x80);

        return new self(vsprintf('%s%s-%s-%s-%s-%s%s%s', str_split(bin2hex($bytes), 4)));
    }

    /**
     * The key `headers` carry, as a service reads it: the one `Idempotency-Key` field, bare or a
     * structured-field string; null where there is none, where there are two, or where it is no key.
     *
     * @param list<array{string, string}> $headers
     */
    public static function read(#[SensitiveParameter] array $headers): ?self
    {
        $sent = array_values(Lists::filter(
            $headers,
            static fn(#[SensitiveParameter] array $header): bool => strcasecmp($header[0], self::HEADER) === 0,
        ));
        if (\count($sent) !== 1) {
            return null;
        }
        $value = trim($sent[0][1], " \t");
        if (str_starts_with($value, '"')) {
            $value = self::unquoted(substr($value, 1));
            if ($value === null) {
                return null;
            }
        }
        try {
            return self::new($value);
        } catch (IdempotencyKeyError) {
            return null;
        }
    }

    /**
     * The rest of a structured-field string after its opening quote, its escapes undone, where it
     * is closed at its end (RFC 9651, section 4.2.5): a `\\` stands only before a `"` or a `\\`. It
     * is read a run at a time, as the crate reads it, where a pattern that repeats a run or an
     * escape counts each against PCRE's limits.
     */
    private static function unquoted(#[SensitiveParameter] string $quoted): ?string
    {
        $unquoted = '';
        $at = 0;
        while (true) {
            $run = strcspn($quoted, '"\\', $at);
            $unquoted .= substr($quoted, $at, $run);
            $at += $run;
            $escaped = ($quoted[$at] ?? '') === '\\' ? $quoted[$at + 1] ?? '' : null;
            if ($escaped !== '"' && $escaped !== '\\') {
                return $escaped === null && $at === \strlen($quoted) - 1 ? $unquoted : null;
            }
            $unquoted .= $escaped;
            $at += 2;
        }
    }

    /** The key, as written. */
    public function asString(): string
    {
        return $this->key;
    }

    /** The key as its header writes it: bare, as every service reads it. */
    public function __toString(): string
    {
        return $this->key;
    }
}
