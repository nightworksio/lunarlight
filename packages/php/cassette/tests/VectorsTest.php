<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Tests;

use Lunarlight\Cassette\Body;
use Lunarlight\Cassette\Cassette;
use Lunarlight\Cassette\Exchange;
use Lunarlight\Cassette\Failure;
use Lunarlight\Cassette\Matching;
use Lunarlight\Cassette\ReadError;
use Lunarlight\Cassette\Replay;
use Lunarlight\Cassette\Sent;
use Lunarlight\Cassette\Strayed;
use Lunarlight\Cassette\Unanswered;
use Lunarlight\Tools\Files;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;

/**
 * Each vector reads a cassette, and replays it where it holds requests, as
 * `vectors/cassette/README.md` describes them. A file a vector names is also written again, byte
 * for byte, from what was read of it.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'cassette';

    protected function answer(Input $input): array
    {
        $file = $input->maybe('file');
        $text = $file === null ? self::written($input->any('cassette')) : self::file($file);
        $requests = $input->objects('requests');
        $matching = self::matching($input->object('matching'));
        $repeating = $input->any('repeating') === true;
        try {
            $cassette = Cassette::fromJson($text);
        } catch (ReadError $refused) {
            return ['error' => $refused->kind];
        }
        if ($file !== null) {
            self::assertSame($text, $cassette->toJson(), 'the file is written as it was read');
        }

        return ['ok' => $input->has('requests')
            ? self::replayed($cassette, $requests, $matching, $repeating)
            : self::read($cassette)];
    }

    /** The cassette a vector holds, as the text of its file. */
    private static function written(mixed $cassette): string
    {
        $json = json_encode($cassette, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE);

        return str_replace(Vector::NUL, '\u0000', $json);
    }

    /** The text of the file a vector names, from the directory of the vectors. */
    private static function file(string $path): string
    {
        self::assertStringStartsWith('../', $path);

        return Files::read(Files::repository('vectors/cassette/' . substr($path, 3)));
    }

    private static function matching(Input $rules): Matching
    {
        $matching = new Matching();
        foreach ($rules->texts('paths') as $template) {
            $matching = $matching->path($template);
        }
        foreach ($rules->texts('headers') as $name) {
            $matching = $matching->header($name);
        }

        return $rules->has('query') ? $matching->query($rules->texts('query')) : $matching;
    }

    /** @return array<string, mixed> what a reader makes of the cassette */
    private static function read(Cassette $cassette): array
    {
        return [
            'recorded_at' => $cassette->recordedAt?->format('Y-m-d\TH:i:s\Z'),
            'exchanges' => array_map(self::exchange(...), $cassette->exchanges),
        ];
    }

    /** @return array<string, mixed> */
    private static function exchange(Exchange $exchange): array
    {
        $request = $exchange->request;
        $answer = $exchange->answer;
        $read = ['request' => [
            'method' => $request->method,
            'url' => $request->url,
            'headers' => $request->headers,
            'body' => self::body($request->body),
        ]];
        $read += $answer instanceof Failure ? ['failure' => $answer->value] : ['response' => [
            'status' => $answer->status,
            'headers' => $answer->headers,
            'body' => self::body($answer->body),
        ]];

        return [...$read, 'latency_ms' => $exchange->latencyMs];
    }

    /**
     * A body as a vector writes it: its form and what it holds, or why it is left out.
     *
     * @return array<string, mixed>
     */
    private static function body(Body $body): array
    {
        if ($body->bytes === null) {
            return ['omitted' => $body->omitted?->value];
        }
        $form = preg_match('//u', $body->bytes) === 1
            ? ['text' => $body->bytes]
            : ['base64' => base64_encode($body->bytes)];

        return [...$form, 'scrubbed' => $body->scrubbed];
    }

    /**
     * What a replay of `cassette` answers to each of `requests`.
     *
     * @param list<Input> $requests
     *
     * @return array<string, mixed>
     */
    private static function replayed(Cassette $cassette, array $requests, Matching $matching, bool $repeating): array
    {
        $replay = new Replay($cassette)->matching($matching);
        if ($repeating) {
            $replay->repeating();
        }
        $answers = [];
        foreach ($requests as $asked) {
            $headers = array_map(
                static function (mixed $header): array {
                    self::assertIsArray($header);
                    [$name, $value] = $header;
                    self::assertIsString($name);
                    self::assertIsString($value);

                    return [$name, $value];
                },
                $asked->list('headers'),
            );
            $before = \count(self::unmatched($replay));
            try {
                $sent = new Sent($asked->text('method'), $asked->text('url'), $headers, $asked->text('body'));
                $response = $replay->send($sent);
                $answers[] = ['status' => $response->status, 'body' => $response->body];
            } catch (Unanswered $unanswered) {
                $refused = \count(self::unmatched($replay)) > $before;
                $answers[] = $refused ? null : ['failure' => $unanswered->kind->value];
            }
        }
        try {
            $replay->finish();
            $unused = [];
        } catch (Strayed $strayed) {
            $unused = array_column($strayed->unused, 0);
        }

        return ['answers' => $answers, 'unmatched' => \count(self::unmatched($replay)), 'unused' => $unused];
    }

    /** @return list<string> each request the replay held no answer to */
    private static function unmatched(Replay $replay): array
    {
        try {
            $replay->finish();
        } catch (Strayed $strayed) {
            return $strayed->unmatched;
        }

        return [];
    }
}
