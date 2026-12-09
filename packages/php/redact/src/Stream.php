<?php

declare(strict_types=1);

namespace Lunarlight\Redact;

use Lunarlight\Native\Redact\Stream as NativeStream;
use Lunarlight\Redact\Internal\Carried;
use Lunarlight\Redact\Internal\Held;
use Lunarlight\Redact\Internal\Rules;
use Lunarlight\Redact\Internal\Scan;
use Lunarlight\Redact\Internal\Span;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * Redacts text that arrives in pieces.
 *
 * A redactor matches text, so a secret cut in two by a read's buffer matches in neither
 * half and both halves are shown. A stream holds back what a later piece could still
 * change.
 *
 * **What it promises.** However the input is cut into pieces, what {@see self::push()} and
 * {@see self::finish()} answer, put together, is what {@see Redactor::text()} answers for
 * the whole of it, byte for byte, as long as no line is longer than the longest it reads
 * whole. A line that is longer comes out as one marker, however it was cut, and so do the
 * lines of a private key that begins in it.
 *
 * **What it holds back.**
 *
 * - With known values alone, and neither keys nor shapes: as many bytes as the longest of
 *   them and the marker have together.
 * - With keys or shapes as well: the line that has not ended. A pattern has no length, so
 *   no number of bytes would do, but none matches across a line break. Where a known value
 *   itself spans lines, the lines within its length of the end are held back too.
 * - A private key is the one thing that goes on past its line, and nothing of it is held.
 *   Its marker is written when the line it begins on ends, and each line after that is
 *   forgotten while it reads as a line of the key. So a key whose end never comes takes its
 *   own lines and not the rest of the log.
 * - Lines that read as a key's body with no beginning above them, as many as an end that
 *   has none runs back over: 128. One that is not ends them.
 * - What the redaction writes is read again, as often as a whole text is, since removing
 *   one thing can uncover another. Where a private key can be found, each of those readings
 *   holds the line of what it was handed that has not ended: a key that only a later
 *   reading finds goes on into the lines after it, as in a whole text, and what may be of it
 *   is held until it is known. Of that line only what follows its last marker is held,
 *   which is of one line of the text, read whole.
 *
 * So a stream shows a line when the line is over, or the lines of a body when they are, and
 * what is held is never more than those, the longest line for each reading, the piece being
 * read and the length of a known value.
 *
 * **Why an overlong line is removed.** It can be neither read whole nor held for ever.
 * Letting it go unread ships whatever is in it, and removing it loses the detail. Losing the
 * detail is the survivable one.
 *
 * Where ext-lunarlight of this version is loaded, it is the extension's stream, whose report
 * this one keeps up with.
 */
