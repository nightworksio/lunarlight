<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use Closure;
use Lunarlight\Cassette\Cassette;
use SensitiveParameter;

/**
 * A text with markers in it, taken apart: what stands where scrubbing took something out.
 *
 * @internal
 */
final readonly class Marked
{
    /** The front of every marker, named or not. */
    private const string OPENED = '[REDACTED';

    /**
     * The longest name a marker has, in characters. A text full of markers that do not end is
     * not read to its end for each of them.
     */
    public const int MOST_MARKER_CHARS = 128;

    /**
     * @param non-empty-list<string> $around what is around the markers: one more than there are markers
     * @param list<string> $markers
     */
    private function __construct(
        #[SensitiveParameter]
        public array $around,
        #[SensitiveParameter]
        public array $markers,
    ) {}

    public static function of(#[SensitiveParameter] string $text): self
    {
        $around = [];
        $markers = [];
        // `text` up to `from` is taken apart, and up to `rest` it was looked at.
        $from = 0;
        $rest = 0;
        while (($at = strpos($text, self::OPENED, $rest)) !== false) {
            $rest = $at + \strlen(self::OPENED);
            $end = ($text[$rest] ?? '') === ']' ? $rest + 1 : self::end($text, $rest);
            if ($end !== null) {
                $around[] = substr($text, $from, $at - $from);
                $markers[] = substr($text, $at, $end - $at);
                $from = $rest = $end;
            }
        }
        $around[] = substr($text, $from);

        return new self($around, $markers);
    }

    /**
     * The markers that name a secret, as they are written.
     *
     * @return list<string>
     */
    public function named(): array
    {
        return array_values(array_filter(
            $this->markers,
            static fn(string $marker): bool => $marker !== Cassette::REDACTED,
        ));
    }

    /**
     * `text` with what `change` makes of each piece around its markers.
     *
     * @param Closure(string): string $change
     */
    public static function outside(#[SensitiveParameter] string $text, Closure $change): string
    {
        $marked = self::of($text);
        $written = '';
        foreach ($marked->around as $at => $piece) {
            $written .= $change($piece) . ($marked->markers[$at] ?? '');
        }

        return $written;
    }

    /** Whether `text` is a marker and nothing else. */
    public static function alone(#[SensitiveParameter] string $text): bool
    {
        return self::of($text)->around === ['', ''];
    }

    /**
     * Whether `asked` is what `recorded` says, where a marker says nothing: it stands for any
     * text, so a replay needs none of the secrets.
     */
    public static function covers(#[SensitiveParameter] string $recorded, #[SensitiveParameter] string $asked): bool
    {
        $between = self::of($recorded)->around;
        // The pieces around the markers are one more than the markers, so there is a first.
        $first = array_shift($between);
        $last = array_pop($between);
        if ($last === null) {
            return $first === $asked;
        }
        if (
            !str_starts_with($asked, $first)
            || !str_ends_with($asked, $last)
            || \strlen($asked) < \strlen($first) + \strlen($last)
        ) {
            return false;
        }
        $rest = substr($asked, \strlen($first), \strlen($asked) - \strlen($first) - \strlen($last));
        foreach ($between as $text) {
            $found = strpos($rest, $text);
            if ($found === false) {
                return false;
            }
            $rest = substr($rest, $found + \strlen($text));
        }

        return true;
    }

    /** Where the name of a marker that starts at `after`, past its opening, ends with its `]`. */
    private static function end(#[SensitiveParameter] string $text, int $after): ?int
    {
        if (($text[$after] ?? '') !== ':') {
            return null;
        }
        $length = 0;
        $at = $after + 1;
        while ($at < \strlen($text)) {
            if ($text[$at] === ']') {
                return $length === 0 ? null : $at + 1;
            }
            if ($length === self::MOST_MARKER_CHARS || Text::spaceAt($text, $at) > 0) {
                return null;
            }
            ++$length;
            $at += self::characterAt($text, $at);
        }

        return null;
    }

    /** How many bytes the character at `at` takes, as its first byte says. */
    private static function characterAt(#[SensitiveParameter] string $text, int $at): int
    {
        $first = \ord($text[$at]);

        return match (true) {
            $first >= 0xF0 => 4,
            $first >= 0xE0 => 3,
            $first >= 0xC0 => 2,
            default => 1,
        };
    }
}
