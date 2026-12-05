<?php

declare(strict_types=1);

namespace Lunarlight\Tools;

use RuntimeException;

/**
 * The constants of a Rust file, so that a test can hold a PHP package to them.
 *
 * The patterns and the word lists of an engine are written in both languages. Reading them
 * from the Rust source is what keeps the two from drifting.
 */
final class RustConstants
{
    /** A comment, a string that is raw or has escapes, a name, a number, or the end. */
    private const string TOKEN = <<<'PCRE'
        ~
          //[^\n]*
        | b?r(?<hash>\#*)"(?<raw>.*?)"\k<hash>
        | b?"(?<text>(?:[^"\\]|\\.)*)"
        | (?<name>[A-Za-z_][A-Za-z0-9_:]*)
        | (?<number>[0-9]+)
        | (?<end>;)
        ~xs
        PCRE;

    /**
     * What the constant `name` in `path` is made of, in order: its strings, its numbers and
     * the names it refers to.
     *
     * @return list<string|int>
     */
    public static function in(string $path, string $name): array
    {
        $source = Files::read(Files::repository($path));
        $declared = "/^(?:pub(?:\\(crate\\))? )?const {$name}: [^=]+=/m";
        if (preg_match($declared, $source, $start, PREG_OFFSET_CAPTURE) !== 1) {
            throw new RuntimeException("{$path} has no constant {$name}");
        }
        $at = $start[0][1] + \strlen($start[0][0]);
        $parts = [];
        while (preg_match(self::TOKEN, $source, $token, PREG_OFFSET_CAPTURE | PREG_UNMATCHED_AS_NULL, $at) === 1) {
            $at = $token[0][1] + \strlen((string) $token[0][0]);
            if ($token['end'][0] !== null) {
                break;
            }
            $part = $token['raw'][0] ?? $token['name'][0] ?? null;
            if ($token['text'][0] !== null) {
                $part = stripcslashes($token['text'][0]);
            }
            if ($token['number'][0] !== null) {
                $part = (int) $token['number'][0];
            }
            if ($part !== null) {
                $parts[] = $part;
            }
        }

        return $parts;
    }
}
