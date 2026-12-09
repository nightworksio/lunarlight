<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use Lunarlight\Bytes\Lists;
use SensitiveParameter;

/**
 * A JSON Pointer (RFC 6901): the tokens on the way to a value, each a key of an object or an index
 * of an array, held as they read once their escapes are undone, as the Rust crate's `Pointer` holds
 * them. The empty pointer names the whole document.
 */
final readonly class Pointer
{
    /** @param list<string> $parts */
    private function __construct(#[SensitiveParameter] private array $parts) {}

    /** The pointer to the whole document. */
    public static function root(): self
    {
        return new self([]);
    }

    /**
     * `text` read as a pointer, within `limits`: empty, or each token after a `/`, a `~` written `~0`
     * and a `/` within a token `~1`.
     *
     * @throws PointerError where it is longer or deeper than `limits` take, does not start with `/`,
     *                      or holds a `~` followed by neither `0` nor `1`
     */
    public static function parse(#[SensitiveParameter] string $text, Limits $limits = new Limits()): self
    {
        if (\strlen($text) > $limits->mostBytes()) {
            throw new PointerError(PointerKind::TooLong, $limits->mostBytes());
        }
        if ($text === '') {
            return self::root();
        }
        if ($text[0] !== '/') {
            throw new PointerError(PointerKind::Rooted, 0);
        }
        $tokens = [];
        $at = 1;
        foreach (explode('/', substr($text, 1)) as $written) {
            if (\count($tokens) === $limits->mostDepth()) {
                throw new PointerError(PointerKind::TooDeep, $at - 1);
            }
            if (preg_match('/~(?![01])/', $written, $broken, PREG_OFFSET_CAPTURE) === 1) {
                throw new PointerError(PointerKind::Escape, $at + $broken[0][1]);
            }
            $tokens[] = strtr($written, ['~1' => '/', '~0' => '~']);
            $at += \strlen($written) + 1;
        }

        return new self($tokens);
    }

    /** The pointer one token deeper: `token` is a key or an index, as it reads. */
    public function child(#[SensitiveParameter] string $token): self
    {
        return new self([...$this->parts, $token]);
    }

    /**
     * The tokens, from the outermost, as they read.
     *
     * @return list<string>
     */
    public function tokens(): array
    {
        return $this->parts;
    }

    /** Whether it names the whole document. */
    public function isRoot(): bool
    {
        return $this->parts === [];
    }

    /** The pointer as RFC 6901 writes it, each token escaped. */
    public function written(): string
    {
        return implode('', Lists::map(
            static fn(#[SensitiveParameter] string $token): string => '/' . strtr($token, ['~' => '~0', '/' => '~1']),
            $this->parts,
        ));
    }

    /** @return array{tokens: int} */
    public function __debugInfo(): array
    {
        return ['tokens' => \count($this->parts)];
    }
}
