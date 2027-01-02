<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArrayObject;
use DateTimeImmutable;
use Lunarlight\Clock\Clock;
use Lunarlight\Http\After;
use Lunarlight\Http\ByteRange;
use Lunarlight\Http\CallError;
use Lunarlight\Http\CallKind;
use Lunarlight\Http\Cursor;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\IdempotencyKey;
use Lunarlight\Http\Jar;
use Lunarlight\Http\Link;
use Lunarlight\Http\Method;
use Lunarlight\Http\NextPageError;
use Lunarlight\Http\NextPageFault;
use Lunarlight\Http\PartError;
use Lunarlight\Http\PartKind;
use Lunarlight\Http\QueryReading;
use Lunarlight\Http\ReadBack;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\Scope;
use Lunarlight\Http\Session;
use Lunarlight\Http\SessionError;
use Lunarlight\Http\SessionKind;
use Lunarlight\Http\Stamped;
use Lunarlight\Http\Step;
use Lunarlight\Http\Target;
use Lunarlight\Http\TargetError;
use Lunarlight\Http\UnansweredKind;
use Lunarlight\Http\UnconnectedKind;
use Lunarlight\Http\Untaken;
use Lunarlight\Http\Validators;
use Lunarlight\Http\WrittenLink;
use Lunarlight\Secret\Bound;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Each;
use Lunarlight\Tests\Support\Sending;
use PHPUnit\Framework\TestCase;
use SplQueue;
use ValueError;

/**
 * What each of the extension's classes for requests, responses, polls and sessions answers, held
 * to the value: every part of a request as each change leaves it, what a client reads of a
 * response, each refusal with what it carries, a poll read and the cursor it leaves, and a session
 * opened, carried and opened again, each with a value no default holds, so that a method that
 * answered anything else would be told apart.
 */
final class HttpAnswersTest extends TestCase
{
    public function testARequestHoldsEachPartItIsGiven(): void
    {
        $request = new Request(Method::Put, 'https://api.example/v3/items/417')
            ->identified('shelf/2.7')
            ->accepting('text/csv')
            ->body('id,name')
            ->atMost(65_537);

        self::assertSame(
            [Method::Put, 65_537, false, false, 65_537],
            [$request->method, $request->most, $request->sealed, $request->repeatable, $request->reads()],
        );
        self::assertSame('https://api.example/v3/items/417', $request->url()->expose());
        self::assertSame('id,name', $request->payload()->expose());
        self::assertSame(
            [['User-Agent', 'shelf/2.7'], ['Accept', 'text/csv']],
            array_map(static fn(array $pair): array => [$pair[0], $pair[1]->expose()], $request->headers()->pairs()),
        );
        self::assertSame(4096, $request->within(4096)->reads());
        self::assertSame(65_537, $request->within(70_000)->reads());
        self::assertSame(Request::MOST, new Request(Method::Get, 'https://api.example/')->reads());
    }

    public function testARequestIsRepeatableAsItsMethodOrItsKeySays(): void
    {
        $post = new Request(Method::Post, 'https://api.example/orders');
        $keyed = $post->idempotent(IdempotencyKey::of('order-7731'));

        self::assertSame([false, true, true], [$post->repeats(), $post->repeatable()->repeats(), $keyed->repeats()]);
        self::assertSame([false, true], [$post->repeatable, $post->repeatable()->repeatable]);
        self::assertSame('order-7731', $keyed->headers()->get('Idempotency-Key')?->expose());
        self::assertTrue(new Request(Method::Head, 'https://api.example/')->repeats());
    }

    public function testASealedBodyIsShownByItsLengthAlone(): void
    {
        $request = new Request(Method::Post, 'https://api.example/login')->body(new Secret('pin=48213'));
        $open = new Request(Method::Post, 'https://api.example/login')->json('{"pin":48213}');

        self::assertTrue($request->sealed);
        self::assertStringContainsString('9 bytes', $request->shown(true));
        self::assertStringNotContainsString('48213', $request->shown(true));
        self::assertStringContainsString('{"pin":48213}', $open->shown(true));
        self::assertStringNotContainsString('48213', $open->shown());
        self::assertSame('application/json', $open->headers()->get('Content-Type')?->expose());
    }

