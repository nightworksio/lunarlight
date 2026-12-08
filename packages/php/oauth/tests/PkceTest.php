<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Tests;

use Closure;
use Lunarlight\OAuth\Authorization;
use Lunarlight\OAuth\Failure;
use Lunarlight\OAuth\State;
use Lunarlight\OAuth\Verifier;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\TestCase;
use Random\Engine;
use Random\Engine\Mt19937;
use Random\Randomizer;
use RuntimeException;

final class PkceTest extends TestCase
{
    /** The verifier of RFC 7636, appendix B, and its challenge. */
    private const string VERIFIER = 'dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk';

    private const string CHALLENGE = 'E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM';

    private const string ENDPOINT = 'https://login.example/authorize';

    /** The failure `made` throws, or null where it throws none. */
    private static function failed(Closure $made): ?Failure
    {
        try {
            $made();
        } catch (Failure $failed) {
            return $failed;
        }

        return null;
    }

    private static function empty(): Randomizer
    {
        return new Randomizer(new class implements Engine {
            public function generate(): string
            {
                throw new RuntimeException('no randomness');
            }
        });
    }

    public function testAVerifierIsDrawnOrWrittenFromBytesOrGiven(): void
    {
        self::assertMatchesRegularExpression('/^[A-Za-z0-9_-]{43}$/D', Verifier::drawn()->secret()->expose());
        $seeded = new Randomizer(new Mt19937(1));
        self::assertSame(
            Verifier::fromBytes(new Randomizer(new Mt19937(1))->getBytes(32))->secret()->expose(),
            Verifier::drawn($seeded)->secret()->expose(),
        );
        self::assertSame(str_repeat('_', 42) . '8', Verifier::fromBytes(str_repeat("\xff", 32))->secret()->expose());
        self::assertSame(self::CHALLENGE, Verifier::of(Secret::of(self::VERIFIER))->challenge());
        self::assertSame(128, \strlen(Verifier::of(Secret::of(str_repeat('~', 128)))->secret()->expose()));
        self::assertStringNotContainsString(self::VERIFIER, print_r(Verifier::of(Secret::of(self::VERIFIER)), true));
    }

    public function testAVerifierIsRefusedWhereItIsNotOne(): void
    {
        self::assertSame('bad_setting', self::failed(static fn() => Verifier::fromBytes(str_repeat("\0", 31)))?->kind);
        self::assertSame(
            'bad_setting',
            self::failed(static fn() => Verifier::of(Secret::of(str_repeat('a', 42))))?->kind,
        );
        self::assertSame(
            'bad_setting',
            self::failed(static fn() => Verifier::of(Secret::of(str_repeat('a', 129))))?->kind,
        );
        self::assertSame(
            'bad_setting',
            self::failed(static fn() => Verifier::of(Secret::of(str_repeat('a', 42) . '+')))?->kind,
        );
        self::assertSame(
            'bad_setting',
            self::failed(static fn() => Verifier::of(Secret::of(str_repeat('a', 43) . "\n")))?->kind,
        );
        self::assertSame('unrandom', self::failed(static fn() => Verifier::drawn(self::empty()))?->kind);
        self::assertSame('unrandom', self::failed(static fn() => State::drawn(self::empty()))?->kind);
    }

    public function testAStateIsDrawnOrWrittenFromBytesOrGivenAndCompared(): void
    {
        self::assertMatchesRegularExpression('/^[A-Za-z0-9_-]{43}$/D', State::drawn()->secret()->expose());
        self::assertTrue(State::fromBytes(str_repeat("\0", 32))->is(str_repeat('A', 43)));
        $state = State::of(Secret::of('a b~'));
        self::assertSame([true, false, false], [$state->is('a b~'), $state->is('a b'), $state->is('')]);
        self::assertSame(512, \strlen(State::of(Secret::of(str_repeat('x', 512)))->secret()->expose()));
    }

    public function testAStateIsRefusedWhereItIsNotOne(): void
    {
        self::assertSame('bad_setting', self::failed(static fn() => State::of(Secret::of('')))?->kind);
        self::assertSame(
            'bad_setting',
            self::failed(static fn() => State::of(Secret::of(str_repeat('x', 513))))?->kind,
        );
        self::assertSame('bad_setting', self::failed(static fn() => State::of(Secret::of("\u{e9}")))?->kind);
        self::assertSame('bad_setting', self::failed(static fn() => State::of(Secret::of("a\n")))?->kind);
        self::assertSame('bad_setting', self::failed(static fn() => State::fromBytes(str_repeat("\0", 33)))?->kind);
    }

