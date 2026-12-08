<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use SensitiveParameter;

/**
 * A field of an MT940 file: its tag, what follows the tag over its lines, and the line it opens
 * on.
 *
 * A field opens on a line that starts with its tag between colons, `:61:`, and runs over the lines
 * that follow until the next tag or the `-` that ends a message. Some exporters wrap each message
 * in the SWIFT envelope, `{1:…}{2:…}{4:` before it and `-}` after, and some do not.
 *
 * @internal
 */
final class Mt940Field
{
    private function __construct(
        #[SensitiveParameter]
        public readonly string $tag,
        #[SensitiveParameter]
        public string $content,
        public readonly int $line,
    ) {}

    /**
     * The fields of `text`, each held to the ceilings.
     *
     * @return list<self>
     */
    public static function all(#[SensitiveParameter] string $text, Ceilings $ceilings): array
    {
        $found = [];
        $open = null;
        foreach (Text::lines($text) as $index => $raw) {
            $number = $index + 1;
            $ceilings->admitLine($number, $raw);
            // Block 4 of the envelope holds the message, and its first field may share the line
            // with the block's opening.
            $block = strrpos($raw, '{4:');
            $line = $block === false ? $raw : substr($raw, $block + 3);
            $ends = $block !== false || $line === '-' || str_starts_with($line, '-}');
            if (preg_match('/^:([0-9]{2}[A-Z]?):/', $line, $opened) === 1) {
                if ($open !== null) {
                    $found[] = $open;
                }
                $open = new self($opened[1], substr($line, \strlen($opened[0])), $number);
            } elseif ($ends) {
                if ($open !== null) {
                    $found[] = $open;
                }
                $open = null;
            } elseif ($open !== null) {
                $open->content .= "\n{$line}";
            }
            if ($open !== null && \strlen($open->content) > $ceilings->field) {
                throw Refused::fieldTooLong($number, $ceilings->field);
            }
        }
        if ($open !== null) {
            $found[] = $open;
        }
        foreach ($found as $field) {
            $field->content = rtrim($field->content, "\r\n");
        }

        return $found;
    }
}
