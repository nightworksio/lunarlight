<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Cassette\Body;
use Lunarlight\Cassette\Cassette;
use Lunarlight\Cassette\Exchange;
use Lunarlight\Cassette\Matching;
use Lunarlight\Cassette\ReadError;
use Lunarlight\Cassette\Refused;
use Lunarlight\Cassette\Replay;
use Lunarlight\Cassette\Scrub;
use Lunarlight\Cassette\Strayed;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\Method;
use Lunarlight\Http\PathTemplate;
use Lunarlight\Http\Request;
use Lunarlight\Http\TemplateError;
use Lunarlight\Redact\Shape;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;

/**
 * Every vector under `vectors/cassette/`, answered by the extension's classes as the crate's own
 * runner answers it: each cassette read, replayed or scrubbed as the vector asks. What an input
 * holds is in `vectors/cassette/README.md`.
 */
final class CassetteVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'cassette';

    /** The vector being answered, whose directory a file it names is read from. */
    private string $path = '';

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $this->path = $path;
        parent::testTheVectorIsAnswered($path);
    }

    protected function answer(Input $input): array
    {
        $file = $input->maybe('file');
        $text = $file === null
            ? json_encode($input->any('cassette'), JSON_THROW_ON_ERROR | JSON_PRESERVE_ZERO_FRACTION)
            : Files::read(\dirname($this->path) . '/' . $file);
        try {
            $cassette = $input->has('limits')
                ? new Cassette($text, $input->object('limits')->number('bytes'))
                : new Cassette($text);
            if ($file !== null && !$input->has('limits')) {
                self::assertSame($text, $cassette->written(), 'the file is written again byte for byte');
            }

            return ['ok' => match (true) {
                $input->has('requests') => self::replayed($input, $cassette),
                $input->has('scrub') => self::holds($cassette->scrubbed(self::scrub($input->object('scrub')))),
                default => self::holds($cassette),
            }];
        } catch (ReadError $unread) {
            return ['error' => $unread->reason, ...($unread->meant === null ? [] : ['meant' => $unread->meant])];
        } catch (Refused $refused) {
            return ['error' => $refused->reason];
        } catch (TemplateError $template) {
            // It is refused before a request is asked, so the runner reads none.
            $input->any('requests');

            return ['error' => $template->kind()];
        }
    }

    /**
     * What `cassette` holds, as a vector writes it.
     *
     * @return array<string, mixed>
     */
    private static function holds(Cassette $cassette): array
    {
        return [
            'recorded_at' => $cassette->recordedAt,
            'exchanges' => array_map(self::exchange(...), $cassette->exchanges()),
        ];
    }

    /** @return array<string, mixed> */
    private static function exchange(Exchange $read): array
    {
        $response = $read->response;

        return [
            'request' => [
                'method' => $read->request->method,
                'url' => $read->request->url(),
                'headers' => $read->request->headers(),
                'body' => self::body($read->request->body),
            ],
            ...($response === null ? ['failure' => $read->failure?->value] : ['response' => [
                'status' => $response->status,
                'headers' => $response->headers(),
                'body' => self::body($response->body),
            ]]),
            'latency_ms' => $read->latency,
            ...($read->unconnected === null ? [] : ['unconnected' => $read->unconnected->value]),
        ];
    }

    /** @return array<string, mixed> */
    private static function body(Body $read): array
    {
        $held = $read->held();
        self::assertSame($held === null ? null : \strlen($held), $read->length);
        if ($held === null) {
            return ['omitted' => $read->omitted];
        }
        self::assertNull($read->omitted);
        $form = mb_check_encoding($held, 'UTF-8') ? ['text' => $held] : ['base64' => base64_encode($held)];

        return [...$form, 'scrubbed' => $read->scrubbed];
    }

    /**
     * What a replay of `cassette` answers the requests of `input`.
     *
     * @return array<string, mixed>
     */
    private static function replayed(Input $input, Cassette $cassette): array
    {
        $matching = $input->object('matching');
        $replay = new Replay(
            $cassette,
            new Matching(
                array_map(static fn(string $path): PathTemplate => new PathTemplate($path), $matching->texts('paths')),
                $matching->has('query') ? $matching->texts('query') : null,
                $matching->texts('headers'),
            ),
            repeating: $input->any('repeating') === true,
            inOrder: $input->any('in_order') === true,
        );
        $answers = array_map(
            static fn(Input $asked): ?array => self::answered($replay, self::request($asked)),
            $input->objects('requests'),
        );
        [$unmatched, $unused] = self::strayed($replay);

        return ['answers' => $answers, 'unmatched' => $unmatched, 'unused' => $unused];
    }

    /** The request a vector writes. */
    private static function request(Input $asked): Request
    {
        $request = new Request(Method::from($asked->text('method')), $asked->text('url'));
        foreach ($asked->list('headers') as $pair) {
            self::assertIsArray($pair);
            [$name, $value] = $pair;
            self::assertIsString($name);
            self::assertIsString($value);
            $request = $request->header($name, SecretText::of($value));
        }

        return $request->body($asked->maybe('body') ?? '');
    }

    /**
     * What `replay` answers `request`, or null where nothing matched.
     *
     * @return array<string, mixed>|null
     */
    private static function answered(Replay $replay, Request $request): ?array
    {
        [$before] = self::strayed($replay);
        try {
            $response = $replay->send($request);
        } catch (HttpError $went) {
            return self::strayed($replay)[0] > $before ? null : ['failure' => $went->kind()];
        }

        return [
            'status' => $response->status,
            'headers' => self::pairs($response->headers()),
            'body' => $response->body()?->expose(),
        ];
    }

    /** @return list<array{string, string}> */
    private static function pairs(Headers $headers): array
    {
        return array_map(
            static fn(array $pair): array => [$pair[0], $pair[1]->expose()],
            $headers->pairs(),
        );
    }

    /**
     * How many requests `replay` held no answer to so far, and the places of the exchanges nothing
     * asked for.
     *
     * @return array{int, list<int>}
     */
    private static function strayed(Replay $replay): array
    {
        try {
            $replay->finish();
        } catch (Strayed $strayed) {
            return [\count($strayed->unmatched), array_column($strayed->unused, 'place')];
        }

        return [0, []];
    }

    /**
     * The scrub a vector asks for: the shapes it names beside those that ship, what it knows, and
     * what it replaces, renumbers and keeps.
     */
    private static function scrub(Input $given): Scrub
    {
        $shapes = array_map(
            static fn(Input $shape): Shape => $shape->has('after')
                ? Shape::segmentAfter($shape->text('name'), $shape->text('after'))
                : new Shape($shape->text('name'), $shape->text('pattern')),
            $given->objects('shapes'),
        );

        $scrub = new Scrub(shapes: [...Shape::standard(), ...$shapes]);
        foreach ($given->texts('knowing') as $known) {
            $scrub = $scrub->knowing(new Secret($known));
        }
        foreach ($given->list('replacing') as $pair) {
            self::assertIsArray($pair);
            [$from, $to] = $pair;
            self::assertIsString($from);
            self::assertIsString($to);
            $scrub = $scrub->replacing(new Secret($from), $to);
        }
        if ($given->has('renumbering')) {
            $ids = $given->object('renumbering');
            $scrub = $scrub->renumbering($ids->number('fewest'), $ids->number('most'), $ids->number('first'));
        }
        foreach ($given->texts('keeping') as $name) {
            $scrub = $scrub->keeping($name);
        }
        foreach ($given->texts('showing') as $name) {
            $scrub = $scrub->showing($name);
        }

        return $given->has('at_most') ? $scrub->atMost($given->number('at_most')) : $scrub;
    }
}
