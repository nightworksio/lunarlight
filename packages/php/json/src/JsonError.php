<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use RuntimeException;
use SensitiveParameter;

/**
 * Why a text is not read, where, and on which line. It never quotes the text: a document may
 * hold a credential.
 */
final class JsonError extends RuntimeException
{
    /** Its reason's name, the word a vector expects, the same in every language. */
    public readonly string $kind;

    /**
     * The line of the text the byte is on, from 1. A line ends at `\n`, `\r\n` or `\r`. It is
     * not `line`, which every exception has as a line of PHP.
     */
    public readonly int $textLine;

    /** @internal */
    public function __construct(
        public readonly Reason $reason,
        #[SensitiveParameter]
        string $text,
        /** The byte it is at, from the start of the text. */
        public readonly int $at,
        ?int $limit = null,
    ) {
        $this->kind = $reason->value;
        $before = substr($text, 0, $at);
        // A `\r` whose `\n` follows is one end with it, even where the `\n` is the byte itself.
        $this->textLine = 1 + substr_count($before, "\n") + substr_count($before, "\r")
            - substr_count(substr($text, 0, $at + 1), "\r\n");
        parent::__construct("line {$this->textLine}: {$reason->says($limit)}");
    }
}
