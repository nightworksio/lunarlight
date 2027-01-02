<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use Closure;
use DateTimeImmutable;
use Lunarlight\Http\Base;
use Lunarlight\Http\ByteRange;
use Lunarlight\Http\ContentRange;
use Lunarlight\Http\Credential;
use Lunarlight\Http\Cursor;
use Lunarlight\Http\Flow;
use Lunarlight\Http\Forwarding;
use Lunarlight\Http\Headers;
use Lunarlight\Http\IdempotencyKey;
use Lunarlight\Http\Jar;
use Lunarlight\Http\Listening;
use Lunarlight\Http\Method;
use Lunarlight\Http\Part;
use Lunarlight\Http\Proxy;
use Lunarlight\Http\ReadBack;
use Lunarlight\Http\Refusal;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\Scope;
use Lunarlight\Http\Session;
use Lunarlight\Http\SetCookie;
use Lunarlight\Http\Step;
use Lunarlight\Http\UnansweredKind;
use Lunarlight\Http\Validators;
use Lunarlight\Ip\Address;
use Lunarlight\Ip\Range;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\TestCase;
use ReflectionMethod;
use RuntimeException;
use TypeError;
use ValueError;

/**
 * What the extension's requests, responses, ranges, polls and flows answer, held to the value: a
 * header replaced and a bearer token carried, a request's dump with its URL withheld, a response's
 * headers and the dates it names, a jar cleared, a range within a whole and the range a server
 * answers, a poll's first request and a page of items that are not stamped, a proxy and a port
 * refused, a jar that keeps one session's cookies, a sender that is no callable or throws, and a
 * flow that fails as it starts or as it reads an answer. Each holds a value no default holds, so
 * that a method that answered anything else would be told apart.
 */
final class HttpMessagesAnswersTest extends TestCase
{
    public function testARequestReplacesAHeaderAndCarriesABearerToken(): void
    {
        $request = new Request(Method::Get, 'https://api.example/me')
            ->header('Accept', 'text/csv')
            ->header('Accept', 'text/plain')
            ->replacing('accept', 'application/json')
            ->bearer(Credential::of(new Secret('tok-6604', 'TOKEN')));

        self::assertSame(
            [['accept', 'application/json'], ['Authorization', 'Bearer tok-6604']],
            array_map(static fn(array $pair): array => [$pair[0], $pair[1]->expose()], $request->headers()->pairs()),
        );
        // `Accept` is one of the headers shown where nobody says which, and no set shows a credential.
        self::assertSame('application/json', $request->headers()->get('Accept')?->redacted());
        $typed = $request->header('Content-Type', 'text/csv')->replacing('content-type', 'application/json');
        self::assertSame('application/json', $typed->headers()->get('Content-Type')?->redacted());
        $bearer = $typed->headers()->get('Authorization')?->redacted();
        self::assertIsString($bearer);
        self::assertStringNotContainsString('tok-6604', $bearer);
        self::assertStringNotContainsString('tok-6604', print_r($typed, true));
    }

    public function testARequestsDumpWithholdsItsLoginAndEachSecretOfItsUrl(): void
    {
        $request = new Request(Method::Post, 'https://ada:pw-3@api.example/v1/items?q=7')->body('id=4');

        self::assertSame(
            [
                'method' => 'POST',
                'url' => 'https://[REDACTED]@api.example/v1/items?[REDACTED]',
                'headers' => [],
                'body' => 4,
            ],
            $request->__debugInfo(),
        );
        self::assertSame(
            'https://api.example[REDACTED]',
            new Request(Method::Get, Base::led('https://api.example/d/1?sig=s', 'SIGNED'))->__debugInfo()['url'],
        );
    }

    public function testAResponseHandsOverItsHeadersAndTheDatesItIsRetiredBy(): void
    {
        $response = new Response(200, Headers::received([
            ['Sunset', 'Sat, 31 Dec 2050 23:59:59 GMT'],
            ['Deprecation', '@1688169599'],
        ]));

        self::assertCount(2, $response->headers());
        self::assertSame('Sunset', $response->headers()->pairs()[0][0]);
        self::assertEquals(new DateTimeImmutable('2050-12-31T23:59:59Z'), $response->sunset());
        self::assertEquals(new DateTimeImmutable('@1688169599'), $response->deprecation());
        self::assertSame([null, null], [new Response(200)->sunset(), new Response(200)->deprecation()]);
    }

    public function testAJarClearedKeepsNoCookieItWasSet(): void
    {
        $jar = new Jar();
        $jar->set('https://shop.example/cart', SetCookie::parse('cart=7; Path=/') ?? self::fail('no cookie'));
        $jar->set('https://shop.example/', SetCookie::parse('seen=yes') ?? self::fail('no cookie'));
        self::assertSame(2, $jar->count());

        $jar->clear();

        self::assertSame(0, $jar->count());
        self::assertNull($jar->header('https://shop.example/cart'));
    }