    public function testAPlainCredentialInAUrlIsShownByADryRunAlone(): void
    {
        $request = new Request(Method::Get, 'https://api.example/v1?token=given');

        self::assertSame('GET https://api.example/v1?[REDACTED]', $request->shown());
        self::assertSame('GET https://api.example/v1?token=given', $request->shown(true));
    }

    public function testARequestAsksOnlyForAChangeSinceTheValidatorsItCarries(): void
    {
        $request = new Request(Method::Get, 'https://api.example/feed')
            ->conditional('"rev-58"', 'Tue, 03 Mar 2026 10:15:00 GMT');

        self::assertSame('"rev-58"', $request->headers()->get('If-None-Match')?->expose());
        self::assertSame('Tue, 03 Mar 2026 10:15:00 GMT', $request->headers()->get('If-Modified-Since')?->expose());
    }

    public function testARequestWithAHeaderNoClientSendsSaysWhyAsTheErrorItGoesUnansweredWith(): void
    {
        $request = new Request(Method::Get, 'https://api.example/feed')->header('X-Tag', "a\nb");
        $error = $request->unsendable();

        self::assertSame(
            [UnansweredKind::Unsendable, 'unsendable', 'https://api.example/feed', 1, false],
            [$error?->unanswered, $error?->kind(), $error?->url, $error?->attempts, $error?->connected],
        );
        self::assertNull(new Request(Method::Get, 'https://api.example/')->unsendable());
    }

    public function testAnErrorSaysHowFarTheRequestGotAndHowOftenItWasTried(): void
    {
        $error = HttpError::of(UnansweredKind::Broken, 'https://api.example/v2/sync', 'reset by peer', 4);

        self::assertSame(
            [UnansweredKind::Broken, 'broken', 'https://api.example/v2/sync', 'reset by peer', 4, true],
            [$error->unanswered, $error->kind(), $error->url, $error->reason, $error->attempts, $error->connected],
        );
        self::assertSame(7, $error->after(7)->attempts);
        self::assertSame(
            [[true, true, false], [false, false, true]],
            [
                [UnansweredKind::Refused->unsent(), UnansweredKind::Refused->refusedBeforeSending(), false],
                [
                    UnansweredKind::TimedOut->unsent(),
                    UnansweredKind::TimedOut->refusedBeforeSending(),
                    UnansweredKind::TimedOut->connected(),
                ],
            ],
        );
    }

    public function testAConnectionNotMadeSaysWhyAndNoOtherFailureDoes(): void
    {
        $error = HttpError::unconnecting(
            'https://ana:hunter2@api.example/',
            UnconnectedKind::Untrusted,
            'invalid peer certificate: UnknownIssuer',
            2,
        );

        self::assertSame(
            [UnansweredKind::Unconnected, UnconnectedKind::Untrusted, 2, 'https://[REDACTED]@api.example/'],
            [$error->unanswered, $error->unconnected(), $error->attempts, $error->url],
        );
        self::assertSame(UnconnectedKind::Untrusted, $error->after(3)->unconnected());
        $untold = HttpError::of(UnansweredKind::Unconnected, 'https://api.example/', 'down');
        self::assertSame(UnconnectedKind::Other, $untold->unconnected());
        $late = HttpError::of(UnansweredKind::TimedOut, 'https://api.example/', 'late');
        self::assertNull($late->unconnected());
    }

    public function testATargetsQueryIsLeftAsItWasWrittenWhereAskedSo(): void
    {
        $target = Target::read('/items?ids[]=1&sort=name|asc', query: QueryReading::AsWritten);

        self::assertSame('ids[]=1&sort=name|asc', $target->query()?->expose());
        $this->expectException(TargetError::class);
        Target::read('/items?ids[]=1&sort=name|asc');
    }

