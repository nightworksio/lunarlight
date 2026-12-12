<?php

declare(strict_types=1);

namespace Lunarlight\Sse\Tests;

use Lunarlight\Sse\Frame;
use Lunarlight\Sse\Limits;
use Lunarlight\Sse\Parser;
use Lunarlight\Sse\Reconnect;
use Lunarlight\Sse\SseError;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use RuntimeException;

/**
 * Each vector of `vectors/sse/`, answered as the Rust crate's `tests/vectors.rs` describes them:
 * each stream fed whole, a byte at a time, cut in two at every byte, and, where it is at most
 * twelve bytes, cut in every way there is, every way giving the one answer; and each frame
 * written, then read back as the frame it is.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'sse';

    /** The longest stream fed cut in every way there is. */
    private const int EVERY_WAY = 12;

    #[Override]
    protected function answer(Input $input): array
    {
        return $input->has('stream') || $input->has('stream_base64') ? self::parsed($input) : self::written($input);
    }

    /** @return array<string, mixed> */
    private static function parsed(Input $input): array
    {
        $bytes = $input->maybe('stream') ?? base64_decode($input->text('stream_base64'), true);
        if ($bytes === false) {
            throw new RuntimeException('stream_base64 is no base64');
        }
        $limits = new Limits();
        if ($input->has('limits')) {
            $bounds = $input->object('limits');
            $limits = $limits->line($bounds->number('line'))
                ->event($bounds->number('event'))
                ->held($bounds->number('held'));
        }
        // An id to resume from that a header cannot carry is refused before the stream is read.
        try {
            $resumed = Reconnect::resuming($input->maybe('last_event_id') ?? '');
        } catch (SseError $error) {
            return ['error' => $error->kind];
        }
        if ($input->has('retry')) {
            $resumed = $resumed->withRetry($input->number('retry'));
        }
        $whole = self::fed($limits, $resumed, [$bytes]);
        $splits = [str_split($bytes)];
        for ($place = 0; $place <= \strlen($bytes); ++$place) {
            $splits[] = self::cut($bytes, [$place]);
        }
        if (\strlen($bytes) <= self::EVERY_WAY) {
            foreach (self::everyWay(\strlen($bytes)) as $places) {
                $splits[] = self::cut($bytes, $places);
            }
        }
        foreach ($splits as $chunks) {
            self::assertSame($whole, self::fed($limits, $resumed, $chunks), 'fed as ' . json_encode($chunks));
        }

        return $whole;
    }

    /**
     * The answer to a stream fed in `chunks`, in the vectors' shape.
     *
     * @param list<string> $chunks
     *
     * @return array<string, mixed>
     */
    private static function fed(Limits $limits, Reconnect $resumed, array $chunks): array
    {
        $parser = new Parser($limits, $resumed);
        $events = [];
        try {
            foreach ($chunks as $chunk) {
                $parser->feed($chunk, $events);
            }
        } catch (SseError $error) {
            return ['error' => $error->kind];
        }
        $reconnect = $parser->finish();

        return ['ok' => [
            'events' => array_map(
                static fn($event): array => ['name' => $event->name, 'data' => $event->data(), 'id' => $event->id],
                $events,
            ),
            'last_event_id' => $reconnect->lastEventId(),
            'retry' => $reconnect->retry(),
        ]];
    }

    /**
     * Every way of cutting `length` bytes into chunks, as the places they are cut.
     *
     * @return list<list<int>>
     */
    private static function everyWay(int $length): array
    {
        $ways = [];
        $places = max(0, $length - 1);
        for ($chosen = 0; $chosen < 1 << $places; ++$chosen) {
            $ways[] = array_values(array_filter(
                range(1, max(1, $length - 1)),
                static fn(int $place): bool => $place < $length && ($chosen & (1 << ($place - 1))) !== 0,
            ));
        }

        return $ways;
    }

    /**
     * @param list<int> $places
     *
     * @return list<string>
     */
    private static function cut(string $bytes, array $places): array
    {
        $chunks = [];
        $start = 0;
        foreach ([...$places, \strlen($bytes)] as $place) {
            $chunks[] = substr($bytes, $start, $place - $start);
            $start = $place;
        }

        return $chunks;
    }

    /** @return array<string, mixed> */
    private static function written(Input $input): array
    {
        $frame = new Frame();
        $comment = $input->maybe('comment');
        if ($comment !== null) {
            $frame = $frame->comment($comment);
        }
        $retry = $input->has('retry') ? $input->number('retry') : null;
        $id = $input->maybe('id');
        $name = $input->maybe('name');
        $data = $input->maybe('data');
        try {
            $frame = $retry === null ? $frame : $frame->retry($retry);
            $frame = $id === null ? $frame : $frame->id($id);
            $frame = $name === null ? $frame : $frame->name($name);
        } catch (SseError $error) {
            return ['error' => $error->kind];
        }
        if ($data !== null) {
            $frame = $frame->data($data);
        }
        $wire = $frame->write();
        $parser = new Parser();
        $events = [];
        $parser->feed($wire, $events);
        $reconnect = $parser->finish();
        if ($data !== null) {
            self::assertCount(1, $events);
            self::assertSame($name === null || $name === '' ? 'message' : $name, $events[0]->name);
            self::assertSame(str_replace(["\r\n", "\r"], "\n", $data), $events[0]->data());
        } else {
            self::assertSame([], $events);
        }
        // An id a header cannot carry is not kept for the next connection.
        if ($id !== null && Reconnect::carried($id)) {
            self::assertSame($id, $reconnect->lastEventId() ?? '');
        }
        self::assertSame($retry, $reconnect->retry());

        return ['ok' => $wire];
    }
}
