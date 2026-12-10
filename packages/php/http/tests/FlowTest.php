<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use LogicException;
use Lunarlight\Http\Done;
use Lunarlight\Http\Flow;
use Lunarlight\Http\Flows;
use Lunarlight\Http\IdempotencyKey;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\Send;
use Lunarlight\Http\Step;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Tools\Dumps;
use Override;
use PHPUnit\Framework\TestCase;

final class FlowTest extends TestCase
{
    public function testAFlowFollowsEachPageItIsPointedToUntilItIsDone(): void
    {
        $pages = new class implements Flow {
            public int $count = 0;

            #[Override]
            public function start(): Request
            {
                $this->count = 0;

                return new Request('GET', 'https://api.example/items');
            }

            /** @return Step<int> */
            #[Override]
            public function answer(Response $response): Step
            {
                ++$this->count;
                foreach ($response->links() as $link) {
                    if ($link->is('next')) {
                        return new Send(new Request('GET', $link->target()->expose()));
                    }
                }

                return new Done($this->count);
            }
        };
        $asked = [];
        $found = Flows::run($pages, static function (Request $request) use (&$asked): Response {
            $asked[] = $request->url->expose();

            return new Response(
                200,
                \count($asked) < 3
                    ? [['Link', '<https://api.example/items?page=' . (\count($asked) + 1) . '>; rel=next']]
                    : [],
                '',
            );
        });
        self::assertSame(3, $found);
        self::assertSame(
            ['https://api.example/items', 'https://api.example/items?page=2', 'https://api.example/items?page=3'],
            $asked,
        );
    }

    public function testARequestIsAValueThatShowsNothingItCarries(): void
    {
        $request = new Request(
            'POST',
            'https://api.example/a',
            [
                ['Authorization', SecretText::of('Bearer ')->thenSecret(Secret::of('t'))],
                ['authorization', SecretText::of('x')],
            ],
            '{}',
            10,
        );
        self::assertSame('Bearer t', $request->header('AUTHORIZATION')?->expose());
        self::assertNull($request->header('accept'));
        self::assertFalse($request->repeats());
        self::assertSame(
            [
                'method' => 'POST',
                'url' => 'https://api.example/a',
                'headers' => ['Authorization: Bearer [REDACTED]', 'authorization: x'],
                'body' => '2 bytes',
            ],
            $request->__debugInfo(),
        );
        $plain = new Request('GET', 'https://api.example');
        self::assertSame(
            [[], null, Request::MOST, 32 << 20],
            [$plain->headers, $plain->body(), $plain->mostBytes, Request::MOST],
        );
        self::assertSame('none', $plain->__debugInfo()['body']);
        self::assertSame([null, '2 bytes'], [$plain->exposedBody(), $request->__debugInfo()['body']]);
        $sealed = new Request('POST', 'https://api.example', [], Secret::of('secret=hunter2'));
        self::assertSame(['secret=hunter2', '14 bytes'], [$sealed->exposedBody(), $sealed->__debugInfo()['body']]);
        self::assertStringNotContainsString('hunter2', var_export($sealed, true) . json_encode($sealed));
        $written = new Request('POST', 'https://api.example', [], '{"password":"hunter2"}');
        self::assertStringNotContainsString('hunter2', Dumps::of($written) . Dumps::of($sealed));
        self::assertSame('{"password":"hunter2"}', $written->body());
        self::assertSame('{}', $request->exposedBody());
        $replaced = $request->replacing('AUTHORIZATION', SecretText::of('y'));
        self::assertSame(
            [['AUTHORIZATION', 'y']],
            array_map(static fn(array $header): array => [$header[0], $header[1]->expose()], $replaced->headers),
        );
        self::assertSame(
            ['POST', 'https://api.example/a', '{}', 10, false],
            [
                $replaced->method,
                $replaced->url->expose(),
                $replaced->body(),
                $replaced->mostBytes,
                $replaced->repeatable,
            ],
        );
        $keyed = $request->idempotent(IdempotencyKey::new('k'));
        self::assertTrue($keyed->replacing('X', SecretText::of('x'))->repeatable);
        self::assertTrue($plain->repeats());
        self::assertTrue(new Request('HEAD', 'https://api.example')->repeats());
    }

    public function testARequestWhoseUrlCarriesATokenShowsNoneOfIt(): void
    {
        $url = SecretText::of('https://api.telegram.example/bot')
            ->thenSecret(Secret::of('123:hunter2'))
            ->then('/send');
        $bearer = SecretText::of('Bearer ')->thenSecret(Secret::of('t0k'));
        $request = new Request('POST', $url, [['Authorization', $bearer]]);
        self::assertSame('https://api.telegram.example/bot123:hunter2/send', $request->url->expose());
        self::assertSame('https://api.telegram.example/bot[REDACTED]/send', $request->__debugInfo()['url']);
        $shown = print_r($request, true) . var_export($request, true) . json_encode($request, JSON_THROW_ON_ERROR);
        self::assertStringNotContainsString('hunter2', $shown);
        self::assertStringNotContainsString('t0k', $shown);
        $replaced = $request->replacing('X', SecretText::of('x'));
        self::assertStringNotContainsString('hunter2', json_encode($replaced, JSON_THROW_ON_ERROR));
        $this->expectException(LogicException::class);
        serialize($request);
    }

    public function testAPlainUrlIsHeldAsATextWithNoSecret(): void
    {
        $request = new Request('GET', 'https://api.example/a?b=c');
        self::assertSame(['https://api.example/a?b=c', 'https://api.example/a?b=c'], [
            $request->url->expose(),
            $request->url->redacted(),
        ]);
        self::assertSame($request->url, new Request('GET', $request->url)->url);
    }
}