    private static function request(): Authorization
    {
        return Authorization::of('app', State::of(Secret::of('st')), Verifier::of(Secret::of(self::VERIFIER)));
    }

    public function testAnAuthorizationRequestIsWrittenInOneOrder(): void
    {
        $url = self::request()
            ->with('nonce', 'n')
            ->scope('openid email')
            ->redirectUri('https://app.example/back')
            ->url(self::ENDPOINT . '?tenant=t');
        self::assertSame(
            self::ENDPOINT . '?tenant=t&response_type=code&client_id=app&state=st&scope=openid+email'
            . '&redirect_uri=https%3A%2F%2Fapp.example%2Fback&code_challenge=' . self::CHALLENGE
            . '&code_challenge_method=S256&nonce=n',
            $url->expose(),
        );
        self::assertSame('[REDACTED]', (string) self::request()->url(self::ENDPOINT));
        $request = self::request();
        $request->scope('a');
        self::assertStringNotContainsString('scope', $request->url(self::ENDPOINT)->expose());
    }

    public function testAnAuthorizationRequestAnswersTheFirstThingWrongWithIt(): void
    {
        $made = self::request();
        $kind = static fn(Authorization $request, string $endpoint = self::ENDPOINT): ?string => self::failed(
            static fn() => $request->url($endpoint),
        )?->kind;
        self::assertSame('bad_setting', $kind($made->redirectUri('https://app.example/back#x')));
        self::assertSame('bad_setting', $kind($made->scope('')->scope('a')));
        self::assertSame('bad_setting', $kind($made->with('state', 'x')));
        self::assertSame('bad_setting', $kind($made->with('code_challenge', 'x')));
        self::assertSame('bad_setting', $kind($made->with('a', '')->with('b', 'c')));
        self::assertSame(
            'bad_setting',
            $kind(Authorization::of('', State::of(Secret::of('st')), Verifier::of(Secret::of(self::VERIFIER)))),
        );
        self::assertSame('bad_url', $kind($made->redirectUri('#'), 'ftp://x'));
        self::assertSame('bad_url', $kind($made, 'http://login.example/authorize'));
        self::assertStringStartsWith(
            'http://login',
            $made->allowingHttp()->url('http://login.example/authorize')->expose(),
        );
    }

    public function testACallbackGivesTheCode(): void
    {
        $state = State::of(Secret::of('st'));
        self::assertSame('c1', Authorization::callback('https://app.example/back?code=c1&state=st', $state)->expose());
        self::assertSame('c+1 2', Authorization::callback('/back?state=st&code=c%2B1+2#frag', $state)->expose());
        self::assertSame(
            'c',
            Authorization::callback('?state=st&code=c&iss=https%3A%2F%2Fi', $state, 'https://i')->expose(),
        );
        self::assertSame('[REDACTED:code]', (string) Authorization::callback('?state=st&code=c', $state));
    }

    public function testACallbackIsRefusedAsItSays(): void
    {
        $state = State::of(Secret::of('st'));
        $failed = static fn(string $url, ?string $issuer = null): ?Failure => self::failed(
            static fn() => Authorization::callback($url, $state, $issuer),
        );
        self::assertSame('wrong_state', $failed('https://app.example/back')?->kind);
        self::assertSame('wrong_state', $failed('?state=other&code=c')?->kind);
        self::assertSame('malformed', $failed('?state=st&state=st&code=c')?->kind);
        self::assertSame('wrong_issuer', $failed('?state=st&code=c', 'https://i')?->kind);
        self::assertSame('wrong_issuer', $failed('?state=st&code=c&iss=https://j', 'https://i')?->kind);
        self::assertSame('malformed', $failed('?state=st')?->kind);
        self::assertSame('malformed', $failed('?state=st&code=')?->kind);
        $refused = $failed('?state=st&error=access_denied&error_description=no');
        self::assertSame(['refused', 'access_denied'], [$refused?->kind, $refused?->errorCode]);
        $refused = $failed('?state=st&error=Denied+By+User');
        self::assertSame(['refused', null], [$refused?->kind, $refused?->errorCode]);
    }
}
