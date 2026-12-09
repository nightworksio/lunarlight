<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use Lunarlight\Bytes\Lists;
use SensitiveParameter;

/**
 * Text in the one form (NFC) of the texts that only differ in how their characters are put
 * together, which are the same name and the same key. PHP has this only in ext-intl, so the
 * data is in `data/nfc.txt`, whose README says where it comes from.
 *
 * @internal
 */
final class Nfc
{
    private const int HANGUL = 0xAC00;

    private const int HANGUL_LAST = 0xD7A3;

    private const int LEADS = 0x1100;

    private const int VOWELS = 0x1161;

    private const int TRAILS = 0x11A7;

    private const int VOWEL_COUNT = 21;

    private const int TRAIL_COUNT = 28;

    /** @var ?array<int, list<int>> the decomposition of each character that has one */
    private static ?array $decompositions = null;

    /** @var array<int, int> the combining class of each character that has one but 0 */
    private static array $classes = [];

    /** @var array<int, array<int, int>> the character two compose to, by the first and the second */
    private static array $compositions = [];

    /** `text`, which is UTF-8, in NFC. */
    public static function normal(#[SensitiveParameter] string $text): string
    {
        if (preg_match('/[\x80-\xFF]/', $text) !== 1) {
            return $text;
        }
        self::load();
        $decomposed = [];
        foreach (Chars::points($text) as $point) {
            self::decompose($point, $decomposed);
        }

        return Chars::text(self::compose(self::ordered($decomposed)));
    }

    /** @param list<int> $into */
    private static function decompose(int $point, #[SensitiveParameter] array &$into): void
    {
        if ($point >= self::HANGUL && $point <= self::HANGUL_LAST) {
            $index = $point - self::HANGUL;
            $into[] = self::LEADS + intdiv($index, self::VOWEL_COUNT * self::TRAIL_COUNT);
            $into[] = self::VOWELS + intdiv($index % (self::VOWEL_COUNT * self::TRAIL_COUNT), self::TRAIL_COUNT);
            if ($index % self::TRAIL_COUNT !== 0) {
                $into[] = self::TRAILS + $index % self::TRAIL_COUNT;
            }

            return;
        }
        $parts = self::$decompositions[$point] ?? null;
        if ($parts === null) {
            $into[] = $point;

            return;
        }
        foreach ($parts as $part) {
            self::decompose($part, $into);
        }
    }

    /**
     * The characters with each run of those whose class is not 0 in the order of their
     * classes, which keeps the order of those with the same one.
     *
     * @param list<int> $points
     *
     * @return list<int>
     */
    private static function ordered(#[SensitiveParameter] array $points): array
    {
        $points = array_values($points);
        $count = \count($points);
        for ($at = 1; $at < $count; ++$at) {
            $class = self::$classes[$points[$at]] ?? 0;
            $before = $at;
            while ($class !== 0 && $before > 0 && (self::$classes[$points[$before - 1]] ?? 0) > $class) {
                [$points[$before - 1], $points[$before]] = [$points[$before], $points[$before - 1]];
                --$before;
            }
        }

        return array_values($points);
    }

    /**
     * @param list<int> $points
     *
     * @return list<int>
     */
    private static function compose(#[SensitiveParameter] array $points): array
    {
        $composed = [$points[0]];
        $starter = (self::$classes[$points[0]] ?? 0) === 0 ? 0 : null;
        $last = $starter === null ? 256 : 0;
        foreach (\array_slice($points, 1) as $point) {
            $class = self::$classes[$point] ?? 0;
            $both = $starter === null ? null : self::pair($composed[$starter], $point);
            if ($both !== null && ($last < $class || $last === 0)) {
                $composed[$starter] = $both;

                continue;
            }
            if ($class === 0) {
                $starter = \count($composed);
            }
            $last = $class;
            $composed[] = $point;
        }

        return array_values($composed);
    }

    /** What `first` and `second` compose to, if anything. */
    private static function pair(int $first, int $second): ?int
    {
        if (
            $first >= self::LEADS
            && $first < self::LEADS + 19
            && $second >= self::VOWELS
            && $second < self::VOWELS + self::VOWEL_COUNT
        ) {
            return self::HANGUL
                + (($first - self::LEADS) * self::VOWEL_COUNT + $second - self::VOWELS) * self::TRAIL_COUNT;
        }
        $index = $first - self::HANGUL;
        if (
            $index >= 0 && $first <= self::HANGUL_LAST && $index % self::TRAIL_COUNT === 0
            && $second > self::TRAILS && $second < self::TRAILS + self::TRAIL_COUNT
        ) {
            return $first + $second - self::TRAILS;
        }

        return self::$compositions[$first][$second] ?? null;
    }

    private static function load(): void
    {
        if (self::$decompositions !== null) {
            return;
        }
        self::$decompositions = [];
        foreach (Data::lines('nfc.txt') as $line) {
            $fields = explode(';', $line);
            if ($fields[0] === 'c') {
                for ($point = \intval($fields[1], 16); $point <= \intval($fields[2], 16); ++$point) {
                    self::$classes[$point] = (int) $fields[3];
                }

                continue;
            }
            if ($fields[0] === 'unicode') {
                continue;
            }
            $point = \intval($fields[1], 16);
            $parts = Lists::map(static fn(
                #[SensitiveParameter]
                string $part,
            ): int => \intval($part, 16), explode(' ', $fields[2]));
            self::$decompositions[$point] = $parts;
            if ($fields[0] === 'd' && \count($parts) === 2) {
                self::$compositions[$parts[0]][$parts[1]] = $point;
            }
        }
    }
}
