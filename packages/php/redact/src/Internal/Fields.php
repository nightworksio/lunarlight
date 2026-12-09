<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

use Lunarlight\Redact\Keys;
use SensitiveParameter;

/**
 * A credential under its key, in text that is not parsed.
 *
 * The same keys as in JSON, so that a document and the line it was logged on lose the
 * same values. What differs is how sure the text is of being a key and a value at all,
 * and each way of writing one is asked for as much proof as prose and source code make
 * necessary:
 *
 * - a quoted value, `password: "…"`, is a value, quotes and escapes of any depth
 *   included;
 * - a quoted key, `"pin":1234`, is JSON, and whatever is under it goes;
 * - `token=…` with no spaces is a setting, a query or a form wherever it is;
 * - `password: …` may be a sentence. It is a value where it is one word, or where the
 *   word reads as a random one, or where the key is spelled as nobody spells a word
 *   (`api_key`, `X-Api-Key`);
 * - `Authorization: …` is a scheme and what it takes, and both go, whatever the scheme
 *   is;
 * - `--password …` may be a sentence about a flag, as {@see Flags} reads it;
 * - `<password>…</password>` is a value where the element ends, as {@see Tags} reads it;
 * - `password: |` says that the lines below it are the value.
 *
 * It is read once, from the front, and {@see Scan} says what keeps that linear. A value
 * is which of the keys it is under, where it starts and where it ends.
 *
 * @internal
 */
final class Fields
{
    /** A list or an object that holds something, and is no place for a value and no block
     * of source code: a string or a name with a value comes first. */
    public const string NESTED = '^[\[{][\[{ \t]*(?:\\\\*["\']|:?[A-Za-z0-9_.-]+[:=])';

    /** The setting after one that has no value. */
    public const string NEXT = '^[A-Za-z0-9_.-]+=[^= \t]';

    /** What says that the value is the lines below: the sign that opens a block in YAML. */
    public const string BELOW = '^[|>][+0-9-]{0,2}$';

    /** Schemes that take one word. Such a word may end in `=`, which is no parameter
     * whose value is the quote after it. */
    public const array ONE_WORD = ['basic', 'bearer', 'negotiate', 'ntlm', 'apikey', 'dpop'];

    /** The other schemes that are known. */
    public const array SCHEMES = ['token', 'digest', 'aws4-hmac-sha256'];

    /** Keys that are words of a language as well. `Het dek: geverfd` is a sentence. */
    public const array WORDS = ['kek', 'dek'];

    /** The fewest characters a key that encrypts another is written with: 16 bytes. */
    public const int SHORTEST_KEY = 16;

    /** What a key that encrypts another is written with. */
    private const string KEY = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/=_-';

    /** What a scheme begins with. */
    private const string LETTERS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz';

    /** What is between the parameters of a scheme. */
    private const string BETWEEN_PARAMETERS = Scan::SPACE . ',';

    /** What the name of a parameter is written with: `filename*` is one. */
    private const string PARAMETER = Scan::NAME . '*';

    /** What an unquoted parameter ends at. */
    private const string PARAMETER_END = Scan::WORD_END . ',';

    /** What an assignment in source code ends with, and what is in one that calls
     * something. */
    public const string SOURCE_ENDS = ';';

    public const string SOURCE = '([{$';