    public function testARangeNamesThePartOfAWholeItIsWithin(): void
    {
        $range = ByteRange::span(100, 199);
        self::assertNotNull($range);

        $part = $range->within(150);
        self::assertSame(['100', '149', '50'], [$part?->first, $part?->last, $part?->length]);
        self::assertNull($range->within(100));
        self::assertSame('9223372036854775807', ByteRange::startingAt(7)->within('9223372036854775808')?->last);
    }

    public function testTheRangeAServerAnswersNamesThePartAndTheWholeOrTheWholeAlone(): void
    {
        $part = Part::of(10, 19);
        self::assertNotNull($part);

        self::assertSame('bytes 10-19/500', ContentRange::of($part, 500)?->written);
        self::assertSame('bytes 10-19/*', ContentRange::of($part, null)?->written);
        self::assertNull(ContentRange::of($part, 15));
        $unsatisfied = ContentRange::unsatisfied('8000');
        self::assertSame(['bytes */8000', null, '8000'], [
            $unsatisfied->written,
            $unsatisfied->part,
            $unsatisfied->complete,
        ]);

        $this->expectException(ValueError::class);
        ContentRange::unsatisfied(-1);
    }

    public function testAPollsFirstRequestAsksOnlyForWhatChangedSinceTheValidatorsItHolds(): void
    {
        $request = new Request(Method::Get, 'https://api.example/feed');
        $validators = new Validators('"rev-91"', 'Wed, 04 Mar 2026 08:00:00 GMT');

        $asked = $validators->asked($request);
        self::assertSame('"rev-91"', $asked->headers()->get('If-None-Match')?->expose());
        self::assertSame('Wed, 04 Mar 2026 08:00:00 GMT', $asked->headers()->get('If-Modified-Since')?->expose());

        $cursor = new Cursor($validators, new DateTimeImmutable('2026-03-04T08:00:00Z'));
        self::assertSame('2026-03-04T08:00:00Z', $cursor->mark);
        self::assertSame('"rev-91"', $cursor->asked($request)->headers()->get('If-None-Match')?->expose());
        self::assertSame([], new Cursor()->asked($request)->headers()->pairs());
        self::assertSame(
            [
                'etag' => '"rev-91"',
                'last_modified' => 'Wed, 04 Mar 2026 08:00:00 GMT',
                'mark' => '2026-03-04T08:00:00Z',
                'seen' => 0,
            ],
            $cursor->__debugInfo(),
        );
        self::assertSame(['done' => true], Step::done('found')->__debugInfo());
        self::assertSame(['done' => false], Step::send($request)->__debugInfo());
    }

    public function testAProxyIsTrustedOnlyAsARange(): void
    {
        $this->expectException(TypeError::class);
        $this->expectExceptionMessage('each trusted proxy is a Lunarlight\\Ip\\Range');
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        Proxy::client(Address::read('10.0.0.1'), new Headers(), Forwarding::XForwardedFor, [
            Range::read('10.0.0.0/8'),
            '10.0.0.1',
        ]);
    }

    public function testAPortPastSixteenBitsIsNoPortToListenAt(): void
    {
        self::assertSame(8443, Listening::here(8443)->port);

        $this->expectException(ValueError::class);
        Listening::here(-1);
    }

    public function testARefusalIsReadByItsStatusAndHeadersAndSaysWhetherAWaitCuresIt(): void
    {
        self::assertNull(new Response(204, new Headers([]))->refusal());
        self::assertSame(Refusal::RateLimited, new Response(403, new Headers([['Retry-After', '30']]))->refusal());
        self::assertSame(Refusal::Unauthorized, new Response(403, new Headers([]))->refusal());
        self::assertSame(Refusal::Rejected, new Response(501, new Headers([]))->refusal());
        self::assertSame(
            ['rate_limited', 'overloaded', 'server_error'],
            array_values(array_map(
                static fn(Refusal $refusal): string => $refusal->value,
                array_filter(Refusal::cases(), static fn(Refusal $refusal): bool => $refusal->passes()),
            )),
        );
    }

    public function testAMethodOfARefusalTakesNoArguments(): void
    {
        try {
            // Called as reflection calls it, which hands the arguments on as any call does.
            new ReflectionMethod(Refusal::Gone, 'passes')->invoke(Refusal::Gone, true);
            self::fail('Refusal::passes() took what it was given');
        } catch (ArgumentCountError $refused) {
            self::assertSame(
                Refusal::class . '::passes() expects exactly 0 arguments, 1 given',
                $refused->getMessage(),
            );
        }
    }

