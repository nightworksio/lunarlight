<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use SensitiveParameter;

/**
 * What the narrative of an MT940 entry, field 86, says. Banks that follow the German convention
 * structure it: a three-digit business transaction code, then subfields that each open with `?`
 * and two digits. `?20` to `?29` and `?60` to `?65` hold the purpose, `?31` the counterparty's
 * account and `?32`, `?33` their name. Inside the purpose, SEPA details follow keywords such as
 * `EREF+` and `SVWZ+`. Other banks structure it with code words between slashes, which
 * {@see Coded} reads. A narrative structured in neither way is free text.
 *
 * @internal
 */
final class Narrative
{
    /** The SEPA keywords of a purpose, in the order an entry's `raw` lists them. */
    private const array KEYWORDS = [
        'EREF', 'MREF', 'CRED', 'SVWZ', 'KREF', 'PURP', 'IBAN', 'ABWA', 'MDAT', 'COAM', 'OAMT',
    ];

    /** What stands before a BIC in a purpose. */
    private const string BIC = 'BIC ';

    /**
     * @param list<array{string, string}> $keywords each keyword and its value, in the order an
     *                                              entry's `raw` lists them
     * @param bool $coded whether it is written with code words between slashes
     */
    public function __construct(
        public readonly ?string $code = null,
        #[SensitiveParameter]
        public readonly ?string $name = null,
        #[SensitiveParameter]
        public ?string $account = null,
        #[SensitiveParameter]
        public ?string $description = null,
        #[SensitiveParameter]
        public readonly array $keywords = [],
        public readonly bool $coded = false,
    ) {}

