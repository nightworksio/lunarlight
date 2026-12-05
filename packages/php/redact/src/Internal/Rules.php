<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

use Lunarlight\Redact\InvalidRule;
use Lunarlight\Redact\Keys;
use Lunarlight\Redact\Report;
use Lunarlight\Redact\Shape;
use SensitiveParameter;

/**
 * Where in a text the rules match, and writing it without what they matched.
 *
 * It holds the known values, so whoever keeps one keeps it in a
 * `SensitiveParameterValue`.
 *
 * @internal
 */
final readonly class Rules
{
    /**
     * The order of the rule for a line too long to be read whole. Before every other, so
     * that where such a line begins nothing else is counted for it.
     */
    public const int OVERLONG = 0;

    /**
     * The order of the marker, which is found like a known value and written back as it
     * was. The known values follow it, then the keys, then the shapes.
     */
    private const int MARKER = 1;

    /**
     * How many times a text is read. A reading that removes something may leave something
     * for the next, and this is what keeps a text from being read once for everything in
     * it. Few texts need a second.
     */
    private const int READINGS = 8;

    /** @var array<int, string> the known values by their order */
    private array $known;

    /** @var list<string> what a report calls each rule, by its order */
    private array $names;

    private int $firstKey;

    private int $firstShape;

    private KeyLines $keyLines;

    /**
     * Whether a line is read whole or not at all, which is so when there are shapes or
     * keys: a pattern has no length to hold back.
     */
    public bool $byLine;

    /**
     * How many bytes at the end of an unfinished text may belong to a known value, or to a
     * marker that keeps one from counting.
     */
    private int $reach;

    /**
     * A blank value is left out, as a credential that was never set: looked for, it would
     * be found between every two letters.
     *
     * @param list<Shape> $shapes
     * @param array<string> $known
     *
     * @throws InvalidRule where the marker cannot stand for a credential
     */
    public function __construct(
        public string $marker,
        private Keys $keys,
        private array $shapes,
        #[SensitiveParameter]
        array $known,
    ) {
        if (!self::standsAlone($marker)) {
            throw InvalidRule::marker($marker);
        }
        $this->byLine = $shapes !== [] || $keys->written !== [];
        $names = ['overlong', ''];
        $values = [];
        // With no value nothing is held back for one. A byte held back or let go more there
        // is let go whole by the next piece or the end, so the answer is the same.
        $reach = /* @infection-ignore-all */ 0;
        foreach ($known as $name => $value) {
            if (Meaning::blank($value)) {
                continue;
            }
            $values[\count($names)] = $value;
            $names[] = \is_string($name) ? "known:{$name}" : 'known';
            // With shapes or keys, a stream lets go at the end of a line, and only a value
            // of several lines can lie across one.
            if (!$this->byLine || strpbrk($value, Scan::BREAK) !== false) {
                $reach = max($reach, \strlen($value) + \strlen($marker));
            }
        }
        $this->known = $values;
        $this->reach = $reach;
        $this->firstKey = \count($names);
        foreach ($keys->written as $key) {
            $names[] = "key:{$key}";
        }
        $this->firstShape = \count($names);
        foreach ($shapes as $shape) {
            $names[] = "shape:{$shape->name}";
        }
        $this->names = $names;
        $this->keyLines = new KeyLines();
    }

    /** The name of the rule for what is under `key`, if there is one. */
    public function key(#[SensitiveParameter] string $key): ?string
    {
        $position = $this->keys->position($key);

        return $position === null ? null : $this->names[$this->firstKey + $position];
    }

    /**
     * How much to keep of the end of a line that is too long: what may begin a known
     * value, or the edge of a private key.
     */
    public function kept(): int
    {
        return max($this->reach, KeyLines::LONGEST_EDGE);
    }

    /** Changes what is `carried` for `text`, which is of a line too long to be read. */
    public function passed(#[SensitiveParameter] string $text, Carried $carried): void
    {
        if (array_any($this->shapes, static fn(Shape $shape): bool => $shape->block)) {
            $carried->open = $this->keyLines->passed($text, $carried->open);
        }
    }

    /**
     * How much of an unfinished `text` no later text can change the answer for. Its first
     * line ends at `ended`, so nothing before that is looked at.
     */
    public function settled(#[SensitiveParameter] string $text, int $ended): int
    {
        $seen = max(0, \strlen($text) - $this->reach);
        if (!$this->byLine) {
            return $seen;
        }
        $after = substr($text, $ended, max(0, $seen - $ended));
        $end = \strlen(rtrim($after, Scan::NO_BREAK));

        return $end === 0 ? 0 : $ended + $end;
    }

    /**
     * Everything the rules match in `text` that starts before `until`.
     *
     * The known values are looked for as they overlap, because the end of one may be the
     * start of another, and the leftmost alone would leave the rest of the second.
     *
     * `carried` is what the line before `text` left it and, after, what the line before
     * `until` leaves. The lines in `unread` are too long to be read.
     *
     * @param list<Span> $unread
     *
     * @return list<Span>
     */
    public function spans(#[SensitiveParameter] string $text, int $until, Carried $carried, array $unread = []): array
    {
        $markers = [];
        $length = \strlen($this->marker);
        for ($at = strpos($text, $this->marker); $at !== false; $at = strpos($text, $this->marker, $at + $length)) {
            $markers[] = new Span($at, $at + $length, self::MARKER);
        }
        $spans = [];
        foreach ($this->known as $order => $value) {
            $length = \strlen($value);
            for ($at = strpos($text, $value); $at !== false && $at < $until; $at = strpos($text, $value, $at + 1)) {
                if (!Span::overlap($markers, $at, $at + $length)) {
                    $spans[] = new Span($at, $at + $length, $order);
                }
            }
        }
        // The markers are in order, so those before `until` are the first, and their keys a
        // list already: `array_values` tells the type.
        $before = array_filter($markers, static fn(Span $marker): bool => $marker->start < $until);
        $markers = /* @infection-ignore-all */ array_values($before);
        if ($this->byLine) {
            $from = 0;
            foreach ($markers as $marker) {
                // In a line that is not read, a marker is text like the rest of it. A marker
                // is within one line, so it is in such a line where it shares text with one.
                if (!Span::overlap($unread, $marker->start, $marker->end)) {
                    $this->read($text, $from, $marker->start, $carried, $unread, $spans);
                    $from = $marker->end;
                    $carried->forget();
                }
            }
            $this->read($text, $from, $until, $carried, $unread, $spans);
        }

        return [...$spans, ...$markers];
    }

    /**
     * Where a text is cut instead of at `at`, if that is within a marker among `spans`:
     * where the marker starts.
     *
     * @param list<Span> $spans
     */
    public static function cut(array $spans, int $at): int
    {
        foreach ($spans as $span) {
            if ($span->order === self::MARKER && $span->end > $at) {
                return $span->start;
            }
        }

        return $at;
    }

    /**
     * Adds what the keys and the shapes match from `from` to `until`, line by line.
     *
     * @param list<Span> $unread
     * @param list<Span> $spans
     */
    private function read(
        #[SensitiveParameter]
        string $text,
        int $from,
        int $until,
        Carried $carried,
        array $unread,
        array &$spans,
    ): void {
        // What starts at `until` is a line that is empty, which carries what it was given.
        for ($start = $from; /* @infection-ignore-all */ $start <= $until; $start = $end + 1) {
            $end = $start + strcspn($text, Scan::BREAK, $start, $until - $start);
            $line = substr($text, $start, $end - $start);
            // A line within a key goes with its break, or a stream could not let go of the
            // break before it has seen the next line.
            $whole = min($until, $end + 1);
            if ($unread !== [] && Span::overlap($unread, $start, $end)) {
                $this->passed($line, $carried);
                if ($carried->open !== null) {
                    $spans[] = new Span($end, $whole, self::OVERLONG, true);
                }
                continue;
            }
            if ($carried->open !== null) {
                [$last, $carried->open] = $this->keyLines->read($line, $carried->open);
                if ($last !== null || $carried->open !== null) {
                    // The first of its line, so that it is what joins the marker before it.
                    $spans[] = new Span($start, $last === null ? $whole : $start + $last, self::OVERLONG, true);
                }
            }
            if ($line === '') {
                continue;
            }
            foreach ($this->fields($text, $line, $start, $end, $carried) as [$key, $valueStart, $valueEnd]) {
                $spans[] = new Span($start + $valueStart, $start + $valueEnd, $this->firstKey + $key);
            }
            foreach ($this->shapes as $position => $shape) {
                if ($shape->block) {
                    [$found, $open] = $this->keyLines->found($line);
                    $last = array_pop($found);
                    if ($last !== null) {
                        $carried->open = $open;
                        $found[] = [$last[0], $open === null ? $last[1] : $whole - $start];
                    }
                } else {
                    $found = $shape->found($line);
                }
                foreach ($found as [$shapeStart, $shapeEnd]) {
                    $spans[] = new Span($start + $shapeStart, $start + $shapeEnd, $this->firstShape + $position);
                }
            }
        }
    }

    /**
     * The values in `line`, which is `text` from `start` to `end`, and what of it is the
     * value of a key above.
     *
     * @return list<array{int, int, int}>
     */
    private function fields(
        #[SensitiveParameter]
        string $text,
        #[SensitiveParameter]
        string $line,
        int $start,
        int $end,
        Carried $carried,
    ): array {
        // Where a marker follows, the last word here was not the last of its line. Read as
        // if it were, each marker would uncover another one, and a line of nothing but keys
        // would be read once for every key.
        if (!isset($text[$end]) || self::breaks($text[$end])) {
            $line = rtrim($line, Scan::SPACE);
        }
        [$found, $below] = Fields::found($line, $this->keys);
        if ($carried->below !== null) {
            [$key, $indent] = $carried->below;
            $space = strspn($line, Scan::SPACE);
            if ($space < \strlen($line) && $space <= $indent) {
                $carried->below = null;
            } elseif ($space < \strlen($line)) {
                $found[] = [$key, $space, \strlen(rtrim($line, Scan::SPACE))];
            }
        }
        // What is after a marker is not at the margin, whatever is before it.
        if (!$carried->again && ($start === 0 || self::breaks($text[$start - 1]))) {
            $carried->below ??= $below;
        }

        return $found;
    }

    /**
     * Writes `text` from `from` to `until`, with a marker in place of each span, and one for
     * spans that overlap. What comes before `from` is already answered for, by a marker
     * written earlier.
     *
     * @param list<Span> $spans
     *
     * @return array{string, int} what is written, and how far past `until` the last marker
     *                            stands for
     */
    public function write(
        #[SensitiveParameter]
        string $text,
        int $from,
        int $until,
        array $spans,
        Report $report,
    ): array {
        usort($spans, static fn(Span $one, Span $other): int => $one->start === $other->start
            ? $one->order <=> $other->order
            : $one->start <=> $other->start);
        $out = '';
        foreach ($spans as $span) {
            if ($span->start > $from || ($span->start === $from && !$span->joins)) {
                $out .= substr($text, $from, $span->start - $from) . $this->mark($span->order, $report);
            }
            $from = max($from, $span->end);
        }

        return [$out . substr($text, $from, max(0, $until - $from)), max(0, $from - $until)];
    }

    /** One marker, for the rule of `order`. */
    public function mark(int $order, Report $report): string
    {
        if ($order !== self::MARKER) {
            $report->add($this->names[$order]);
        }

        return $this->marker;
    }

    /**
     * `text`, which was read `before` so often, without what the rules match.
     *
     * Read again until nothing is left to remove. Few texts leave something for a second
     * reading. A shape of the caller's may: one that asks for the end of a line finds one
     * where a marker stands. What still has something in it after {@see self::READINGS} goes
     * as a whole line, which leaves nothing.
     */
    public function redacted(#[SensitiveParameter] string $text, int $before, Report $report): string
    {
        for (; $before <= self::READINGS; ++$before) {
            $spans = $this->spans($text, \strlen($text), new Carried($before > 0));
            if (array_all($spans, static fn(Span $span): bool => $span->order === self::MARKER)) {
                break;
            }
            if ($before === self::READINGS) {
                $spans = self::wholeLines($text, $spans);
            }
            [$text] = $this->write($text, 0, \strlen($text), $spans, $report);
        }

        return $text;
    }

    /**
     * The lines of `text` in which one of `spans` starts. A marker alone is text like any
     * other here, and is written as it was.
     *
     * @param list<Span> $spans
     *
     * @return list<Span>
     */
    private static function wholeLines(#[SensitiveParameter] string $text, array $spans): array
    {
        // The spans are found line by line, and the markers after them are passed over. They
        // are put in order all the same, so that how they are found can change.
        // @infection-ignore-all
        usort($spans, static fn(Span $one, Span $other): int => $one->start <=> $other->start);
        $whole = [];
        $start = 0;
        $end = strcspn($text, Scan::BREAK);
        foreach ($spans as $span) {
            // No span starts at a break, so one that starts where this line ends is past it.
            while (/* @infection-ignore-all */ $span->start > $end) {
                $start = $end + 1;
                $end = $start + strcspn($text, Scan::BREAK, $start);
            }
            if ($span->order !== self::MARKER) {
                $whole[$start] ??= new Span($start, $end, $span->order);
            }
        }

        // What is written is put in order by where it starts: this tells the type.
        return /* @infection-ignore-all */ array_values($whole);
    }

    private static function breaks(string $byte): bool
    {
        return $byte === "\n" || $byte === "\r";
    }

    /**
     * Whether `marker` can be told from what is around it: one line, not blank, and not
     * ending the way it begins. `***` beside an asterisk could be found in two places, and a
     * second pass would read another text than the first wrote.
     *
     * It is text, UTF-8, as it is in every language: a marker is what a reader searches a
     * log for.
     */
    private static function standsAlone(string $marker): bool
    {
        for ($at = 1; $at < \strlen($marker); ++$at) {
            if (str_starts_with($marker, substr($marker, $at))) {
                return false;
            }
        }

        return preg_match('//u', $marker) === 1
            && !Meaning::blank($marker)
            && strpbrk($marker, Scan::BREAK) === false;
    }
}