    public function testAResponseSaysWhatAClientReadsOfIt(): void
    {
        $response = new Response(
            503,
            Headers::received([
                ['Retry-After', '120'],
                ['Content-Length', '8191'],
                ['Content-Type', 'application/problem+json; charset=utf-8'],
                ['Date', 'Tue, 03 Mar 2026 10:15:00 GMT'],
                ['Set-Cookie', 'lane=blue; Path=/'],
            ]),
            '{"title":"busy"}',
        );

        self::assertSame([503, null, false], [$response->status, $response->most, $response->succeeded()]);
        self::assertSame(120_000, $response->retryAfter());
        self::assertSame('8191', $response->announcedLength());
        self::assertSame('application/problem+json', $response->mediaType()?->essence);
        self::assertSame('2026-03-03T10:15:00+00:00', $response->date()?->format(DATE_ATOM));
        self::assertSame(['lane'], array_map(static fn($cookie): string => $cookie->name, $response->cookies()));
        self::assertSame('{"title":"busy"}', $response->body()?->expose());
        self::assertSame(
            30_000,
            $response->until(new DateTimeImmutable('2026-03-03T10:15:30+00:00')),
        );
    }

    public function testAResponseReadWithinFewerBytesThanItsBodyHasNone(): void
    {
        $response = new Response(200, null, 'twelve bytes');

        self::assertNull($response->within(11)->body());
        self::assertSame(11, $response->within(11)->most);
        self::assertSame('twelve bytes', $response->within(12)->body()?->expose());
        self::assertNull(new Response(200, null, null, 2048)->body());
        self::assertSame(2048, new Response(200, null, null, 2048)->most);
    }

    public function testAResponseReadsEachLinkOfItsLinkFields(): void
    {
        $response = new Response(
            200,
            Headers::received([['Link', '</p/2>; rel=next'], ['Link', '</p/9>; rel=last, <bad target>; rel=prev']]),
        );
        $strict = new Response(200, Headers::received([['Link', '</p/2>; rel=next, </p/9>; rel=last']]));
        self::assertSame(['/p/2', '/p/9'], self::targets($strict->links()));
        self::assertSame(['/p/2', '/p/9'], self::targets($response->linksLenient()));
        self::assertSame(['/p/2', '/p/9', 'bad target'], self::targets($response->linksAsWritten()));
    }

    public function testARateLimitIsReadFromItsFields(): void
    {
        $response = new Response(
            403,
            Headers::received([['RateLimit-Remaining', '0'], ['RateLimit-Reset', '42']]),
        );

        self::assertSame([0, 42_000, true, 42_000], [
            $response->rateLimitRemaining(),
            $response->rateLimitReset(),
            $response->rateLimited(),
            $response->rateLimitWait(),
        ]);
        self::assertSame(
            [17, null],
            [
                new Response(200, Headers::received([['RateLimit-Remaining', '17']]))->rateLimitRemaining(),
                new Response(200)->rateLimitRemaining(),
            ],
        );
    }

    public function testACallSaysWhyItsAnswerIsNotTheJsonItShouldBe(): void
    {
        $refused = self::called(new Response(422, null, '{"error":"slug taken"}'));
        $long = self::called(new Response(200, Headers::received([['Content-Type', 'application/json']]), null, 513));
        $html = self::called(new Response(200, Headers::received([['Content-Type', 'text/html']]), '<p>'));

        self::assertSame(
            [CallKind::Status, 'status', 422, '{"error":"slug taken"}', null],
            [$refused->reason, $refused->kind(), $refused->status, $refused->said, $refused->most],
        );
        self::assertSame([CallKind::TooLong, 200, 513], [$long->reason, $long->status, $long->most]);
        self::assertSame([CallKind::NotJson, null], [$html->reason, $html->said]);
        self::assertSame('[7,9]', new Response(201, null, '[7,9]')->jsonBody()->expose());
    }