    /**
     * Where in `line` there is a value under one of `keys`, and the key whose value is
     * below the line, with how far it is from the margin.
     *
     * @return array{list<array{int, int, int}>, ?array{int, int}}
     */
    public static function found(#[SensitiveParameter] string $line, Keys $keys): array
    {
        $found = [];
        $below = null;
        $answered = $separated = 0;
        $tags = new Tags($keys);
        $flags = new Flags($keys);
        $length = \strlen($line);
        for ($at = strcspn($line, '<=:-'); $at < $length; $at += 1 + strcspn($line, '<=:-', $at + 1)) {
            $byte = $line[$at];
            $value = null;
            if ($byte === '<') {
                $value = $tags->read($line, $at);
                if ($value !== null) {
                    $found[] = $value;
                }
                continue;
            }
            // What is written within a value that goes is gone with it.
            if ($at >= $answered) {
                if ($byte === '-') {
                    $value = $flags->read($line, $at);
                } else {
                    $value = self::separated($line, $at, $separated, $keys);
                    if ($value !== null && !isset($value[2])) {
                        $below = $value;
                        $value = null;
                    }
                }
            }
            if ($byte !== '-') {
                $separated = $at;
            }
            if ($value !== null) {
                $found[] = $value;
                $answered = $value[2];
            }
        }
        $unfinished = $tags->unfinished($line);
        if ($unfinished !== null) {
            $found[] = $unfinished;
        }

        return [$found, $below];
    }

    /**
     * What is said by the separator at `at`, where the name of a key is before it: a
     * value, or that the value is below. The separator before it is at `from`, or `from`
     * is where the line starts. A separator is no name, no quote and no space, so reading
     * from it reads the same name as reading from after it.
     *
     * @return array{int, int, int}|array{int, int}|null
     */
    private static function separated(#[SensitiveParameter] string $line, int $at, int $from, Keys $keys): ?array
    {
        // A name, what closes it, and spaces. None of them is a separator, so this look
        // ends at the separator before this one.
        $before = substr($line, $from, $at - $from);
        $closed = rtrim($before, Scan::SPACE);
        $text = rtrim($closed, '\\"\']');
        $start = \strlen(rtrim($text, Scan::NAME));
        $position = Words::key($text, $keys, $start);
        if ($position === null) {
            return null;
        }
        [$key, $name] = $position;

        $next = $line[$at + 1] ?? '';
        $colon = $line[$at] === ':' && $next !== '=';
        $assigned = $line[$at] === '=' && $next !== '>';
        $rest = $at + ($colon || $assigned ? 1 : 2);
        $after = strspn($line, Scan::SPACE, $rest);
        $rest += $after;
        $tight = $closed === $before;
        $written = match (true) {
            $text !== $closed && !$assigned => Written::Quoted,
            $colon => ($tight && $after === 0) || self::isSure($name) ? Written::Sure : Written::Colon,
            $tight && $after === 0 => Written::Joined,
            default => Written::Assigned,
        };
        $look = substr($line, $rest, Scan::LOOK);
        $sentence = $written === Written::Colon || $written === Written::Sure;
        if (($sentence || $written === Written::Quoted) && preg_match('/' . self::BELOW . '/D', $look) === 1) {
            return self::below($line, $from + $start, $key);
        }
        // `DB_PASSWORD= DB_HOST=localhost` sets nothing.
        $unset = $assigned && $tight && $after > 0 && preg_match('/' . self::NEXT . '/', $look) === 1;
        if ($unset || ($sentence && self::isSentence($name, $look))) {
            return null;
        }
        $value = self::isAuthorization($name) ? self::authorization($line, $rest, $written) : null;
        $value ??= self::value($line, $rest, $written);
        if ($value === null) {
            return null;
        }
        [$start, $end] = $value;
        // Asked of a short value only, because what stays is read again by what starts
        // within it.
        // A setting's value goes whatever it says, as the withholder takes it.
        if (
            $end - $start <= Scan::LOOK
            && !$keys->isSetting($name)
            && Meaning::otherwise($name, substr($line, $start, $end - $start))
        ) {
            return null;
        }

        return [$key, $start, $end];
    }

    /**
     * The key whose name starts at `start` and whose value is below, with how far it is
     * from the margin. Nothing where more is before it than a list's dashes and a quote.
     *
     * @return ?array{int, int}
     */
    private static function below(#[SensitiveParameter] string $line, int $start, int $key): ?array
    {
        if (strspn($line, ' -"\'', 0, $start) < $start) {
            return null;
        }

        return [$key, \strlen(rtrim(substr($line, 0, $start), '"\''))];
    }

    /**
     * Where the value is at `at`, which follows a key and its separator.
     *
     * @return ?array{int, int}
     */
    private static function value(#[SensitiveParameter] string $line, int $at, Written $written): ?array
    {
        $quoted = Scan::quoted($line, $at);
        if ($quoted !== null) {
            return $quoted;
        }
        $first = $line[$at] ?? '';
        if ($first === '[' || $first === '{') {
            $look = substr($line, $at, Scan::LOOK);
            if ($written === Written::Quoted || preg_match('/' . self::NESTED . '/', $look) === 1) {
                return [$at, Scan::balanced($line, $at)];
            }
        }
        // `token::new()`, `token == other`.
        if ($first === ':' || $first === '=' || $first === '>') {
            return null;
        }

        return match ($written) {
            Written::Quoted => self::some($at, $at + strcspn($line, " \t,}]\"'\\", $at)),
            Written::Joined => self::real($line, $at, self::joined($line, $at)),
            Written::Colon => self::pairs($line, $at) ?? self::word($line, $at, false),
            Written::Sure => self::pairs($line, $at) ?? self::word($line, $at, true),
            Written::Assigned => self::word($line, $at, false, true),
        };
    }

    /**
     * The scheme and the credentials at `at`, as they are in an `Authorization` header.
     *
     * @return ?array{int, int}
     */
    private static function authorization(#[SensitiveParameter] string $line, int $at, Written $written): ?array
    {
        $length = strspn($line, Scan::NAME, $at);
        $spaces = strspn($line, Scan::SPACE, $at + $length);
        // With a space after it, the scheme is a name or nothing, and either has a byte.
        if ($spaces === 0 || !str_contains(self::LETTERS, $line[$at])) {
            return null;
        }
        $scheme = strtolower(substr($line, $at, $length));
        $oneWord = \in_array($scheme, self::ONE_WORD, true);
        $known = $oneWord || \in_array($scheme, self::SCHEMES, true);
        // `authorization=ok user=12` and `?authorization=x HTTP/1.1`.
        if ($written === Written::Joined && !$known) {
            return null;
        }
        $start = $at + $length + $spaces;
        $end = $oneWord ? null : self::parameters($line, $start);
        $sure = $known || $written === Written::Sure;
        $end ??= self::word($line, $start, $sure, $written === Written::Assigned)[1] ?? null;

        return $end === null ? null : [$at, $end];
    }

    /**
     * The one word at `at`, where it is a value: the last one, or `sure` to be, or
     * random. Not where it reads as source code and may be in an `assignment`.
     *
     * @return ?array{int, int}
     */
    private static function word(
        #[SensitiveParameter]
        string $line,
        int $at,
        bool $sure,
        bool $assignment = false,
    ): ?array {
        $end = $at + strcspn($line, Scan::WORD_END, $at);
        $text = substr($line, $at, $end - $at);
        $word = rtrim($text, ',;)}]');
        $stop = $at + \strlen($word);
        if ($word === '' || ($assignment && (
            str_contains(substr($text, \strlen($word)), self::SOURCE_ENDS)
            || strcspn($word, self::SOURCE, 0, Scan::LOOK) < min(\strlen($word), Scan::LOOK)
        ))) {
            return null;
        }
        // A line is read without the spaces it ends with, so a space is always before
        // something.
        $next = $line[$end] ?? '';
        $last = $stop < $end || $next === '' || !str_contains(Scan::SPACE, $next);

        return $sure || $last || Words::random($word) ? self::real($line, $at, $stop) : null;
    }

    /** @return ?array{int, int} */
    private static function real(#[SensitiveParameter] string $line, int $start, int $end): ?array
    {
        return Words::real($line, $start, $end) ? [$start, $end] : null;
    }

    /** @return ?array{int, int} */
    private static function some(int $start, int $end): ?array
    {
        return $end > $start ? [$start, $end] : null;
    }

    /**
     * Whether `name` is a word with a colon after it, and `look` goes on as a sentence
     * would. After `pass: ` a quoted value is one whatever it is, and so is a word that
     * reads as a random one and is as long as a password.
     */
    private static function isSentence(#[SensitiveParameter] string $name, #[SensitiveParameter] string $look): bool
    {
        $name = strtolower($name);
        if ($name === 'pass') {
            $word = substr($look, 0, strcspn($look, Scan::WORD_END));

            return Scan::quoted($look, 0) === null
                && (\strlen($word) < Words::SHORTEST_PASSWORD || !Words::random($word));
        }

        return \in_array($name, self::WORDS, true) && !self::isKey($look);
    }

    /** Whether `look` begins with what can be a key that encrypts another. */
    private static function isKey(#[SensitiveParameter] string $look): bool
    {
        $start = strspn($look, '"\'\\');
        $length = strspn($look, self::KEY, $start);

        return $length >= self::SHORTEST_KEY && Words::random(substr($look, $start, $length));
    }

    /** Where the value ends that is at `at`, right after `=`: at what separates it from
     * the next. */
    private static function joined(#[SensitiveParameter] string $line, int $at): int
    {
        while (true) {
            $at += strcspn($line, " \t&;\"'\\", $at);
            // A path, and neither an escape nor a quote. A backslash that ends the line is
            // read as one too, as `str_contains` finds the empty string in any.
            if (($line[$at] ?? '') !== '\\' || str_contains("\"'nrt\\", $line[$at + 1] ?? '')) {
                return $at;
            }
            $at += 2;
        }
    }

    /**
     * The pairs of a cookie header.
     *
     * @return ?array{int, int}
     */
    private static function pairs(#[SensitiveParameter] string $line, int $at): ?array
    {
        $end = null;
        $next = self::pair($line, $at);
        while ($next !== null) {
            $end = $next;
            $next = ($line[$end] ?? '') === ';'
                ? self::pair($line, $end + 1 + strspn($line, Scan::SPACE, $end + 1))
                : null;
        }

        return $end === null ? null : [$at, $end];
    }

    /** Where the pair at `at` ends. */
    private static function pair(#[SensitiveParameter] string $line, int $at): ?int
    {
        $name = strcspn($line, " \t=;\"'", $at, Scan::LOOK);
        $value = $at + $name + 1;
        if ($name === 0 || ($line[$value - 1] ?? '') !== '=') {
            return null;
        }

        return $value + strcspn($line, " \t;\"'", $value);
    }

    /** Where the parameters at `at` end: `username="…", uri=…`. */
    private static function parameters(#[SensitiveParameter] string $line, int $at): ?int
    {
        $end = null;
        $next = self::parameter($line, $at);
        while ($next !== null) {
            $end = $next;
            $gap = strspn($line, self::BETWEEN_PARAMETERS, $end);
            $next = strcspn($line, ',', $end, $gap) < $gap ? self::parameter($line, $end + $gap) : null;
        }

        return $end;
    }

    /** Where the parameter at `at` ends. */
    private static function parameter(#[SensitiveParameter] string $line, int $at): ?int
    {
        $name = strspn($line, self::PARAMETER, $at);
        $value = $at + $name + 1;
        if ($name === 0 || ($line[$value - 1] ?? '') !== '=') {
            return null;
        }
        $quote = $value + strspn($line, '\\', $value);
        if (($line[$quote] ?? '') === '"') {
            return min($quote + 2 + strcspn($line, '"', $quote + 1), \strlen($line));
        }
        $length = strcspn($line, self::PARAMETER_END, $value);

        return $length === 0 ? null : $value + $length;
    }

    /**
     * Whether what is after `name` and a colon is its value, also where more words
     * follow. `first_pass: ` may begin a sentence, and `DB_PASS: ` does not.
     */
    private static function isSure(#[SensitiveParameter] string $name): bool
    {
        // Spelled as a field and not as a word: joined, or with a capital within it.
        $field = preg_match('/[_-]|[a-z][A-Z]/', $name) === 1;

        return ($field && !str_ends_with(strtolower($name), 'pass')) || Meaning::account($name);
    }

    private static function isAuthorization(#[SensitiveParameter] string $name): bool
    {
        return str_ends_with(strtolower($name), 'authorization');
    }
}
