<?php

declare(strict_types=1);

namespace Lunarlight\Redact;

use SensitiveParameter;
use Stringable;

/**
 * Where two values first differ, as JSON Pointers (RFC 6901), as {@see Alike} finds it.
 *
 * The first points into the values. Where the difference is inside a text that holds JSON in
 * both, the next points into that document, and so on. It says where and never what, so it can
 * be shown wherever the values cannot.
 */
final readonly class Difference implements Stringable
{
    /**
     * @param list<string> $pointers each pointer, the first into the values and each next one
     *                               into the document the text at the one before holds
     */
    public function __construct(#[SensitiveParameter] public array $pointers) {}

    /** Where in the values: the text that holds a document, where the difference is inside one. */
    public function pointer(): string
    {
        return $this->pointers[0] ?? '';
    }

    public function __toString(): string
    {
        $said = array_map(
            static fn(int $at, #[SensitiveParameter] string $pointer): string => $at === 0
                ? "the values differ at \"{$pointer}\""
                : ", in the JSON it holds at \"{$pointer}\"",
            array_keys($this->pointers),
            $this->pointers,
        );

        return implode('', $said);
    }
}
