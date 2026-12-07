<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use Exception;
use SensitiveParameter;

/**
 * Something that is wrong with a `Plural-Forms` header, and where it is: in bytes of the text
 * that was read. What is missing has the empty place after the last byte.
 *
 * @internal
 */
final class FormsMistake extends Exception
{
    private const array WORDS = [
        'too_long' => 'the plural forms are longer than 1024 bytes',
        'too_many' => 'the expression has more than 256 nodes',
        'too_deep' => 'more than 32 parentheses, `!` and `?` are open at once',
        'too_large' => 'the number is too large',
        'forms_out_of_range' => 'nplurals is not from 1 to 6',
        'unknown_field' => 'the field is neither nplurals nor plural',
        'duplicate_field' => 'the field is there twice',
        'missing_nplurals' => 'nplurals is missing',
        'missing_plural' => 'plural is missing',
    ];

    /** @param ?string $expected what should be here, for a syntax error */
    public function __construct(
        public readonly string $kind,
        public readonly int $start,
        public readonly int $end,
        #[SensitiveParameter]
        ?string $expected = null,
    ) {
        $reason = $expected === null ? self::WORDS[$kind] : "{$expected} should be here";
        parent::__construct("{$reason} (at byte {$start})");
    }
}