    public function testAMethodOfAnUnansweredKindTakesNoArguments(): void
    {
        foreach (['unsent', 'refusedBeforeSending', 'connected'] as $name) {
            try {
                // Called as reflection calls it, which hands the arguments on as any call does.
                new ReflectionMethod(UnansweredKind::TimedOut, $name)->invoke(UnansweredKind::TimedOut, true);
                self::fail("UnansweredKind::{$name}() took what it was given");
            } catch (ArgumentCountError $refused) {
                self::assertSame(
                    UnansweredKind::class . "::{$name}() expects exactly 0 arguments, 1 given",
                    $refused->getMessage(),
                );
            }
        }
    }

    public function testAFlowThatThrowsAsItStartsSendsNothing(): void
    {
        $sent = 0;
        $send = static function () use (&$sent): Response {
            $sent++;

            return new Response(200);
        };
        $flow = new class implements Flow {
            public function start(): Request
            {
                throw new RuntimeException('no first request');
            }

            public function answer(Response $response): Step
            {
                return Step::done();
            }
        };

        try {
            Session::handed(new Jar(), 'X-Session')->run($flow, $send);
            self::fail('a flow that cannot start is run');
        } catch (RuntimeException $thrown) {
            self::assertSame(['no first request', 0], [$thrown->getMessage(), $sent]);
        }
    }

    public function testAFlowThatThrowsAsItReadsAnAnswerStopsTheRun(): void
    {
        $flow = new class implements Flow {
            public function start(): Request
            {
                return new Request(Method::Get, 'https://rpc.example/a');
            }

            public function answer(Response $response): Step
            {
                throw new RuntimeException("cannot read {$response->status}");
            }
        };

        $this->expectException(RuntimeException::class);
        $this->expectExceptionMessage('cannot read 204');
        Session::handed(new Jar(), 'X-Session')->run($flow, static fn(): Response => new Response(204));
    }

    /** @return iterable<string, array{Closure(): mixed, string}> */
    public static function outOfRange(): iterable
    {
        yield 'a cookie living below zero seconds' => [
            static fn(): mixed => new SetCookie('id', new Secret('x'))->maxAge(-1),
            'a cookie lives from 0 seconds, at most 400 days',
        ];
        yield 'a key of fifteen drawn bytes' => [
            static fn(): mixed => IdempotencyKey::fromRandom(str_repeat("\x01", 15)),
            'a key is made of sixteen bytes',
        ];
        yield 'a jar that holds no cookie' => [
            static fn(): mixed => new Jar(null, Scope::Origin, 50, 0),
            'a jar holds at least 1 cookie',
        ];
    }

    /** @param Closure(): mixed $call */
    #[\PHPUnit\Framework\Attributes\DataProvider('outOfRange')]
    public function testAValueOutsideWhatItTakesIsAValueErrorThatSaysWhatItTakes(Closure $call, string $message): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage($message);
        $call();
    }

    public function testASenderThatIsNoCallableIsATypeErrorAndOneThatThrowsStopsTheRun(): void
    {
        $flow = new class implements Flow {
            public function start(): Request
            {
                return new Request(Method::Get, 'https://rpc.example/a');
            }

            public function answer(Response $response): Step
            {
                return Step::done();
            }
        };
        $session = Session::handed(new Jar(), 'X-Session');

        try {
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            $session->run($flow, 'no such sender');
            self::fail('a sender that is no callable is refused');
        } catch (TypeError $refused) {
            self::assertSame('a callable that sends a Request was expected', $refused->getMessage());
        }
        $this->expectException(RuntimeException::class);
        $this->expectExceptionMessage('the service is down');
        $session->run($flow, static fn(): never => throw new RuntimeException('the service is down'));
    }

    public function testAJarASessionKeepsItsCookiesInIsSignedInOverByNoOther(): void
    {
        $jar = new Jar();
        Session::handed($jar, 'X-Session');

        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('a jar keeps the cookies of one session');
        Session::signingIn($jar, new Request(Method::Post, 'https://api.example/login'));
    }

    public function testAPollWeighsAPageOfStampedItemsAlone(): void
    {
        $read = new ReadBack(new Cursor(), 3);

        $this->expectException(TypeError::class);
        $this->expectExceptionMessage('each item is a Stamped');
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $read->page(new Response(200), ['item-1']);
    }

    public function testASenderThatAnswersNoResponseIsATypeError(): void
    {
        $flow = new class implements Flow {
            public function start(): Request
            {
                return new Request(Method::Get, 'https://rpc.example/a');
            }

            public function answer(Response $response): Step
            {
                return Step::done();
            }
        };

        $this->expectException(TypeError::class);
        $this->expectExceptionMessage('the sender answered no Response');
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        Session::handed(new Jar(), 'X-Session')->run($flow, static fn(): string => 'no response');
    }
}
