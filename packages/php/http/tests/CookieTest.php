<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use InvalidArgumentException;
use Lunarlight\Http\CookieError;
use Lunarlight\Http\CookieKind;
use Lunarlight\Http\Cookies;
use Lunarlight\Http\Response;
use Lunarlight\Http\SameSite;
use Lunarlight\Http\SetCookie;
use Lunarlight\Http\Timestamp;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\TestCase;

final class CookieTest extends TestCase
{
    public function testACookieIsWrittenWithItsValueHeldAndReadsBack(): void
    {
        $cookie = SetCookie::new('SID', Secret::of('31d4'))->expires(1_623_233_894)->maxAge(3600)
            ->domain('Example.com')->path('/docs')->secure()->httpOnly()->sameSite(SameSite::Strict);
        $written = 'SID=%s; Expires=Wed, 09 Jun 2021 10:18:14 GMT; Max-Age=3600; Domain=example.com; '
            . 'Path=/docs; Secure; HttpOnly; SameSite=Strict';
        self::assertSame(\sprintf($written, '31d4'), $cookie->header()->expose());
        self::assertSame(\sprintf($written, '[REDACTED]'), (string) $cookie->header());
        $read = SetCookie::parse($cookie->header()->expose()) ?? self::fail('the cookie was refused');
        self::assertSame(
            ['SID', '31d4', 1_623_233_894, 3600, 'example.com', '/docs', true, true, SameSite::Strict],
            [
                $read->name(),
                $read->value()->expose(),
                $read->expiresAt(),
                $read->maxAgeSeconds(),
                $read->domainNamed(),
                $read->pathNamed(),
                $read->isSecure(),
                $read->isHttpOnly(),
                $read->sameSiteNamed(),
            ],
        );
        self::assertSame(0, SetCookie::new('a', Secret::of('b'))->maxAge(-5)->maxAgeSeconds());
    }

    public function testAWrittenCookieExpiresAndLivesWithinWhatTheRustCrateHolds(): void
    {
        $cookie = SetCookie::new('a', Secret::of('b'));
        foreach ([Timestamp::EARLIEST, Timestamp::LATEST] as $at) {
            self::assertSame($at, $cookie->expires($at)->expiresAt());
        }
        self::assertSame(4_294_967_295, $cookie->maxAge(4_294_967_295)->maxAgeSeconds());
        $refused = [
            static fn(): SetCookie => $cookie->expires(Timestamp::EARLIEST - 1),
            static fn(): SetCookie => $cookie->expires(Timestamp::LATEST + 1),
            static fn(): SetCookie => $cookie->expires(PHP_INT_MAX),
            static fn(): SetCookie => $cookie->maxAge(4_294_967_296),
        ];
        foreach ($refused as $made) {
            try {
                $made();
                self::fail('a cookie took what the Rust crate does not hold');
            } catch (InvalidArgumentException $error) {
                self::assertStringStartsWith('a cookie ', $error->getMessage());
            }
        }
    }

    public function testNeitherADumpNorAnErrorShowsAValue(): void
    {
        $cookie = SetCookie::parse('SID=s3cr3t; Path=/') ?? self::fail('the cookie was refused');
        self::assertStringNotContainsString('s3cr3t', print_r($cookie, true));
        self::assertStringNotContainsString('s3cr3t', var_export($cookie, true) . json_encode($cookie));
        try {
            SetCookie::new('a', Secret::of('s3 cr3t'));
            self::fail('the value was taken');
        } catch (CookieError $refused) {
            self::assertSame(CookieKind::Value, $refused->reason);
            self::assertStringNotContainsString('s3', $refused->getMessage());
        }
        self::assertSame("a cookie's name is a token", new CookieError(CookieKind::Name)->getMessage());
        self::assertStringStartsWith("a cookie's domain", new CookieError(CookieKind::Attribute)->getMessage());
    }

    public function testADomainOrAPathThatWouldNotReadBackIsRefused(): void
    {
        $cookie = SetCookie::new('a', Secret::of('b'));
        self::assertSame('example.com', $cookie->domain('.Example.com')->domainNamed());
        $read = SetCookie::parse('a=b; Path=/x; Path=y; SameSite=Strict; SameSite=never');
        self::assertSame([null, null], [$read?->pathNamed(), $read?->sameSiteNamed()]);
        $refused = ['domain' => ['', '.', 'a b', 'a/b'], 'path' => ['', 'docs', '/a;b', "/a\x7F", "/a\u{85}"]];
        foreach ($refused as $kind => $bad) {
            foreach ($bad as $value) {
                try {
                    $kind === 'domain' ? $cookie->domain($value) : $cookie->path($value);
                    self::fail("{$value} was taken");
                } catch (CookieError $refused) {
                    self::assertSame('attribute', $refused->kind);
                }
            }
        }
    }

    public function testAResponseReadsEveryCookieItSetsAndAHeaderIsWrittenWithItsValuesHeld(): void
    {
        $response = new Response(200, [
            ['Set-Cookie', 'a=1; Path=/'],
            ['Content-Type', 'text/plain'],
            ['set-cookie', 'no cookie'],
            ['SET-COOKIE', 'b=2'],
        ], '');
        $names = array_map(static fn(SetCookie $one): string => $one->name(), $response->cookies());
        self::assertSame(['a', 'b'], $names);
        $header = Cookies::header([['SID', Secret::of('31d4')], ['lang', Secret::of('en')]]);
        self::assertSame('SID=31d4; lang=en', $header->expose());
        self::assertSame('SID=[REDACTED]; lang=[REDACTED]', (string) $header);
        self::assertNull(SameSite::read('never'));
        self::assertSame(SameSite::Lax, SameSite::read('LAX'));
    }
}