    public function testTheNextPageIsHeldToTheOriginOfThePageThatNamesIt(): void
    {
        $here = new Response(200, Headers::received([['Link', '</v2/items?page=3>; rel="next"']]));
        $elsewhere = new Response(200, Headers::received([['Link', '<https://cdn.example/p3>; rel=next']]));

        self::assertSame(
            'https://api.example/v2/items?page=3',
            $here->nextPage('https://api.example/v2/items?page=2')?->expose(),
        );
        self::assertNull(new Response(200)->nextPage('https://api.example/'));
        try {
            $elsewhere->nextPage('https://api.example/v2/items');
            self::fail('a next page elsewhere is followed');
        } catch (NextPageError $refused) {
            self::assertSame(
                [NextPageFault::Elsewhere, 'elsewhere', 'https://cdn.example'],
                [$refused->reason, $refused->kind(), $refused->origin],
            );
        }
        $untaken = $elsewhere->nextPageAsWritten('https://api.example/v2/items');
        self::assertSame(
            [Untaken::Elsewhere, 'https://cdn.example', null, 'https://cdn.example/p3'],
            [$untaken?->untaken, $untaken?->origin, $untaken?->url(), $untaken?->link()?->targetUnchecked()->expose()],
        );
        $taken = $here->nextPageAsWritten('https://api.example/v2/items?page=2');
        self::assertSame(
            [null, null, 'https://api.example/v2/items?page=3'],
            [$taken?->untaken, $taken?->link(), $taken?->url()?->expose()],
        );
        self::assertSame(
            ['untaken' => Untaken::Elsewhere->value, 'origin' => 'https://cdn.example'],
            $untaken?->__debugInfo(),
        );
        self::assertSame(['untaken' => null, 'origin' => null], $taken?->__debugInfo());
    }

    public function testADumpShowsWhatItIsAndNothingItHolds(): void
    {
        $response = new Response(201, Headers::received([['X-Trace', '7'], ['Retry-After', '5']]), 'twelve bytes');
        self::assertSame(
            ['status' => 201, 'headers' => ['X-Trace', 'Retry-After'], 'body' => 12],
            $response->__debugInfo(),
        );
        self::assertSame(['status' => 204, 'headers' => [], 'body' => 0], new Response(204)->__debugInfo());
        self::assertSame(
            ['status' => 200, 'headers' => [], 'body' => null],
            new Response(200, null, null, 2048)->__debugInfo(),
        );
        $link = Link::parseAsWritten('</p/3?t=7>; rel="next last"; hreflang=nl')[0] ?? self::fail('no link');
        self::assertSame(['relations' => ['next', 'last'], 'parameters' => ['rel', 'hreflang']], $link->__debugInfo());
        self::assertSame(
            ['at' => '2026-01-02T03:04:05Z'],
            new Stamped('item-7', '2026-01-02T03:04:05Z')->__debugInfo(),
        );
        self::assertSame(['at' => null], new Stamped('item-8')->__debugInfo());
        self::assertSame(['kept_by' => 'origin'], new Jar(null, Scope::Origin)->__debugInfo());
        self::assertSame(['kept_by' => 'host'], new Jar(null, Scope::Host)->__debugInfo());
    }

    public function testThePartThatCameBackIsHeldToTheRangeAskedFor(): void
    {
        $part = new Response(206, Headers::received([['Content-Range', 'bytes 512-1023/4096']]))
            ->received(ByteRange::span(512, 1023));

        self::assertSame(['512', '1023', '4096'], [$part?->part?->first, $part?->part?->last, $part?->complete]);
        self::assertNull(new Response(200)->received());
        foreach (
            [
                [new Response(200), ByteRange::span(512, 1023), PartKind::Whole],
                [new Response(416), ByteRange::startingAt(9000), PartKind::Unsatisfiable],
                [new Response(206, Headers::received([['Content-Range', 'bytes 0-9/4096']])), null, PartKind::Partial],
            ] as [$response, $asked, $kind]
        ) {
            try {
                $response->received($asked);
                self::fail("{$kind->value} is not refused");
            } catch (PartError $refused) {
                self::assertSame([$kind, $kind->value], [$refused->reason, $refused->kind()]);
            }
        }
    }

