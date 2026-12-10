<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use Lunarlight\Yaml\Reason;
use Lunarlight\Yaml\Style;
use Lunarlight\Yaml\YamlError;
use SensitiveParameter;

/**
 * The walk of a text's events, looking for what a path names, as the Rust crate's edit walks them.
 * The text is one {@see \Lunarlight\Yaml\Yaml::read()} reads.
 *
 * @internal
 */
final class Walker
{
    /** How far a mapping made on the way is indented, where the text does not say. */
    private const int STEP = 2;

    /** @var list<int> the byte each character starts at */
    private array $starts = [];

    /** @var list<string> */
    private array $characters;

    /** @var list<Frame> */
    private array $open = [];

    /** How far the text indents a block mapping within another, once a mapping has shown it. */
    private ?int $step = null;

    /** @param list<string> $path */
    public function __construct(
        #[SensitiveParameter]
        private readonly string $text,
        #[SensitiveParameter]
        private readonly array $path,
    ) {
        $this->characters = mb_str_split($text, 1, 'UTF-8');
        $at = 0;
        foreach ($this->characters as $character) {
            $this->starts[] = $at;
            $at += \strlen($character);
        }
    }

    /**
     * What the path names. The document's own value is on the path, so the walk ends at the value
     * the path names, or at a collection on the path that closes without the next step: a text
     * that reads has one or the other.
     *
     * @throws YamlError `mismatch`, `not_scalar` or `shared`, where the path cannot be followed
     */
    public function walk(): Found
    {
        $parser = new Parser($this->characters);
        do {
            $event = $parser->next() ?? throw new YamlError(Reason::NoPath, $this->text, 0);
            $found = $this->take($event, $this->byte($event->at->index), $this->byte($event->end()->index));
        } while ($found === null);

        return $found;
    }

    /** The byte the character `index` starts at: the end of the text for one past it. */
    private function byte(int $index): int
    {
        return $this->starts[$index] ?? \strlen($this->text);
    }

    /** @throws YamlError */
    private function take(Event $event, int $start, int $end): ?Found
    {
        switch ($event->kind) {
            case EventKind::Scalar:
                $frame = $this->open[\count($this->open) - 1] ?? null;
                if ($frame !== null && $frame->mapping && $frame->key === null) {
                    $this->key($frame, $event->text);

                    return null;
                }

                return $this->scalar($event, $start, $end);
            case EventKind::Alias:
                if ($this->slot()[0] !== null) {
                    throw new YamlError(Reason::Shared, $this->text, $start);
                }
                $this->ended($end);

                return null;
            case EventKind::SequenceStart:
            case EventKind::MappingStart:
                $this->opened($event->kind === EventKind::MappingStart, $event->anchor, $start, $end);

                return null;
            case EventKind::SequenceEnd:
            case EventKind::MappingEnd:
                // An end has the collection it ends open.
                $closed = array_splice($this->open, -1);

                return array_map(fn(Frame $frame): ?Found => $this->closed($frame, $end), $closed)[0];
            default:
                return null;
        }
    }

    /** @throws YamlError */
    private function scalar(Event $event, int $start, int $end): ?Found
    {
        [$depth, $flow] = $this->slot();
        if ($depth === null) {
            // A block scalar ends past the blank lines after it, which stay with it where a key is
            // added after it: a block that keeps its last line breaks reads them as its own.
            $this->ended($end);

            return null;
        }
        if ($depth < \count($this->path)) {
            throw new YamlError(Reason::Mismatch, $this->text, $start);
        }
        if ($event->anchor !== 0) {
            throw new YamlError(Reason::Shared, $this->text, $start);
        }
        $end = match ($event->style) {
            Style::Literal, Style::Folded => self::trimmed($this->text, $end),
            // The parser's quoted scalar goes on over the comment after its closing quote, which is
            // no part of it.
            Style::Single, Style::Double => self::closing($this->text, Reading::own($this->text, $start)),
            Style::Plain => $end,
        };
        $last = $this->open[\count($this->open) - 1] ?? null;
        $member = $last?->mapping === true;
        $holder = match (true) {
            $last === null || $last->flow => null,
            $last->mapping => $last->column,
            default => self::dash($this->text, $start),
        };

        return Found::scalar($start, $end, $event->style, $event->text, $flow, $member, $event->tagged, $holder);
    }

