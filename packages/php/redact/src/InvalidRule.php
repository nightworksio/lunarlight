<?php

declare(strict_types=1);

namespace Lunarlight\Redact;

use InvalidArgumentException;
use Lunarlight\Bytes\Text;

/**
 * Why a redactor could not be made from the rules it was given.
 *
 * Rules are read once, when the redactor is made, so this is the only moment
 * anything here fails: redacting has no error. It carries a marker, a rule's name
 * or a pattern's fault, and never a known value.
 */
final class InvalidRule extends InvalidArgumentException
{
    private function __construct(
        /** The name of the error in every language: `marker`, `pattern` or `known`. */
        public readonly string $kind,
        string $message,
    ) {
        parent::__construct($message);
    }

    /** @internal */
    public static function marker(string $marker): self
    {
        // Quoted as Rust's `{:?}` quotes it, so that the message is the crate's byte for byte.
        $shown = Text::debugQuoted($marker);
        $advice = 'use one line of text that does not end the way it begins, such as [REDACTED]';

        return new self('marker', "{$shown} cannot stand in place of a credential; {$advice}");
    }

    /** @internal */
    public static function pattern(string $name, string $reason): self
    {
        return new self('pattern', "the pattern of the shape {$name} cannot be read: {$reason}");
    }

    /**
     * @internal Only the extension refuses for this: its engine looks for every known value at
     *           once, and the code here for each in turn.
     */
    public static function known(): self
    {
        return new self('known', 'the known values are too many or too long to be looked for at once');
    }
}