    /** The value of `keyword`, where it has one. */
    public function keyword(#[SensitiveParameter] string $keyword): ?string
    {
        foreach ($this->keywords as [$name, $value]) {
            if ($name === $keyword) {
                return $value;
            }
        }

        return null;
    }

    /** What field 86 `content` says. */
    public static function parse(#[SensitiveParameter] string $content): self
    {
        $read = Coded::parse($content);
        if ($read !== null) {
            return $read;
        }
        $trimmed = Text::trim($content);
        [$code, $body] = [substr($trimmed, 0, 3), substr($trimmed, 3)];
        if (\strlen($code) !== 3 || !Text::digits($code) || !str_contains($body, '?')) {
            return new self(description: Text::stated($trimmed));
        }
        $found = self::subfields($body);
        $purpose = self::joined($found, [20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 60, 61, 62, 63, 64, 65]);
        $narrative = new self(
            code: $code,
            name: Text::stated(self::joined($found, [32, 33])),
            account: Text::stated(self::joined($found, [31])),
            keywords: self::keywords($purpose),
        );
        $narrative->account ??= $narrative->keyword('IBAN');
        $named = $narrative->keyword('SVWZ');
        $narrative->description = ($named === null ? null : Text::stated($named))
            ?? Text::stated(self::unmarked($purpose));

        return $narrative;
    }

    /**
     * The subfields of `body`, each by its number, the text of a number written twice joined.
     *
     * @return array<int, string>
     */
    private static function subfields(#[SensitiveParameter] string $body): array
    {
        $found = [];
        foreach (\array_slice(explode('?', str_replace(["\r", "\n"], '', $body)), 1) as $part) {
            $code = Day::number(substr($part, 0, 2));
            if (\strlen($part) < 2 || $code === null) {
                continue;
            }
            $found[$code] = ($found[$code] ?? '') . substr($part, 2);
        }

        return $found;
    }

    /**
     * @param array<int, string> $subfields
     * @param list<int> $codes
     */
    private static function joined(#[SensitiveParameter] array $subfields, array $codes): string
    {
        return implode('', array_map(static fn(int $code): string => $subfields[$code] ?? '', $codes));
    }

    /** Whether a keyword's value ends at `at`: where a `BIC ` or another keyword begins. */
    private static function boundary(#[SensitiveParameter] string $purpose, int $at): bool
    {
        $rest = substr($purpose, $at);

        return str_starts_with($rest, self::BIC)
            || (preg_match('/^\+([^+]*)\+/', $rest, $keyword) === 1 && \in_array($keyword[1], self::KEYWORDS, true));
    }

    /** Where a keyword's value that starts at `from` ends. */
    private static function valueEnd(#[SensitiveParameter] string $purpose, int $from): int
    {
        for ($at = max($from, 0); $at < \strlen($purpose); ++$at) {
            if (($purpose[$at] === '+' || $purpose[$at] === 'B') && self::boundary($purpose, $at)) {
                return $at;
            }
        }

        return \strlen($purpose);
    }

    /**
     * The first keyword followed by `+` at or after `at`, and where it starts.
     *
     * @return ?array{int, string}
     */
    private static function nextKeyword(#[SensitiveParameter] string $purpose, int $at): ?array
    {
        $first = null;
        foreach (self::KEYWORDS as $keyword) {
            $found = strpos($purpose, "{$keyword}+", $at);
            if ($found !== false && ($first === null || $found < $first[0])) {
                $first = [$found, $keyword];
            }
        }

        return $first;
    }

    /**
     * The keywords of a purpose and their values, the last of a keyword written twice kept.
     *
     * @return list<array{string, string}>
     */
    private static function keywords(#[SensitiveParameter] string $purpose): array
    {
        $found = [];
        $at = 0;
        for ($next = self::nextKeyword($purpose, $at); $next !== null; $next = self::nextKeyword($purpose, $at)) {
            [$start, $keyword] = $next;
            $from = $start + \strlen($keyword) + 1;
            $end = self::valueEnd($purpose, $from);
            $value = substr($purpose, $from, $end - $from);
            $found = array_values(array_filter($found, static fn(array $known): bool => $known[0] !== $keyword));
            if ($value !== '') {
                $found[] = [$keyword, $value];
            }
            $at = $end;
        }
        // Only the first `BIC ` that has anything after it is read, and a value of nothing but
        // spaces is no value.
        $bic = null;
        for ($start = strpos($purpose, self::BIC); $start !== false; $start = strpos($purpose, self::BIC, $start + 1)) {
            $from = $start + \strlen(self::BIC);
            if ($from < \strlen($purpose)) {
                $first = Text::width($purpose[$from]);
                $end = self::valueEnd($purpose, $from + $first);
                $bic = Text::stated(substr($purpose, $from, $end - $from));
                break;
            }
        }
        usort(
            $found,
            static fn(array $one, array $other): int => array_search($one[0], self::KEYWORDS, true) <=> array_search(
                $other[0],
                self::KEYWORDS,
                true,
            ),
        );
        if ($bic !== null) {
            $found[] = ['BIC', $bic];
        }

        return $found;
    }

    /** The purpose without its keywords, their values and its BIC, as one line. */
    private static function unmarked(#[SensitiveParameter] string $purpose): string
    {
        $kept = '';
        $rest = $purpose;
        for ($next = self::nextKeyword($rest, 0); $next !== null; $next = self::nextKeyword($rest, 0)) {
            [$start, $keyword] = $next;
            $kept .= substr($rest, 0, $start);
            $value = substr($rest, $start + \strlen($keyword) + 1);
            $end = strpos($value, '+');
            $rest = $end === false ? '' : substr($value, $end);
        }
        $kept .= $rest;
        $withoutBic = '';
        $rest = $kept;
        for ($at = strpos($rest, self::BIC); $at !== false; $at = strpos($rest, self::BIC)) {
            $after = substr($rest, $at + \strlen(self::BIC));
            $end = strpos($after, '+');
            $end = $end === false ? \strlen($after) : $end;
            $withoutBic .= substr($rest, 0, $at);
            if ($end === 0) {
                $withoutBic .= self::BIC;
                $rest = $after;
            } else {
                $rest = substr($after, $end);
            }
        }

        return Text::collapse($withoutBic . $rest);
    }
}
