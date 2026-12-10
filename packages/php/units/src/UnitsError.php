<?php

declare(strict_types=1);

namespace Lunarlight\Units;

use RuntimeException;

/**
 * Why a text is not a size.
 *
 * It is the kind of fault and nothing else: it holds nothing of the text, so it may be printed
 * wherever the text may not.
 */
final class UnitsError extends RuntimeException
{
    /** @internal */
    public function __construct(
        /** What is wrong. */
        public readonly Reason $reason,
        /**
         * Where a unit there is not is a slip of a symbol, as `MBB` is of `MB`, that symbol. It is one
         * of the units' own symbols, so the error still holds nothing of the text.
         */
        public readonly ?string $meant = null,
    ) {
        parent::__construct($meant === null ? $reason->says() : $reason->says() . self::meantSays($meant));
    }

    /** What follows the words of {@see Reason::Unit} where it names the symbol the unit most likely meant. */
    public static function meantSays(string $meant): string
    {
        return "; did you mean `{$meant}`?";
    }

    /** What is wrong, in `snake_case`: the name of the {@see UnitsError::reason()}, the same in every language. */
    public function kind(): string
    {
        return $this->reason->value;
    }

    /** What is wrong. */
    public function reason(): Reason
    {
        return $this->reason;
    }
}
