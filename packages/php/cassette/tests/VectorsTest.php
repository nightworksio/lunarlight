<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Tests;

use Closure;
use Lunarlight\Cassette\Body;
use Lunarlight\Cassette\Cassette;
use Lunarlight\Cassette\Exchange;
use Lunarlight\Cassette\Limits;
use Lunarlight\Cassette\Matching;
use Lunarlight\Cassette\ReadError;
use Lunarlight\Cassette\Replay;
use Lunarlight\Cassette\Sent;
use Lunarlight\Cassette\Strayed;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\Response;
use Lunarlight\Http\Unanswered;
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
        $inOrder = $input->any('in_order') === true;
        $limited = $input->has('limits');
        $limits = $limited ? new Limits($input->object('limits')->number('bytes')) : new Limits();
        try {
            $cassette = Cassette::fromJson($text, $limits);
        } catch (ReadError $refused) {
            return $refused->meant === null
                ? ['error' => $refused->kind]
                : ['error' => $refused->kind, 'meant' => $refused->meant];
        }
        // A vector that sets the limits is not held to writing the file again.
        if ($file !== null && !$limited) {
            self::assertSame($text, $cassette->toJson(), 'the file is written as it was read');
        }

        return ['ok' => $input->has('requests')
            ? self::replayed($cassette, $requests, $matching, $repeating, $inOrder)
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
            'url' => $request->url(),
            'headers' => $request->headers(),
            'body' => self::body($request->body()),
        ]];
        $read += $answer instanceof Unanswered ? ['failure' => $answer->value] : ['response' => [
            'status' => $answer->status,
            'headers' => $answer->headers(),
            'body' => self::body($answer->body()),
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
        $bytes = $body->bytes();
        if ($bytes === null) {
            return ['omitted' => $body->omitted?->value];
        }
        $form = preg_match('//u', $bytes) === 1 ? ['text' => $bytes] : ['base64' => base64_encode($bytes)];

        return [...$form, 'scrubbed' => $body->scrubbed];
    }

    /**
     * What a replay answers to the requests, asked of the replay itself and through each
     * client it is adapted to, which answer the same wherever the client can say the request.
     *
     * @param list<Input> $requests
     *
     * @return array<string, mixed>
     */
    private static function replayed(
        Cassette $cassette,
        array $requests,
        Matching $matching,
        bool $repeating,
        bool $inOrder,
    ): array {
        $sent = [];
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
            $sent[] = new Sent($asked->text('method'), $asked->text('url'), $headers, $asked->text('body'));
        }
        $replay = static function () use ($cassette, $matching, $repeating, $inOrder): Replay {
            $replay = new Replay($cassette)->matching($matching);
            $replay = $repeating ? $replay->repeating() : $replay;

            return $inOrder ? $replay->inOrder() : $replay;
        };
        $own = self::answers(
            $replay(),
            $sent,
            static fn(Replay $replay, Sent $request): array => self::received($replay->send($request)),
        );
        foreach ([Clients::psr18(...), Clients::symfony(...)] as $client) {
            if (array_all($sent, Clients::says(...))) {
                self::assertSame(
                    Vector::json(self::kept($own)),
                    Vector::json(self::answers($replay(), $sent, $client)),
                    'a client the replay is adapted to answers as the replay does',
                );
            }
        }

        return $own;
    }

    /** @return array{status: int, body: ?string} */
    private static function received(Response $response): array
    {
        return ['status' => $response->status, 'body' => $response->body()];
    }

    /**
     * `answered` as a client gives it, which has an empty body where none was kept.
     *
     * @param array<string, mixed> $answered
     *
     * @return array<string, mixed>
     */
    private static function kept(array $answered): array
    {
        self::assertIsArray($answered['answers']);
        $answered['answers'] = array_map(
            static fn(mixed $answer): mixed => \is_array($answer) && \array_key_exists('body', $answer)
                ? ['status' => $answer['status'], 'body' => $answer['body'] ?? '']
                : $answer,
            $answered['answers'],
        );

        return $answered;
    }

    /**
     * @param list<Sent> $requests
     * @param Closure(Replay, Sent): array{status: int, body: ?string} $ask
     *
     * @return array<string, mixed>
     */
    private static function answers(Replay $replay, array $requests, Closure $ask): array
    {
        $answers = [];
        foreach ($requests as $request) {
            $before = \count(self::unmatched($replay));
            try {
                $answers[] = $ask($replay, $request);
            } catch (HttpError $unanswered) {
                $refused = \count(self::unmatched($replay)) > $before;
                $answers[] = $refused ? null : ['failure' => $unanswered->unanswered->value];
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
