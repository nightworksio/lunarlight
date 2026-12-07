<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use Lunarlight\Locale\Tag;
use SensitiveParameter;

/**
 * What a function is given.
 *
 * @internal
 */
final readonly class Call
{
    /**
     * @param ?Resolved $operand the value, if there is one, as the function before this left it
     * @param array<string, string> $options its options, in the order of their names
     * @param list<string> $variable the names of the options that are not written in the
     *                               message itself but have the value of a variable, in order
     */
    public function __construct(
        public Tag $locale,
        public ?Resolved $operand,
        #[SensitiveParameter]
        public array $options,
        #[SensitiveParameter]
        public array $variable,
    ) {}
}