    /** The mapping `frame` has the key `name`, which starts at `start`. */
    private function key(Frame $frame, string $name): void
    {
        $frame->key = $name;
    }

    /** @throws YamlError */
    private function opened(bool $mapping, int $anchor, int $start, int $end): void
    {
        [$depth] = $this->slot();
        if ($depth !== null) {
            if ($depth === \count($this->path)) {
                throw new YamlError(Reason::NotScalar, $this->text, $start);
            }
            if ($anchor !== 0) {
                throw new YamlError(Reason::Shared, $this->text, $start);
            }
            if (!$mapping && self::index($this->path[$depth] ?? '') === null) {
                throw new YamlError(Reason::Mismatch, $this->text, $start);
            }
        }
        // A flow collection's event ends past its bracket; a block collection's is empty, or ends
        // at its first key after an anchor. A mapping of one pair inside a flow sequence, `[a: 1]`,
        // has no bracket of its own, and is flow as all it stands in is.
        $last = $this->open[\count($this->open) - 1] ?? null;
        $before = substr($this->text, 0, $end);
        $flow = $last?->flow === true
            || str_ends_with($before, '[') || str_ends_with($before, '{');
        // A block mapping's event ends where its first entry starts, at its key or at the `?` before
        // it, past any anchor: the column its keys are written at.
        $column = $mapping && !$flow ? self::column($this->text, $end) : null;
        $parent = $last?->column;
        // A block mapping within another stands deeper than it.
        if ($this->step === null && $parent !== null && $column !== null) {
            $this->step = $column - $parent;
        }
        $this->open[] = new Frame($mapping, $flow, $start, $depth, $column, $end);
    }

    /** The innermost collection, `closed`, closes, its event ending at `end`. */
    private function closed(Frame $closed, int $end): ?Found
    {
        $last = $closed->flow ? $end : $closed->end;
        // A collection on the path that has the next step never closes: the walk ends at the value
        // that step names, or deeper. One that closes does not have it.
        if ($closed->depth !== null) {
            return Found::missing(
                $closed->at,
                $closed->depth,
                $closed->mapping,
                $closed->mapping && !$closed->flow,
                $closed->column ?? 0,
                $this->step ?? self::STEP,
                $last,
            );
        }
        $this->ended($last);

        return null;
    }

    /**
     * Where the value the text stands at is on the path: how many steps of it name the value,
     * where they all do, and whether it stands in a flow collection. The innermost collection
     * moves on to its next key or item.
     *
     * @return array{?int, bool}
     */
    private function slot(): array
    {
        $frame = $this->open[\count($this->open) - 1] ?? null;
        if ($frame === null) {
            return [0, false];
        }
        $key = $frame->key;
        $frame->key = null;
        $next = $frame->index++;
        $step = $frame->depth === null ? null : $this->path[$frame->depth] ?? null;
        if ($step === null) {
            return [null, $frame->flow];
        }
        $names = $frame->mapping ? $key === $step : self::index($step) === $next;

        return [$names ? $frame->depth + 1 : null, $frame->flow];
    }

    /** The innermost collection's last value ends at `end`. */
    private function ended(int $end): void
    {
        $frame = $this->open[\count($this->open) - 1] ?? null;
        if ($frame !== null) {
            $frame->end = max($frame->end, $end);
        }
    }

