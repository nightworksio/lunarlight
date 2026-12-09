<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Utf8;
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
    public const int READINGS = 8;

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
     * @param list<array{?string, string}> $known each value, and the name a report gives it
     *
     * @throws InvalidRule where the marker cannot stand for a credential
     */
    public function __construct(
        public string $marker,
        private Keys $keys,
        #[SensitiveParameter]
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
        $reach = /* @infection-ignore-all equivalent: the next piece or the end lets the same bytes go */ 0;
        foreach ($known as [$name, $value]) {
            if (Meaning::blank($value)) {
                continue;
            }
            $values[\count($names)] = $value;
            $names[] = $name === null ? 'known' : "known:{$name}";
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

    /** Whether `key` is one of the settings' keys, whose value goes whatever it says. */
    public function setting(#[SensitiveParameter] string $key): bool
    {
        return $this->keys->isSetting($key);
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
     * line ends at `ended`, so nothing before that is looked at, and its last break is just
     * before `broken`, so that a long last line is not looked through again for each piece
     * of it.
     */
    public function settled(#[SensitiveParameter] string $text, int $ended, int $broken): int
    {
        $seen = max(0, \strlen($text) - $this->reach);
        if (!$this->byLine) {
            return $seen;
        }
        if ($broken <= $seen) {
            return $broken > $ended ? $broken : 0;
        }
        $after = substr($text, $ended, max(0, $seen - $ended));
        $end = \strlen(rtrim($after, Scan::NO_BREAK));

        return $end === 0 ? 0 : $ended + $end;
    }

    /**
     * Where to let go of an unfinished `text` instead of at `until`, the start of a line:
     * before the lines of a key's body that an end in a line still to come could run back
     * over. The lines of a key that was open before `text`, as `carried` says, are none of
     * those.
     */
    public function heldBack(#[SensitiveParameter] string $text, int $until, ?Carried $carried): int
    {
        if (!array_any($this->shapes, static fn(Shape $shape): bool => $shape->block)) {
            return $until;
        }
        $floor = $this->afterKey(substr($text, 0, $until), $carried?->open);
        $start = $this->runStart(
            $text,
            $floor,
            $until,
            fn(int $start, int $end): ?array => $this->keyLines->mayBeBody(substr($text, $start, $end - $start)),
        );

        // The line it is in is let go of whole.
        return $start === null ? $until : \strlen(rtrim(substr($text, 0, $start), Scan::NO_BREAK));
    }

    /**
     * Where the lines of `text` that are of the key that is `open` before it end: at the
     * first that is not one, or at the end of `text`.
     */
    private function afterKey(#[SensitiveParameter] string $text, ?int $open): int
    {
        if ($open === null) {
            return 0;
        }
        for ($start = 0; ; $start = $end + 1) {
            $end = $start + strcspn($text, Scan::BREAK, $start);
            [$last, $open] = $this->keyLines->read(substr($text, $start, $end - $start), $open);
            if ($last !== null || $open === null) {
                return $start;
            }
            if ($end === \strlen($text)) {
                return $end;
            }
        }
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
    public function spans(
        #[SensitiveParameter]
        string $text,
        int $until,
        Carried $carried,
        #[SensitiveParameter]
        array $unread = [],
    ): array {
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
        $markers = /* @infection-ignore-all equivalent: the keys are a list already */ array_values($before);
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
    public static function cut(#[SensitiveParameter] array $spans, int $at): int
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
        #[SensitiveParameter]
        array $unread,
        #[SensitiveParameter]
        array &$spans,
    ): void {
        // Where the lines of a key that was open end, as an end with no beginning runs back
        // over none of them: they are its own.
        $floor = $from;
        // What starts at `until` is a line that is empty, which carries what it was given.
        for (
            $start = $from;
            /* @infection-ignore-all equivalent: the line at until is empty */ $start <= $until;
            $start = $end + 1
        ) {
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
            $fresh = $carried->open === null;
            if ($carried->open !== null) {
                [$last, $carried->open] = $this->keyLines->read($line, $carried->open);
                if ($last !== null || $carried->open !== null) {
                    // The first of its line, so that it is what joins the marker before it.
                    $spans[] = new Span($start, $last === null ? $whole : $start + $last, self::OVERLONG, true);
                    $floor = $whole;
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
            if ($fresh) {
                $this->runBack($text, $floor, $start, $end, $unread, $spans);
            }
        }
    }

    /**
     * Adds the private key that ends in the line of `text` from `start` to `end` where none
     * began before it: the lines of its body right above it, after `floor`, and its end.
     *
     * @param list<Span> $unread
     * @param list<Span> $spans
     */
    private function runBack(
        #[SensitiveParameter]
        string $text,
        int $floor,
        int $start,
        int $end,
        #[SensitiveParameter]
        array $unread,
        #[SensitiveParameter]
        array &$spans,
    ): void {
        $order = array_find_key($this->shapes, static fn(Shape $shape): bool => $shape->block);
        if ($order === null) {
            return;
        }
        $last = $this->keyLines->firstEnd(substr($text, $start, $end - $start));
        if ($last === null) {
            return;
        }
        $before = KeyLines::count(substr($text, $start, $last[0]));
        $first = $this->runStart(
            $text,
            $floor,
            $start,
            fn(int $from, int $to): ?array => $unread !== [] && Span::overlap($unread, $from, $to)
                ? null
                : $this->keyLines->body(substr($text, $from, $to - $from), $before),
        );
        if ($first !== null) {
            $spans[] = new Span($first, $start + $last[1], $this->firstShape + $order);
        }
    }

    /**
     * Where the body of a key begins whose lines end right above the line at `at`, read back
     * from it as far as `floor` and as {@see KeyLines::RUN} lines: at the last word of the
     * first of them. `body` is where that word is in a line that can be of one. The nearest
     * may be of any length, as a key's last line is; the others are full. Nothing where none
     * is, as a word on a line of its own is no key.
     *
     * @param callable(int, int): ?array{int, int} $body
     */
    private function runStart(#[SensitiveParameter] string $text, int $floor, int $at, callable $body): ?int
    {
        $first = null;
        for ($taken = 0; $taken < KeyLines::RUN; ++$taken) {
            $line = self::previous($text, $floor, $at);
            $word = $line === null ? null : $body(...$line);
            if ($line === null || $word === null) {
                break;
            }
            $full = $word[1] - $word[0] >= KeyLines::FULL;
            if ($taken > 0 && !$full) {
                break;
            }
            // The nearest line alone may be short, and a short one is no start.
            if ($full) {
                $first = $line[0] + $word[0];
            }
            $at = $line[0];
        }

        return $first;
    }

    /**
     * The line before the one that starts at `at`, where it starts at `floor` or after it.
     *
     * @return ?array{int, int}
     */
    private static function previous(#[SensitiveParameter] string $text, int $floor, int $at): ?array
    {
        $end = $at - 1;
        if ($end < $floor) {
            return null;
        }
        // A Windows break is one.
        if ($text[$end] === "\n" && $end > $floor && $text[$end - 1] === "\r") {
            --$end;
        }
        $start = $end;
        while ($start > $floor && !self::breaks($text[$start - 1])) {
            --$start;
        }

        return [$start, $end];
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
        #[SensitiveParameter]
        array $spans,
        Report $report,
    ): array {
        $spans = Lists::sorted($spans, static fn(Span $one, Span $other): int => $one->start === $other->start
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
            $read = $this->reading($text, $before, new Carried($before > 0), $report);
            if ($read === null) {
                break;
            }
            $text = $read;
        }

        return $text;
    }

    /**
     * `text`, which was read `before` so often, with each match replaced once, or the line it
     * is in where that is {@see self::READINGS} times, or nothing where there is none. It
     * goes on from lines that left `carried`, and leaves it to the lines after it.
     */
    public function reading(
        #[SensitiveParameter]
        string $text,
        int $before,
        Carried $carried,
        Report $report,
    ): ?string {
        $spans = $this->spans($text, \strlen($text), $carried);
        if (array_all($spans, static fn(Span $span): bool => $span->order === self::MARKER)) {
            return null;
        }
        if ($before === self::READINGS) {
            $spans = self::wholeLines($text, $spans);
        }

        return $this->write($text, 0, \strlen($text), $spans, $report)[0];
    }


    /**
     * The lines of `text` in which one of `spans` starts. A marker alone is text like any
     * other here, and is written as it was.
     *
     * @param list<Span> $spans
     *
     * @return list<Span>
     */
    private static function wholeLines(#[SensitiveParameter] string $text, #[SensitiveParameter] array $spans): array
    {
        // The spans are found line by line, and the markers after them are passed over. They
        // are put in order all the same, so that how they are found can change.
        // @infection-ignore-all equivalent: the spans are found in this order
        $spans = Lists::sorted($spans, static fn(Span $one, Span $other): int => $one->start <=> $other->start);
        $whole = [];
        $start = 0;
        $end = strcspn($text, Scan::BREAK);
        foreach ($spans as $span) {
            // No span starts at a break, so one that starts where this line ends is past it.
            while (/* @infection-ignore-all equivalent: no span starts at a break */ $span->start > $end) {
                $start = $end + 1;
                $end = $start + strcspn($text, Scan::BREAK, $start);
            }
            if ($span->order !== self::MARKER) {
                $whole[$start] ??= new Span($start, $end, $span->order);
            }
        }

        // What is written is put in order by where it starts: this tells the type.
        return /* @infection-ignore-all equivalent: it is read in order, whatever its keys */ array_values($whole);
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

        return Utf8::is($marker)
            && !Meaning::blank($marker)
            && strpbrk($marker, Scan::BREAK) === false;
    }
}
