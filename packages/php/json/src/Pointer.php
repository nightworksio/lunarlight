<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use Lunarlight\Bytes\Lists;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * A JSON Pointer (RFC 6901): the tokens on the way to a value, each a key of an object or an index
 * of an array, held as they read once their escapes are undone, as the Rust crate's `Pointer` holds
 * them. The empty pointer names the whole document.
 *
 * A dump shows its tokens by their count alone: they are held in a `SensitiveParameterValue`, so
 * neither `var_export`, a cast to an array nor `json_encode` reads them, and a pointer is not
 * serialised.
 */
final readonly class Pointer
{
    /** The tokens, out of every dump's reach. */
    private SensitiveParameterValue $parts;

    /** @param list<string> $parts */
    private function __construct(#[SensitiveParameter] array $parts)
    {
        $this->parts = new SensitiveParameterValue($parts);
    }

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
        return new self([...$this->tokens(), $token]);
    }

    /**
     * The tokens, from the outermost, as they read.
     *
     * @return list<string>
     */
    public function tokens(): array
    {
        /** @var list<string> */
        return $this->parts->getValue();
    }

    /** Whether it names the whole document. */
    public function isRoot(): bool
    {
        return $this->tokens() === [];
    }

    /** The pointer as RFC 6901 writes it, each token escaped. */
    public function written(): string
    {
        return implode('', Lists::map(
            static fn(#[SensitiveParameter] string $token): string => '/' . strtr($token, ['~' => '~0', '/' => '~1']),
            $this->tokens(),
        ));
    }

    /** @return array{tokens: int} */
    public function __debugInfo(): array
    {
        return ['tokens' => \count($this->tokens())];
    }
}