    /** The index `step` names: decimal digits without a leading zero, within a PHP integer. */
    public static function index(#[SensitiveParameter] string $step): ?int
    {
        if (preg_match('/^(?:0|[1-9][0-9]*)$/D', $step) !== 1) {
            return null;
        }
        $index = filter_var($step, FILTER_VALIDATE_INT);

        return $index === false ? null : $index;
    }

    /**
     * Where the quoted scalar whose quote is at byte `at` ends: past its closing quote. A `'` is
     * written twice inside single quotes, and `\` escapes the character after it inside double quotes.
     */
    private static function closing(#[SensitiveParameter] string $text, int $at): int
    {
        // Read a run at a time: a pattern that repeats a run or an escape counts each against
        // PCRE's limits, and without its JIT gives up on a scalar of some hundred thousand escapes.
        $quote = $text[$at];
        $stops = $quote === "'" ? "'" : '"\\';
        do {
            $at += 1 + strcspn($text, $stops, $at + 1);
            $escaped = ($text[$at] ?? '') === '\\' || ($quote === "'" && ($text[$at + 1] ?? '') === "'");
            $at += $escaped ? 1 : 0;
        } while ($escaped);

        return $at + 1;
    }

    /**
     * The column of byte `at`: how many bytes stand before it on its line, past a byte order mark
     * that starts the line, which is no part of it to the parser.
     */
    private static function column(#[SensitiveParameter] string $text, int $at): int
    {
        $before = substr($text, 0, $at);
        $line = max((int) strrpos("\n" . $before, "\n"), (int) strrpos("\n" . $before, "\r"));
        while (substr($before, $line, 3) === "\u{FEFF}") {
            $line += 3;
        }

        return $at - $line;
    }

    /**
     * The column of the `-` that the line of byte `start` holds just before it, past white space
     * alone: that of the item a scalar at `start` is.
     */
    private static function dash(#[SensitiveParameter] string $text, int $start): ?int
    {
        $before = rtrim(substr($text, 0, $start), " \t");

        return str_ends_with($before, '-') ? self::column($text, \strlen($before) - 1) : null;
    }

    /** `end` moved back over the white space and the line breaks before it. */
    private static function trimmed(#[SensitiveParameter] string $text, int $end): int
    {
        return \strlen(rtrim(substr($text, 0, $end), " \t\n\r"));
    }

    /**
     * Whether two texts read as the same events, wherever each is. A text the parser refuses reads
     * as the events before the refusal.
     */
    public static function alike(#[SensitiveParameter] string $one, #[SensitiveParameter] string $other): bool
    {
        return self::events($one) === self::events($other);
    }

    /**
     * The events `text` reads as, without where each is, up to the first the parser refuses.
     *
     * @return list<array{EventKind, int, bool, string, Style}>
     */
    private static function events(#[SensitiveParameter] string $text): array
    {
        $parser = new Parser(mb_str_split($text, 1, 'UTF-8'));
        $found = [];
        try {
            while (($event = $parser->next()) !== null) {
                // A text is only asked against itself with its last line ended, which changes a
                // scalar's text where it changes anything, and never an event's kind alone.
                // @infection-ignore-all equivalent: no text asked differs by a kind alone
                $found[] = [$event->kind, $event->anchor, $event->tagged, $event->text, $event->style];
            }
        } catch (ScanError) {
            // What the parser refuses ends the events.
        }

        return $found;
    }

    /** The line end of the text's first line, or `\n` for a text of one line. */
    public static function lineEnd(#[SensitiveParameter] string $text): string
    {
        $at = strcspn($text, "\n\r");
        if (($text[$at] ?? "\n") === "\n") {
            return "\n";
        }

        return ($text[$at + 1] ?? '') === "\n" ? "\r\n" : "\r";
    }

    /** Where the line `end` is on ends, past its line end, or `end` itself where a line starts. */
    public static function afterLine(#[SensitiveParameter] string $text, int $end): int
    {
        if ($end === 0 || \in_array($text[$end - 1] ?? '', ["\n", "\r"], true)) {
            return $end;
        }
        $at = $end + strcspn($text, "\n\r", $end);
        if ($at >= \strlen($text)) {
            return \strlen($text);
        }

        return $at + (substr($text, $at, 2) === "\r\n" ? 2 : 1);
    }
}
