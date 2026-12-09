<?php

declare(strict_types=1);

namespace Lunarlight\Codegen;

use SensitiveParameter;

/**
 * How the words of a name are joined. Each joins the words {@see Casing::words()} finds, so a name
 * in any case is written in any other the same way in every language. Upper and lower case are
 * those of ASCII, which is all a word holds. It is called a casing because `case` is a word PHP
 * keeps.
 */
enum Casing: string
{
    /** `user_id`: lower case, joined by `_`. */
    case Snake = 'snake';
    /** `USER_ID`: upper case, joined by `_`. */
    case ScreamingSnake = 'screaming_snake';
    /**
     * `user-id`: lower case, joined by `-`. No language here takes it as a name; it is for files,
     * packages and addresses.
     */
    case Kebab = 'kebab';
    /** `userId`: the first word in lower case, each after it with its first letter in upper case. */
    case Camel = 'camel';
    /**
     * `UserId`: each word with its first letter in upper case and the rest in lower case, an
     * acronym among them (`HttpServer`).
     */
    case Pascal = 'pascal';

    /**
     * The words of `text`, each as it is written there.
     *
     * A word is a run of ASCII letters and digits. Every other character, beyond ASCII among them,
     * parts two words and belongs to neither: the names of one language are not the names of
     * another beyond ASCII, and a name from a stranger's description may hold a letter that looks
     * like another. A caller who must keep such a name maps it to ASCII first.
     *
     * Within a run a word starts at an upper-case letter that follows a lower-case one (`userId`),
     * or that follows an upper-case letter or a digit and comes before a lower-case one
     * (`HTTPServer`, `Int32Array`). A digit carries on the word it follows (`utf8`, `HTTP2`), and
     * digits at the start of a word stay with the letters after them (`2fa`, `2FA`). A word that
     * mixes cases as a brand does, `OAuth` or `IPv4`, is split where its case changes.
     *
     * @return list<string>
     */
    public static function words(#[SensitiveParameter] string $text): array
    {
        $words = [];
        $start = null;
        $previous = '';
        $length = \strlen($text);
        for ($at = 0; $at < $length; ++$at) {
            $byte = $text[$at];
            if (!self::alphanumeric($byte)) {
                if ($start !== null) {
                    $words[] = substr($text, $start, $at - $start);
                    $start = null;
                }
            } elseif ($start === null) {
                $start = $at;
            } elseif (self::startsWord($previous, $byte, $text[$at + 1] ?? "\0")) {
                $words[] = substr($text, $start, $at - $start);
                $start = $at;
            }
            $previous = $byte;
        }
        if ($start !== null) {
            $words[] = substr($text, $start);
        }

        return $words;
    }

    /**
     * `text` in this casing: its {@see Casing::words()}, joined.
     *
     * In camel and Pascal case nothing parts the words but the case of a letter, so a word that
     * starts with a digit runs into the one before it (`user`, `2fa` is `user2fa`), and a word of
     * one letter into an upper-case neighbour (`x`, `y` is `XY` in Pascal case). Where a word ends
     * in a digit and the next starts with one, `_` stands between them, so that `v1.2` is `v1_2`
     * and not the number `v12`.
     */
    public function of(#[SensitiveParameter] string $text): string
    {
        $cased = '';
        $before = null;
        foreach (self::words($text) as $word) {
            if ($before !== null) {
                $cased .= $this->between($before, $word);
            }
            $cased .= match (true) {
                $this === self::ScreamingSnake => strtoupper($word),
                $this === self::Pascal, $this === self::Camel && $before !== null => ucfirst(strtolower($word)),
                default => strtolower($word),
            };
            $before = $word;
        }

        return $cased;
    }

    /** What stands between the word `before` and the word `after`. */
    private function between(#[SensitiveParameter] string $before, #[SensitiveParameter] string $after): string
    {
        return match ($this) {
            self::Snake, self::ScreamingSnake => '_',
            self::Kebab => '-',
            self::Camel, self::Pascal => self::digit(substr($before, -1)) && self::digit($after[0]) ? '_' : '',
        };
    }

    private static function alphanumeric(string $byte): bool
    {
        return self::digit($byte) || self::upper($byte) || self::lower($byte);
    }

    /**
     * Whether `byte`, which follows `before` in a run of letters and digits and comes before
     * `next`, starts a word of its own. Past the end of the text `next` is NUL, which is no letter.
     */
    private static function startsWord(
        #[SensitiveParameter]
        string $before,
        string $byte,
        #[SensitiveParameter]
        string $next,
    ): bool {
        return self::upper($byte)
            && (self::lower($before) || ((self::upper($before) || self::digit($before)) && self::lower($next)));
    }

    private static function digit(string $byte): bool
    {
        $code = \ord($byte);

        return $code >= 0x30 && $code <= 0x39;
    }

    private static function upper(string $byte): bool
    {
        $code = \ord($byte);

        return $code >= 0x41 && $code <= 0x5A;
    }

    private static function lower(string $byte): bool
    {
        $code = \ord($byte);

        return $code >= 0x61 && $code <= 0x7A;
    }
}
