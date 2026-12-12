<?php

declare(strict_types=1);

namespace Lunarlight\Sse;

use Lunarlight\Bytes\Utf8;
use Lunarlight\Sse\Internal\Gathered;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * Reads the bytes of one connection's stream, in whatever chunks they arrive, into events, as
 * the Rust crate `lunarlight-sse` reads them.
 *
 * A chunk may end inside a line, inside a character, inside `\r\n` or inside the byte order mark,
 * so the start of a line is held until its end arrives, and an event until a blank line ends it.
 * A carriage return ends its line at once; a line feed right after it, in this chunk or the next,
 * is the same line end and is passed over. A line is decoded as UTF-8 once it is whole, a sequence
 * that is not UTF-8 as U+FFFD, as the standard's decoder does: no line end is inside a character,
 * so this is the text the whole stream decodes to.
 *
 * It holds at most its {@see Limits}, each counted in the stream's own bytes at the place in the
 * stream where it is passed, so where a chunk ends changes nothing. Past one, it refuses and reads
 * nothing more. When the stream ends, an event that no blank line completed is dropped, as the
 * standard says: {@see Parser::finish()} hands back what the next connection needs.
 */
final class Parser
{
    /** The byte order mark, which a stream may open with and which is no part of its first line. */
    private const string BOM = "\xEF\xBB\xBF";

    /** The name of an event whose stream named none. */
    private const string MESSAGE = 'message';

    /** Whether the stream's first bytes may still be a byte order mark. */
    private bool $opening = true;

    /** Whether the last byte read was a carriage return, which a line feed right after it belongs to. */
    private bool $afterReturn = false;

    /** What it holds of the stream, which no dump of it shows. */
    private SensitiveParameterValue $held;

    /** The last event id dispatched, which the next connection sends back. */
    private string $lastEventId;

    /** The reconnection time asked for, in milliseconds. */
    private ?int $retry;

    private ?SseError $refused = null;

    /**
     * A parser for a connection: a first one, or one that resumes from `reconnect`. An event with
     * no `id` of its own carries the id the last connection dispatched, as a browser's
     * `EventSource` gives it.
     */
    public function __construct(private readonly Limits $limits = new Limits(), Reconnect $reconnect = new Reconnect())
    {
        $this->lastEventId = $reconnect->lastEventId() ?? '';
        $this->held = new SensitiveParameterValue(new Gathered($this->lastEventId));
        $this->retry = $reconnect->retry();
    }

