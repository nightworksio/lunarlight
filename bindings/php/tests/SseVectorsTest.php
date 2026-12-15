<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Sse\Frame;
use Lunarlight\Sse\Limits;
use Lunarlight\Sse\Parser;
use Lunarlight\Sse\Reconnect;
use Lunarlight\Sse\SseError;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use RuntimeException;

/**
 * Every vector under `vectors/sse/`, answered by the extension's classes as the crate's own runner
 * answers it. A case's kind is told by its directories, `parse/` and `write/`; the shapes are
 * written at the head of `crates/lunarlight-sse/tests/vectors.rs`.
 *
 * Each stream is fed whole, a byte at a time, and cut in two at every byte, and one of at most
 * {@see self::EVERY_WAY} bytes cut in every way there is; every way gives the one answer. Each
 * frame is read back, and the event, the last event id and the retry read are the frame's own.
 */
final class SseVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'sse';

    /** The longest stream fed cut in every way there is. */
    private const int EVERY_WAY = 12;

    protected function answer(Input $input): array
    {
        $case = (string) $this->dataName();

        return match (true) {
            str_starts_with($case, 'parse/') => self::parsed($input, $case),
            str_starts_with($case, 'write/') => self::written($input, $case),
            default => throw new RuntimeException("no kind of case {$case}"),
        };
    }

    /**
     * The answer every split the vectors ask for gives, which is the same for each.
     *
     * @return array<string, mixed>
     */
    private static function parsed(Input $input, string $case): array
    {
        $text = $input->maybe('stream');
        $encoded = $input->maybe('stream_base64');
        $bytes = match (true) {
            $text !== null && $encoded === null => $text,
            $text === null && $encoded !== null => base64_decode($encoded, true),
            default => throw new RuntimeException("{$case}: give `stream` or `stream_base64`"),
        };
        if ($bytes === false) {
            throw new RuntimeException("{$case}: `stream_base64` is no Base64");
        }
        $limits = new Limits();
        if ($input->has('limits')) {
            $bounds = $input->object('limits');
            $limits = $limits
                ->line($bounds->number('line'))
                ->event($bounds->number('event'))
                ->held($bounds->number('held'));
        }
        $retry = $input->any('retry');
        try {
            $resumed = Reconnect::resuming($input->maybe('last_event_id') ?? '');
        } catch (SseError $refused) {
            return ['error' => $refused->kind()];
        }
        if (\is_int($retry)) {
            $resumed = $resumed->withRetry($retry);
        }

        $whole = self::fed($limits, $resumed, [$bytes]);
        foreach (self::splits($bytes) as $split) {
            if (self::fed($limits, $resumed, $split) !== $whole) {
                throw new RuntimeException("{$case}: fed as " . json_encode($split) . ', it answers otherwise');
            }
        }

        return $whole;
    }

    /**
     * Every way the stream is fed besides whole: a byte at a time, cut in two at every byte, and,
     * for a short one, cut in every way there is.
     *
     * @return list<list<string>>
     */
    private static function splits(string $bytes): array
    {
        $length = \strlen($bytes);
        $splits = [str_split($bytes, 1)];
        for ($place = 0; $place <= $length; $place++) {
            $splits[] = [substr($bytes, 0, $place), substr($bytes, $place)];
        }
        if ($length <= self::EVERY_WAY && $length > 1) {
            for ($chosen = 0; $chosen < 1 << ($length - 1); $chosen++) {
                $chunks = [];
                $start = 0;
                for ($place = 1; $place < $length; $place++) {
                    if (($chosen & (1 << ($place - 1))) !== 0) {
                        $chunks[] = substr($bytes, $start, $place - $start);
                        $start = $place;
                    }
                }
                $chunks[] = substr($bytes, $start);
                $splits[] = $chunks;
            }
        }

        return $splits;
    }

    /**
     * The answer to a stream fed in `chunks`, in the vectors' shape.
     *
     * @param list<string> $chunks
     * @return array<string, mixed>
     */
    private static function fed(Limits $limits, Reconnect $resumed, array $chunks): array
    {
        $parser = new Parser($limits, $resumed);
        $events = [];
        foreach ($chunks as $chunk) {
            try {
                $events = [...$events, ...$parser->feed($chunk)];
            } catch (SseError $refused) {
                return ['error' => $refused->kind()];
            }
        }
        $reconnect = $parser->finish();

        return ['ok' => [
            'events' => array_map(
                static fn($event): array => ['name' => $event->name, 'data' => $event->data(), 'id' => $event->id],
                $events,
            ),
            'last_event_id' => $reconnect->lastEventId,
            'retry' => $reconnect->retry,
        ]];
    }

    /**
     * The frame written, and read back as the frame it is.
     *
     * @return array<string, mixed>
     */
    private static function written(Input $input, string $case): array
    {
        $comment = $input->maybe('comment');
        $retry = $input->any('retry');
        $id = $input->maybe('id');
        $name = $input->maybe('name');
        $data = $input->maybe('data');

        $frame = new Frame();
        try {
            $frame = $comment === null ? $frame : $frame->comment($comment);
            $frame = \is_int($retry) ? $frame->retry($retry) : $frame;
            $frame = $id === null ? $frame : $frame->id($id);
            $frame = $name === null ? $frame : $frame->name($name);
        } catch (SseError $refused) {
            return ['error' => $refused->kind()];
        }
        $frame = $data === null ? $frame : $frame->data($data);
        $wire = $frame->write();

        $parser = new Parser();
        $events = $parser->feed($wire);
        $reconnect = $parser->finish();
        $read = array_map(static fn($event): array => [$event->name, $event->data()], $events);
        $meant = $data === null
            ? []
            : [[$name === null || $name === '' ? 'message' : $name, str_replace(["\r\n", "\r"], "\n", $data)]];
        $kept = $id !== null && self::carried($id) ? $id : null;
        if (
            $read !== $meant
            || ($kept !== null && ($reconnect->lastEventId ?? '') !== $kept)
            || $reconnect->retry !== (\is_int($retry) ? $retry : null)
        ) {
            throw new RuntimeException("{$case}: the frame is not read back as the frame it is");
        }

        return ['ok' => $wire];
    }

    /** Whether a `Last-Event-ID` header carries `id`, so a reconnection keeps it. */
    private static function carried(string $id): bool
    {
        try {
            Reconnect::resuming($id);

            return true;
        } catch (SseError) {
            return false;
        }
    }
}
