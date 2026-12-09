<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use Exception;
use SensitiveParameter;

/**
 * Something that is wrong with a message, and where it is in its text. It is thrown while a
 * message is read, where the reader goes on after it, and kept everywhere else.
 *
 * @internal
 */
final class Mistake extends Exception
{
    /** What each kind says, but a syntax error, which says what should be there. */
    private const array WORDS = [
        'too_long' => 'the message is too long',
        'too_deep' => 'there are over 32 messages within each other',
        'variant_key_mismatch' => 'the variant does not have one key for each selector',
        'missing_fallback_variant' => 'no variant is there for every other value',
        'missing_selector_annotation' => 'nothing says how to choose by this variable',
        'duplicate_declaration' => 'the variable was declared or used before',
        'duplicate_option_name' => 'the option is there twice',
        'duplicate_variant' => 'another variant has the same keys',
        'unresolved_variable' => 'there is no value for the variable',
        'unknown_function' => 'there is no such function',
        'bad_selector' => 'nothing can be chosen by this value',
        'bad_operand' => 'the function cannot take this value',
        'bad_option' => 'the function cannot take these options',
        'bad_variant_key' => 'the key is neither a number nor a plural category',
        'unsupported_operation' => 'the function cannot do what its options ask',
        'too_many_calls' => "the message calls the application's functions over 64 times",
    ];

    /**
     * The kinds a function may answer with: every one but a syntax error, which is the reader's alone,
     * and too many calls, which is the formatter's, as a function that answered it would read as the
     * bound on calls.
     */
    public const array KINDS = [
        'too_long', 'too_deep', 'variant_key_mismatch', 'missing_fallback_variant', 'missing_selector_annotation',
        'duplicate_declaration', 'duplicate_option_name', 'duplicate_variant', 'unresolved_variable',
        'unknown_function', 'bad_selector', 'bad_operand', 'bad_option', 'bad_variant_key', 'unsupported_operation',
    ];

    /**
     * @param string $kind its name in every language, in `snake_case`
     * @param ?string $expected what should be here, for a syntax error
     */
    public function __construct(
        public readonly string $kind,
        public readonly int $start,
        public readonly int $end,
        #[SensitiveParameter]
        public readonly ?string $expected = null,
    ) {
        $reason = $expected === null ? self::WORDS[$kind] : "{$expected} should be here";
        parent::__construct("{$reason} (at byte {$start})");
    }

    public static function syntax(#[SensitiveParameter] string $expected, int $start, int $end): self
    {
        return new self('syntax_error', $start, $end, $expected);
    }

    /** Whether it says what `other` says, of the same place. */
    public function same(self $other): bool
    {
        return [$this->kind, $this->expected, $this->start, $this->end]
            === [$other->kind, $other->expected, $other->start, $other->end];
    }

    /** @return array{end: int, kind: string, start: int} its kind and its place, by name in order */
    public function written(): array
    {
        return ['end' => $this->end, 'kind' => $this->kind, 'start' => $this->start];
    }
}