    /**
     * Reads `chunk`, the next bytes of the stream, and adds each event it completes to `events`,
     * in order.
     *
     * @param list<Event> $events
     *
     * @param-out list<Event> $events
     *
     * @throws SseError where the stream passes one of the {@see Limits}. The events the stream
     *                  completed before that place are on `events`, and nothing after it is read:
     *                  each later call throws the same refusal.
     */
    public function feed(#[SensitiveParameter] string $chunk, #[SensitiveParameter] array &$events): void
    {
        if ($this->refused !== null) {
            throw new SseError($this->refused->reason, $this->refused->limit);
        }
        try {
            $this->read($chunk, $events);
        } catch (SseError $refused) {
            $this->refused = $refused;
            $this->held = new SensitiveParameterValue(new Gathered(''));

            throw $refused;
        }
    }

    /** What the next connection needs: the last event id dispatched and the wait asked for, as they are now. */
    public function reconnect(): Reconnect
    {
        return new Reconnect($this->lastEventId, $this->retry);
    }

    /**
     * The stream has ended: an event that no blank line completed is dropped, and what the next
     * connection needs is handed back.
     */
    public function finish(): Reconnect
    {
        return $this->reconnect();
    }

    /** What it holds of the stream. */
    private function held(): Gathered
    {
        /** @var Gathered */
        return $this->held->getValue();
    }

    /** @return array{limits: Limits, pending_bytes: int, data_bytes: int, reconnect: Reconnect, refused: ?string} */
    public function __debugInfo(): array
    {
        return [
            'limits' => $this->limits,
            'pending_bytes' => \strlen($this->held()->pending),
            'data_bytes' => \strlen($this->held()->data),
            'reconnect' => $this->reconnect(),
            'refused' => $this->refused?->kind,
        ];
    }

    /**
     * @param list<Event> $events
     *
     * @param-out list<Event> $events
     *
     * @throws SseError
     */
    private function read(#[SensitiveParameter] string $chunk, #[SensitiveParameter] array &$events): void
    {
        if (!$this->opening) {
            $this->lines($chunk, $events);

            return;
        }
        $this->held()->pending .= $chunk;
        if (\strlen($this->held()->pending) < 3 && str_starts_with(self::BOM, $this->held()->pending)) {
            return;
        }
        $this->opening = false;
        $opened = $this->held()->pending;
        $this->held()->pending = '';
        $this->lines(str_starts_with($opened, self::BOM) ? substr($opened, 3) : $opened, $events);
    }

    /**
     * @param list<Event> $events
     *
     * @param-out list<Event> $events
     *
     * @throws SseError
     */
    private function lines(#[SensitiveParameter] string $chunk, #[SensitiveParameter] array &$events): void
    {
        $rest = $chunk;
        if ($this->afterReturn && $rest !== '') {
            $this->afterReturn = false;
            $rest = str_starts_with($rest, "\n") ? substr($rest, 1) : $rest;
        }
        while (($end = strcspn($rest, "\r\n")) < \strlen($rest)) {
            $line = $this->held()->pending . substr($rest, 0, $end);
            $this->held()->pending = '';
            $this->within(\strlen($line));
            $this->line($line, $events);
            // What follows the byte that ended the line.
            $after = substr($rest, $end + 1);
            if ($rest[$end] === "\r" && $after === '') {
                $this->afterReturn = true;
            } elseif ($rest[$end] === "\r" && str_starts_with($after, "\n")) {
                $after = substr($after, 1);
            }
            $rest = $after;
        }
        $this->held()->pending .= $rest;
        $this->within(\strlen($this->held()->pending));
    }

    /**
     * Whether a line of `length` bytes, whole or still arriving, is within the limits.
     *
     * A line grows a byte at a time however it is cut into chunks, so of two limits it passes, the
     * one it passed first is named: the one with less room for it, and the line's own where they
     * have the same. That way the refusal is the same for every split of the stream.
     *
     * @throws SseError
     */
    private function within(int $length): void
    {
        // What is held is never more than the most: a line it took was within the room, and adds
        // no more than its own length, data and a break after it or a name in place of the last.
        $room = $this->limits->mostHeld() - \strlen($this->held()->data) - \strlen($this->held()->name);
        $tooLong = $length > $this->limits->mostLine();
        $tooMuch = $length > $room;
        if ($tooLong && (!$tooMuch || $room >= $this->limits->mostLine())) {
            throw new SseError(Reason::LineTooLong, $this->limits->mostLine());
        }
        if ($tooMuch) {
            throw new SseError(Reason::HeldTooMuch, $this->limits->mostHeld());
        }
    }

    /**
     * One whole line, its end taken off.
     *
     * @param list<Event> $events
     *
     * @param-out list<Event> $events
     *
     * @throws SseError
     */
    private function line(#[SensitiveParameter] string $line, #[SensitiveParameter] array &$events): void
    {
        if ($line === '') {
            $this->dispatch($events);

            return;
        }
        $colon = strpos($line, ':');
        if ($colon === 0) {
            return;
        }
        [$field, $value] = $colon === false ? [$line, ''] : [substr($line, 0, $colon), substr($line, $colon + 1)];
        if (str_starts_with($value, ' ')) {
            $value = substr($value, 1);
        }
        if ($field === 'event') {
            $this->held()->name = $value;
        } elseif ($field === 'data') {
            $this->gather($value);
        } elseif ($field === 'id' && !str_contains($value, "\0")) {
            $this->held()->id = $value;
        } elseif ($field === 'retry') {
            $this->retry = self::milliseconds($value) ?? $this->retry;
        }
    }

    /**
     * A `data` value, added to the data joined so far with a `\n` after it.
     *
     * @throws SseError
     */
    private function gather(#[SensitiveParameter] string $value): void
    {
        if (\strlen($this->held()->data) + \strlen($value) > $this->limits->mostEvent()) {
            throw new SseError(Reason::EventTooLarge, $this->limits->mostEvent());
        }
        $this->held()->data .= $value . "\n";
    }

    /**
     * A blank line: the last event id is set, kept for the next connection where a header can carry
     * it, and an event dispatched where any data was gathered.
     *
     * @param list<Event> $events
     *
     * @param-out list<Event> $events
     */
    private function dispatch(#[SensitiveParameter] array &$events): void
    {
        $id = Utf8::lossy($this->held()->id);
        if (Reconnect::carried($id)) {
            $this->lastEventId = $id;
        }
        $name = $this->held()->name;
        $data = $this->held()->data;
        $this->held()->name = '';
        $this->held()->data = '';
        if ($data === '') {
            return;
        }
        $events[] = new Event(
            $name === '' ? self::MESSAGE : Utf8::lossy($name),
            Utf8::lossy(substr($data, 0, -1)),
            $id === '' ? null : $id,
        );
    }

    /**
     * A `retry` value as milliseconds: ASCII digits and nothing else, at least one, and no more
     * than {@see Reconnect::MOST_RETRY}. Anything else is ignored.
     */
    private static function milliseconds(#[SensitiveParameter] string $value): ?int
    {
        if ($value === '' || strspn($value, '0123456789') !== \strlen($value)) {
            return null;
        }
        $digits = ltrim($value, '0');
        $longest = (string) Reconnect::MOST_RETRY;
        $past = \strlen($digits) > \strlen($longest)
            || (\strlen($digits) === \strlen($longest) && strcmp($digits, $longest) > 0);

        return $past ? null : (int) $digits;
    }
}