    public function testAPollReadsOnUntilItReachesWhatThePollBeforeRead(): void
    {
        $before = new Cursor(new Validators('"rev-3"'), '2026-03-03T10:00:00Z', ['item-40']);
        $read = new ReadBack($before, 5);
        $asked = $read->asked(new Request(Method::Get, 'https://api.example/items'));
        $first = new Response(200, Headers::received([['ETag', '"rev-4"']]));

        self::assertSame('"rev-3"', $asked->headers()->get('If-None-Match')?->expose());
        self::assertTrue($read->page($first, [
            new Stamped('item-42', '2026-03-03T10:20:00.000000250Z'),
            new Stamped('item-41', '2026-03-03T10:10:00Z'),
        ]));
        self::assertTrue($read->onward(After::Page));
        self::assertFalse($read->page(new Response(200), [
            new Stamped('item-40', '2026-03-03T10:00:00Z'),
            new Stamped('item-39', '2026-03-03T09:50:00Z'),
        ]));
        self::assertSame(
            [2, true, false, '2026-03-03T10:20:00.00000025Z'],
            [$read->pages, $read->changed, $read->cut, $read->newest],
        );
        self::assertSame(
            [true, true, false],
            [
                $read->fresh(new Stamped('item-42', '2026-03-03T10:20:00.000000250Z')),
                $read->listed('item-39'),
                $read->listed('item-77'),
            ],
        );
        $after = $read->cursor(2);
        self::assertSame(
            ['"rev-4"', '2026-03-03T10:20:00.00000025Z', ['item-42', 'item-41']],
            [$after->validators->etag, $after->mark, $after->seen()],
        );
        self::assertTrue($after->knows(new Stamped('item-41', '2026-03-03T10:10:00Z')));
        self::assertFalse($after->knows(new Stamped('item-43', '2026-03-03T10:30:00Z')));
        self::assertSame([true, false], [$after->readsBack(), new Cursor()->readsBack()]);
    }

    public function testNothingChangedIsAnAnswerOnlyWhereItWasAskedFor(): void
    {
        $unchanged = new Response(304);
        $held = new Validators('"rev-3"');
        self::assertSame([true, false], [$held->unchanged($unchanged), $held->unchanged(new Response(200))]);
        self::assertFalse(new Validators()->unchanged($unchanged));

        $before = new Cursor($held, null, ['a-1']);
        $request = new Request(Method::Get, 'https://api.example/items');
        foreach ([
            [new ReadBack($before, 3), true],
            [ReadBack::whole($before, 3, true), true],
            [ReadBack::whole($before, 3), false],
            [new ReadBack(new Cursor(), 3), false],
        ] as [$read, $asks]) {
            self::assertCount($asks ? 1 : 0, $read->asked($request)->headers()->pairs());
            self::assertSame($asks, $read->unchanged($unchanged));
            self::assertFalse($read->page($unchanged, []));
            self::assertSame(!$asks, $read->changed);
        }
    }

    public function testAPollCutShortOrPastItsPagesIsCut(): void
    {
        $read = ReadBack::whole(new Cursor(), 3);
        $read->page(new Response(200), [new Stamped('a-1')]);
        self::assertFalse($read->onward(After::Unfollowed));
        self::assertSame([1, true], [$read->pages, $read->cut]);

        $short = new ReadBack(new Cursor(null, '2026-01-01T00:00:00Z'), 3);
        $short->cutShort();
        self::assertTrue($short->cut);

        $this->expectException(ValueError::class);
        new Cursor(null, 'the third of March');
    }

    public function testAStampedItemKeepsItsTimeToTheNanosecond(): void
    {
        $item = new Stamped('order-12', new DateTimeImmutable('2026-03-03T10:15:00.123456+01:00'));

        self::assertSame(['order-12', '2026-03-03T09:15:00.123456Z'], [$item->id(), $item->at]);
        self::assertNull(new Stamped('order-12', 'not a time')->at);
        self::assertSame(['"v9"', 'Tue, 03 Mar 2026 10:15:00 GMT'], [
            Validators::of(new Response(200, Headers::received([
                ['ETag', '"v9"'],
                ['Last-Modified', 'Tue, 03 Mar 2026 10:15:00 GMT'],
            ])))->etag,
            new Validators(null, 'Tue, 03 Mar 2026 10:15:00 GMT')->lastModified,
        ]);
    }

