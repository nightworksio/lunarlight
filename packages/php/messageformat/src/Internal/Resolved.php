<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use SensitiveParameter;

/**
 * A value, and what it is as a part of a message.
 *
 * @internal
 */
final readonly class Resolved
{
    /**
     * @param string|Decimal|list<string> $value the value another function is given: text, a
     *                                           number, or a list
     * @param array<string, string> $options the options another function is given with it, in
     *                                       the order of their names
     * @param string $text how it is written, or its error where it only chooses
     * @param ?string $textError the error of a value that cannot be written
     * @param ?list<string> $chooses the keys of the variants it chooses, best first, and none
     *                               for a value nothing can be chosen by
     * @param ?string $direction `ltr` or `rtl`, when it is known which way the text is read
     * @param list<string> $errors what is wrong, though there is an answer
     */
    public function __construct(
        #[SensitiveParameter]
        public string|Decimal|array $value,
        #[SensitiveParameter]
        public string $text,
        #[SensitiveParameter]
        public ?string $textError = null,
        #[SensitiveParameter]
        public array $options = [],
        #[SensitiveParameter]
        public ?array $chooses = null,
        #[SensitiveParameter]
        public ?string $direction = null,
        #[SensitiveParameter]
        public array $errors = [],
    ) {}
}
