<?php

declare(strict_types=1);

namespace Lunarlight\Sse;

use InvalidArgumentException;
use Override;
use SensitiveParameter;
use SensitiveParameterValue;
use Stringable;

/**
 * One event, or a comment, as a server writes it into the stream, so that nothing in it can start
 * a field of its own.
 *
 * Every value is written on lines of its own, and a reader splits lines at `\r\n`, `\r` and `\n`
 * alike, so a line break inside a value is the one way to start a field nobody wrote. Data and
 * comments are split at each and written as several lines, which a reader of data joins again
 * with `\n`: data that held `\r\n` or `\r` arrives with `\n` in their place. An id and a name have
 * no such form, so one holding a line break is refused, and so is an id holding NUL, which a
 * reader would ignore.
 *
 * The fields are written in one order, comment, `retry`, `id`, `event`, `data`, and the frame ends
 * with a blank line, which dispatches it. A frame with an id and no data sets the last event id
 * and dispatches nothing; a frame with only a comment is what a server says to show it is still
 * there. Its data and its comment are held in a `SensitiveParameterValue`, so a dump of a frame
 * shows how long they are and never what they say.
 */
final class Frame implements Stringable
{
    /** What the frame holds, as {@see Frame::held()} reads it. */
    private SensitiveParameterValue $held;

    /** A frame with nothing in it yet. */
    public function __construct()
    {
        $this->held = new SensitiveParameterValue(
            ['comment' => null, 'retry' => null, 'id' => null, 'name' => null, 'data' => null],
        );
    }

    /** A frame carrying `data`, which a reader dispatches as a `message`. */
    public static function message(#[SensitiveParameter] string $data): self
    {
        return new self()->data($data);
    }

    /**
     * A frame of `text` as a comment alone, which every reader passes over: what keeps a quiet
     * connection from looking dead.
     */
    public static function commentOnly(#[SensitiveParameter] string $text): self
    {
        return new self()->comment($text);
    }

    /** The same frame, carrying `data`. Data that is empty is still dispatched, as an event whose data is empty. */
    public function data(#[SensitiveParameter] string $data): self
    {
        return $this->with('data', $data);
    }

    /** The same frame, with `text` as a comment before its fields. */
    public function comment(#[SensitiveParameter] string $text): self
    {
        return $this->with('comment', $text);
    }

    /**
     * The same frame, setting the last event id to `id`. An empty id sets it to nothing, so a
     * reconnection sends none.
     *
     * @throws SseError {@see Reason::IdBreaksLine} where `id` holds `\r` or `\n`, and
     *                  {@see Reason::IdHoldsNull} where it holds NUL
     */
    public function id(#[SensitiveParameter] string $id): self
    {
        if (strpbrk($id, "\r\n") !== false) {
            throw new SseError(Reason::IdBreaksLine);
        }
        if (str_contains($id, "\0")) {
            throw new SseError(Reason::IdHoldsNull);
        }

        return $this->with('id', $id);
    }

    /**
     * The same frame, naming its event `name`. An empty name is the default, `message`.
     *
     * @throws SseError {@see Reason::NameBreaksLine} where `name` holds `\r` or `\n`
     */
    public function name(string $name): self
    {
        if (strpbrk($name, "\r\n") !== false) {
            throw new SseError(Reason::NameBreaksLine);
        }

        return $this->with('name', $name);
    }

    /**
     * The same frame, asking the client to wait `milliseconds` before it reconnects.
     *
     * @throws SseError {@see Reason::RetryTooLong} where it is longer than
     *                  {@see Reconnect::LONGEST_RETRY}, which a reader ignores
     * @throws InvalidArgumentException where it is negative
     */
    public function retry(int $milliseconds): self
    {
        Reconnect::milliseconds($milliseconds);

        return $this->with('retry', $milliseconds);
    }

    /** The frame as the stream carries it, ending with the blank line that dispatches it. */
    public function write(): string
    {
        $held = $this->held();
        $wire = '';
        foreach ($held['comment'] === null ? [] : self::pieces($held['comment']) as $line) {
            $wire .= ':' . self::written($line);
        }
        if ($held['retry'] !== null) {
            $wire .= 'retry:' . self::written((string) $held['retry']);
        }
        if ($held['id'] !== null) {
            $wire .= 'id:' . self::written($held['id']);
        }
        if ($held['name'] !== null) {
            $wire .= 'event:' . self::written($held['name']);
        }
        foreach ($held['data'] === null ? [] : self::pieces($held['data']) as $line) {
            $wire .= 'data:' . self::written($line);
        }

        return $wire . "\n";
    }

    /** The frame as the stream carries it, as {@see Frame::write()} writes it. */
    #[Override]
    public function __toString(): string
    {
        return $this->write();
    }

    /** @return array{name: ?string, id: ?string, retry: ?int, data_bytes: ?int, comment_bytes: ?int} */
    public function __debugInfo(): array
    {
        $held = $this->held();

        return [
            'name' => $held['name'],
            'id' => $held['id'],
            'retry' => $held['retry'],
            'data_bytes' => $held['data'] === null ? null : \strlen($held['data']),
            'comment_bytes' => $held['comment'] === null ? null : \strlen($held['comment']),
        ];
    }

    /** @return array{comment: ?string, retry: ?int, id: ?string, name: ?string, data: ?string} */
    private function held(): array
    {
        /** @var array{comment: ?string, retry: ?int, id: ?string, name: ?string, data: ?string} */
        return $this->held->getValue();
    }

    /** The same frame, with its field `field` set to `value`. */
    private function with(#[SensitiveParameter] string $field, #[SensitiveParameter] string|int $value): self
    {
        $frame = clone $this;
        $frame->held = new SensitiveParameterValue([$field => $value] + $this->held());

        return $frame;
    }

    /**
     * The lines of `text` as a reader will split them: at `\r\n`, `\r` and `\n`, with an empty
     * line before, between or after each break.
     *
     * @return list<string>
     */
    private static function pieces(#[SensitiveParameter] string $text): array
    {
        return explode("\n", str_replace(["\r\n", "\r"], "\n", $text));
    }

    /**
     * The rest of a field's line: the value after one space, which a reader takes off, so a value
     * that starts with a space keeps it. An empty value is written with no space.
     */
    private static function written(#[SensitiveParameter] string $value): string
    {
        return ($value === '' ? '' : " {$value}") . "\n";
    }
}