    public function testASessionHandedOverRidesInItsHeaderAndIsOpenedAgainWhereItEnds(): void
    {
        $session = Session::handed(new Jar(), 'X-Transmission-Session-Id');
        $answers = [
            new Response(409, Headers::received([['X-Transmission-Session-Id', 'tok-3141']])),
            new Response(207),
            new Response(409, Headers::received([['X-Transmission-Session-Id', 'tok-2718']])),
            new Response(208),
        ];
        $sent = [];
        $send = static function (Request $request) use (&$answers, &$sent): Response {
            $sent[] = $request->headers()->get('X-Transmission-Session-Id')?->expose();

            return array_shift($answers) ?? new Response(500);
        };

        self::assertFalse($session->isOpen());
        self::assertSame([207], $session->run(new Each(['https://rpc.example/a']), $send));
        self::assertTrue($session->isOpen());
        self::assertSame([208], $session->run(new Each(['https://rpc.example/b']), $send));
        self::assertSame([null, 'tok-3141', 'tok-3141', 'tok-2718'], $sent);
        $session->forget();
        self::assertFalse($session->isOpen());
    }

    public function testASessionsTokenGoesToItsHostsAndARequestElsewhereIsRefusedLoudly(): void
    {
        /** @var SplQueue<Response> $answers */
        $answers = new SplQueue();
        $answers->enqueue(new Response(200, Headers::received([['X-Auth-Token', 'tok-1']])));
        $answers->enqueue(new Response(200));
        /** @var ArrayObject<int, array{string, ?string}> $sent */
        $sent = new ArrayObject();
        $send = static function (Request $request) use ($answers, $sent): Response {
            $sent[] = [$request->url()->expose(), $request->headers()->get('X-Auth-Token')?->expose()];

            return $answers->isEmpty() ? new Response(500) : $answers->dequeue();
        };
        $session = Session::signingIn(
            new Jar(),
            new Request(Method::Post, 'https://api.example/login'),
            'X-Auth-Token',
        );

        try {
            $session->run(new Each(['https://api.example/a', 'https://elsewhere.example/b']), $send);
            self::fail('a token is sent to a host it is not bound to');
        } catch (HttpError $refused) {
            self::assertSame(UnansweredKind::Refused, $refused->unanswered);
        }
        self::assertSame(
            [['https://api.example/login', null], ['https://api.example/a', 'tok-1']],
            $sent->getArrayCopy(),
        );

        $answers->enqueue(new Response(200, Headers::received([['X-Auth-Token', 'tok-2']])));
        $answers->enqueue(new Response(200));
        $named = Session::signingIn(
            new Jar(),
            new Request(Method::Post, 'https://login.example/'),
            'X-Auth-Token',
            null,
            new Bound(['uploads.example']),
        );
        self::assertSame([200], $named->run(new Each(['https://uploads.example/b']), $send));
        self::assertSame(
            [['https://login.example/', null], ['https://uploads.example/b', 'tok-2']],
            \array_slice($sent->getArrayCopy(), 2),
        );
    }

    public function testAHandedSessionIsTakenFromTheHostThatHandedItAlone(): void
    {
        /** @var SplQueue<Response> $answers */
        $answers = new SplQueue();
        $answers->enqueue(new Response(409, Headers::received([['X-Session-Id', 'id-1']])));
        $answers->enqueue(new Response(200));
        $send = static function () use ($answers): Response {
            return $answers->isEmpty() ? new Response(500) : $answers->dequeue();
        };
        $session = Session::handed(new Jar(), 'X-Session-Id');

        self::assertSame([200], $session->run(new Each(['https://rpc.example/a']), $send));
        $session->forget();
        // Another host's refusal hands nothing: it is the flow's.
        $answers->enqueue(new Response(409, Headers::received([['X-Session-Id', 'id-2']])));
        self::assertSame([409], $session->run(new Each(['https://other.example/a']), $send));
        self::assertFalse($session->isOpen());
        self::assertTrue($answers->isEmpty());

        $named = Session::handed(new Jar(), 'X-Session-Id', null, new Bound(['rpc.example', 'rpc2.example']));
        $answers->enqueue(new Response(409, Headers::received([['X-Session-Id', 'id-3']])));
        $answers->enqueue(new Response(200));
        self::assertSame([200], $named->run(new Each(['https://rpc2.example/a']), $send));
        self::assertTrue($named->isOpen());
    }

