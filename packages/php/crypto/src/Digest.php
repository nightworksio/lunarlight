<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use Override;
use SensitiveParameter;
use Stringable;
use ValueError;

/**
 * A SHA-256, of a tag and its parts as {@see Parts} framed them or of bytes as they are
 * ({@see of}), written as hex whole or half, and read as a bucket with no modulo bias.
 */
final readonly class Digest implements Stringable
{
    /** The bytes of a digest: SHA-256's 32. */
    public const int LENGTH = 32;

    /** One more than the largest 32-bit word. */
    private const int WORDS = 0x1_0000_0000;

    private function __construct(#[SensitiveParameter] public string $bytes) {}

    /**
     * The SHA-256 of `bytes` as they are, with no tag and no framing: the digest of one whole text
     * or file, such as a body a header carries the digest of.
     */
    public static function of(#[SensitiveParameter] string $bytes): self
    {
        return new self(hash('sha256', $bytes, true));
    }

    /** The digest whose 32 bytes are `bytes`, such as one kept as bytes. */
    public static function fromBytes(#[SensitiveParameter] string $bytes): self
    {
        if (\strlen($bytes) !== self::LENGTH) {
            throw new ValueError('a digest is 32 bytes, not ' . \strlen($bytes));
        }

        return new self($bytes);
    }

    /** The digest as 64 lower-case hexadecimal digits. */
    public function hex(): string
    {
        return bin2hex($this->bytes);
    }

    /** Its first 16 bytes as 32 lower-case hexadecimal digits, the first half of {@see hex}. */
    public function halfHex(): string
    {
        return bin2hex(substr($this->bytes, 0, intdiv(self::LENGTH, 2)));
    }

    #[Override]
    public function __toString(): string
    {
        return $this->hex();
    }

    /**
     * The digest read as a number from 0 to `count` - 1 with no bias, as the Rust crate reads it:
     * its eight 32-bit words, most significant byte first, and the first below the largest
     * multiple of `count` within 2^32, by its remainder. Below that multiple every bucket has as
     * many words as every other. Where all eight are past it, the words of the SHA-256 of the
     * digest's bytes are read the same way, and so on; each word is taken with a chance above one
     * half, so the loop ends.
     */
    public function bucket(int $count): int
    {
        if ($count < 1 || $count >= self::WORDS) {
            throw new ValueError("a count of buckets is from 1 to 4294967295, not {$count}");
        }
        $limit = self::WORDS - self::WORDS % $count;
        $digest = $this->bytes;
        while (true) {
            // The digest is 32 bytes, so the eight words are always there to unpack.
            /** @var array<int, int> $words */
            $words = unpack('N8', $digest);
            foreach ($words as $word) {
                if ($word < $limit) {
                    return $word % $count;
                }
            }
            $digest = hash('sha256', $digest, true);
        }
    }
}
