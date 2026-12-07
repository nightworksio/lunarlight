<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use SensitiveParameter;

/**
 * What an expression is.
 *
 * @internal
 */
final class Found
{
    /**
     * @param ?Resolved $value nothing, when there is no value
     * @param ?string $id its `u:id`
     * @param ?string $direction `ltr` or `rtl`, when it is known which way it is read
     * @param bool $directed whether the message itself says which way that is
     * @param list<Mistake> $errors
     * @param list<string> $from the declared variables it is made of
     */
    public function __construct(
        public ?Resolved $value = null,
        #[SensitiveParameter]
        public ?string $id = null,
        #[SensitiveParameter]
        public ?string $direction = null,
        public bool $directed = false,
        #[SensitiveParameter]
        public array $errors = [],
        #[SensitiveParameter]
        public array $from = [],
    ) {}
}