    public function testASessionSignedInToIsRefusedWithTheStatusOfItsSignIn(): void
    {
        $session = Session::signingIn(new Jar(), new Request(Method::Post, 'https://api.example/login'));

        try {
            $session->run(
                new Sending(new Request(Method::Get, 'https://api.example/me')),
                static fn(): Response => new Response(418),
            );
            self::fail('a sign-in refused opens a session');
        } catch (SessionError $refused) {
            self::assertSame(
                [SessionKind::Refused, 'refused', 418],
                [$refused->reason, $refused->kind(), $refused->status],
            );
        }
    }

    public function testAStepSaysWhetherItIsDone(): void
    {
        self::assertSame(
            [true, false],
            [
                Step::done(['found' => 23])->isDone(),
                Step::send(new Request(Method::Get, 'https://a.example/'))->isDone(),
            ],
        );
    }

    public function testAJarSaysWhichRequestsItKeepsCookiesFor(): void
    {
        self::assertSame([Scope::Host, Scope::Origin], [new Jar(null, Scope::Host)->keptBy, new Jar()->keptBy]);
    }

    public function testAJarKeepsTheCookiesOfOneSession(): void
    {
        $jar = new Jar();
        Session::handed($jar, 'X-Session');

        $this->expectException(ValueError::class);
        Session::handed($jar, 'X-Session');
    }

    public function testAJarWhoseClockOpensASessionOverItIsReadAsThatSession(): void
    {
        $clock = new class implements Clock {
            public ?Jar $jar = null;

            public function now(): DateTimeImmutable
            {
                $jar = $this->jar;
                $this->jar = null;
                if ($jar !== null) {
                    Session::handed($jar, 'X-Session');
                }

                return new DateTimeImmutable('@0');
            }
        };
        $jar = new Jar($clock);
        $clock->jar = $jar;

        self::assertSame(0, $jar->count());
        $this->expectException(ValueError::class);
        Session::handed($jar, 'X-Session');
    }

    public function testATargetHandsItsQueryOverAsASecretAndShowsItsPathAlone(): void
    {
        $target = Target::read('/cb/x?code=X&access_token=tok&flag');

        self::assertSame('/cb/x', $target->path());
        self::assertSame(['cb', 'x'], $target->segments());
        self::assertSame('/cb/x?code=X&access_token=tok&flag', $target->target()->expose());
        self::assertSame('/cb/x?[REDACTED]', $target->target()->redacted());
        self::assertSame('code=X&access_token=tok&flag', $target->query()?->expose());
        self::assertSame(
            [['code', 'X'], ['access_token', 'tok'], ['flag', null]],
            array_map(static fn(array $pair): array => [$pair[0], $pair[1]?->expose()], $target->pairs()),
        );
        self::assertSame(['path' => '/cb/x', 'query' => '[REDACTED]'], $target->__debugInfo());

        $bare = Target::read('/cb');
        self::assertNull($bare->query());
        self::assertSame([], $bare->pairs());
        self::assertSame('/cb', $bare->target()->redacted());
        self::assertSame(['path' => '/cb', 'query' => null], $bare->__debugInfo());
    }

    /**
     * The target of each of `links`, as it was written where it is no checked one.
     *
     * @param list<Link|WrittenLink> $links
     *
     * @return list<string>
     */
    private static function targets(array $links): array
    {
        return array_map(
            static fn(Link|WrittenLink $link): string => $link instanceof Link
                ? $link->target()->expose()
                : $link->targetUnchecked()->expose(),
            $links,
        );
    }

    private static function called(Response $response): CallError
    {
        try {
            $response->jsonBody();
        } catch (CallError $refused) {
            return $refused;
        }
        self::fail('the call is answered');
    }
}
