<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use SensitiveParameter;

/**
 * A message that was read, and that has nothing wrong with it.
 *
 * The tree is that of MF2, with one addition: a pattern may choose between variants anywhere
 * in it, because one of MF1 does. What MF1 asks for is written as the functions of MF2 that do
 * it, and what has no such function is in the namespace `icu`.
 *
 * @internal
 */
final readonly class Tree
{
    /** The longest message that is read, in bytes. */
    public const int MOST_BYTES = 65_536;

    /**
     * @param list<Declaration> $declarations
     * @param list<Text|Expression|Markup|Select> $pattern
     */
    private function __construct(
        public bool $mf2,
        #[SensitiveParameter]
        public array $declarations,
        #[SensitiveParameter]
        public array $pattern,
    ) {}

    /**
     * Reads a message, in MF2 or else MF1.
     *
     * @return self|list<Mistake> the message, or everything that is wrong with it, in the order
     *                            it is written: reading goes on after an error. What the whole
     *                            message means is only looked at when all of it could be read.
     */
    public static function parse(#[SensitiveParameter] string $text, bool $mf2): self|array
    {
        if (\strlen($text) > self::MOST_BYTES) {
            return [new Mistake('too_long', 0, \strlen($text))];
        }
        [$declarations, $pattern, $errors] = $mf2 ? Mf2::parse($text) : [[], ...Mf1::parse($text)];
        if ($errors !== []) {
            return $errors;
        }
        $errors = Valid::check($declarations, $pattern);

        return $errors === [] ? new self($mf2, $declarations, $pattern) : $errors;
    }
}