final readonly class Stream
{
    /** Which rules have fired in what was answered so far. */
    public Report $report;

    private ?SensitiveParameterValue $held;

    /** What the extension's stream had counted when this one last asked. */
    private ?Report $counted;

    /**
     * @internal {@see Redactor::stream()} makes one.
     *
     * @param ?SensitiveParameterValue $rules the {@see Rules}, unless the extension redacts
     * @param ?NativeStream $native the extension's stream, where it redacts
     */
    public function __construct(
        private ?SensitiveParameterValue $rules,
        private int $longestLine,
        private ?NativeStream $native = null,
    ) {
        $this->report = new Report();
        $this->counted = $native === null ? null : new Report();
        $this->held = $native === null ? new SensitiveParameterValue(new Held()) : null;
    }

    /**
     * Takes the next piece, and answers the redacted text that no later piece can change.
     *
     * A piece may end anywhere, in the middle of a character as readily as of a secret.
     */
    public function push(#[SensitiveParameter] string $piece): string
    {
        if ($this->native !== null) {
            return $this->counting($this->native->push($piece), $this->native);
        }
        $held = $this->held();
        $rules = $this->rules();
        $held->add($piece);
        $out = '';
        if ($rules->byLine) {
            $held->unbroken += strcspn($held->text, Scan::BREAK, $held->unbroken);
            $out = $this->cover($held, $rules);
        }
        $until = $rules->settled($held->text, $held->unbroken, $held->broken);
        if ($until !== 0) {
            $until = $this->heldBack($held, $rules, $until);
        }

        // What is settled is never less than nothing, and nothing is not answered for.
        return $until !== 0 ? $out . $this->release($held, $rules, $until) : $out;
    }

    /** Answers the rest, redacted as it stands: no more text is coming. */
    public function finish(): string
    {
        if ($this->native !== null) {
            return $this->counting($this->native->finish(), $this->native);
        }
        $held = $this->held();
        $rules = $this->rules();
        $out = $this->release($held, $rules, \strlen($held->text)) . $this->readAgain($held, $rules, '', true);
        $held->overlong = false;
        $held->carried = new Carried();

        return $out;
    }

    /** Where to let go instead of at `until`: before the lines of a body. */
    private function heldBack(Held $held, Rules $rules, int $until): int
    {
        if ($held->hold === null || $held->hold[0] !== $until) {
            // A line too long to read is not read for a key either.
            $carried = $held->overlong ? null : $held->carried;
            $held->hold = [$until, $rules->heldBack($held->text, $until, $carried)];
        }

        return $held->hold[1];
    }

    /**
     * Stands a marker for the first line held, where it is too long, and forgets what it can
     * of it unless it has ended.
     *
     * Not all of it: the last bytes may begin a known value of several lines, or a private
     * key, and the rest of that is still to come.
     */
    private function cover(Held $held, Rules $rules): string
    {
        $line = $held->unbroken;
        $out = '';
        if (!$held->overlong) {
            if ($line <= $this->longestLine) {
                return '';
            }
            if ($held->covered === 0) {
                $out = $rules->mark(Rules::OVERLONG, $this->report);
            }
        }
        $held->overlong = true;
        $held->covered = max($held->covered, $line);
        if ($line === \strlen($held->text)) {
            $rules->passed($held->text, $held->carried);
            $forgotten = max(0, $line - $rules->kept());
            $held->drop($forgotten);
            $held->covered -= $forgotten;
        }

        return $out;
    }

    /**
     * The lines up to `until` that are too long to be read.
     *
     * Every one of them has a byte: no line is too long before it has one more than the
     * longest, and what is kept of one is never nothing.
     *
     * @return list<Span>
     */
    private function unread(Held $held, int $until): array
    {
        $unread = [];
        // `until` is where a line ends, or all that is held does. So a look at it finds an
        // empty line, which is not too long, and a look past it ends at the same break.
        for (
            $start = 0;
            /* @infection-ignore-all equivalent: the line at until is empty */ $start < $until;
            $start = $end + 1
        ) {
            $end = $start + strcspn(
                $held->text,
                Scan::BREAK,
                $start,
                /* @infection-ignore-all equivalent: a look past until ends at the same break */
                $until - $start,
            );
            if ($end - $start > $this->longestLine || ($held->overlong && $start === 0)) {
                $unread[] = new Span($start, $end, Rules::OVERLONG);
            }
        }

        return $unread;
    }

    /** Answers for what is held up to `until`. */
    private function release(Held $held, Rules $rules, int $until): string
    {
        $unread = $rules->byLine ? $this->unread($held, $until) : [];
        $spans = [...$rules->spans($held->text, $until, $held->carried, $unread), ...$unread];
        // A line is let go of whole, so what is next is another.
        $held->overlong = false;
        if (!$rules->byLine) {
            // A marker that is already there is let go of whole, or the rest of it would be
            // read as text. One that starts where this ends is written whole and covered
            // after, as one that starts before it would be.
            $until = Rules::cut($spans, $until);
        }
        [$written, $held->covered] = $rules->write($held->text, $held->covered, $until, $spans, $this->report);
        $held->drop($until);

        return $this->readAgain($held, $rules, $written, false);
    }

    /**
     * What the first reading `written` comes to once it is read again as often as the whole
     * text is, or as much of it as is known: all of it at the `end` of the text.
     *
     * Where no private key can go on past its line, nothing is carried from one line to the
     * next when a text is read again, and what is written is read again at once. Where one
     * can, each reading after the first reads only the lines of what it is handed that have
     * ended, and holds the rest until they do. A later reading that reads nothing new, while
     * none after it holds anything, leaves the rest as it is.
     *
     * What is held is the end of one unended line of what each reading wrote, after its last
     * marker: a marker is a wall that nothing after it changes how what is before it reads.
     * Two lines of the text are joined in what is written only where a marker stands for the
     * break between them, so what follows the last marker is of one line that was read
     * whole. Each of the {@see Rules::READINGS} holds no more than the longest line, then.
     */
    private function readAgain(Held $held, Rules $rules, #[SensitiveParameter] string $written, bool $end): string
    {
        if (!$rules->followsKeys()) {
            return $rules->redacted($written, 1, $this->report);
        }
        $deepest = -1;
        foreach ($held->again as $index => $again) {
            $deepest = $again->holds() ? $index : $deepest;
        }
        $text = $written;
        foreach ($held->again as $index => $again) {
            $given = $again->unended . $text;
            $broken = \strlen(rtrim($given, Scan::NO_BREAK));
            $walled = strrpos($given, $rules->marker, $broken);
            $ended = match (true) {
                $end => \strlen($given),
                $walled === false => $broken,
                default => $walled + \strlen($rules->marker),
            };
            $again->unended = substr($given, $ended);
            $given = substr($given, 0, $ended);
            $read = $rules->reading($given, $index + 1, $again->carried, $this->report);
            if ($end) {
                $again->carried = new Carried(true);
            }
            $text = $read ?? $given;
            if ($read === null && $index >= $deepest) {
                break;
            }
        }

        return $text;
    }

    /** `out`, once what `native` counted since it was last asked is added to the report. */
    private function counting(#[SensitiveParameter] string $out, NativeStream $native): string
    {
        $counted = $this->counted;
        \assert($counted !== null);
        $more = [];
        foreach ($native->report->toArray() as $rule => $count) {
            $more[$rule] = $count - $counted->count($rule);
        }
        $this->report->added($more);
        $counted->added($more);

        return $out;
    }

    private function held(): Held
    {
        $held = $this->held?->getValue();
        \assert($held instanceof Held);

        return $held;
    }

    private function rules(): Rules
    {
        $rules = $this->rules?->getValue();
        \assert($rules instanceof Rules);

        return $rules;
    }
}
