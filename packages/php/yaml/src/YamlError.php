<?php

declare(strict_types=1);

namespace Lunarlight\Yaml;

use RuntimeException;
use SensitiveParameter;

/**
 * Why a text is not read, at which byte of it and on which line. It never quotes the text: a
 * document may hold anything its author wrote, a credential included, and an error is the thing
 * most often printed. {@see YamlError::$at} says where to look instead.
 */
final class YamlError extends RuntimeException
{
    /** Its reason's name, the word a vector expects, the same in every language. */
    public readonly string $kind;

    /**
     * The line of the text the byte is on, from 1. A line ends at `\n`, `\r\n` or `\r`, and a byte
     * between the two halves of a `\r\n` is on the line they end. It is not `line`, which every
     * exception has as a line of PHP.
     */
    public readonly int $textLine;

    /** @internal */
    public function __construct(
        public readonly Reason $reason,
        #[SensitiveParameter]
        string $text,
        /**
         * The byte it is at, from the start of the text: the start of the value, the key, the alias
         * or the document that is refused, the end of a text that holds no document, or where the
         * text passes its size. For a text that is not YAML, where the parser stopped.
         */
        public readonly int $at,
        /** The bound the text passed, for `too_large`, `too_deep`, `too_many` and `too_long`. */
        public readonly ?int $limit = null,
    ) {
        $this->kind = $reason->value;
        $before = substr($text, 0, $at);
        // A `\r` whose `\n` follows is one end with it, even where the `\n` is the byte itself.
        $this->textLine = 1 + substr_count($before, "\n") + substr_count($before, "\r")
            - substr_count(substr($text, 0, $at + 1), "\r\n");
        parent::__construct("line {$this->textLine}: {$reason->says($limit)}");
    }
}
