<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Tests;

use DateTimeImmutable;
use Lunarlight\Gateway\Internal\Address;
use Lunarlight\Gateway\Internal\Time;
use Lunarlight\Http\Url;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ValueError;

final class AddressTest extends TestCase
{
    /**
     * The URLs a session connects to: `wss` alone, with no login. How a URL is read is
     * `lunarlight-http`'s, and is tested there.
     *
     * @return iterable<string, array{string, ?string}>
     */
    public static function urls(): iterable
    {
        yield 'as it is written' => ['wss://gateway.discord.gg/?v=10', 'wss://gateway.discord.gg/?v=10'];
        yield 'as the parser writes it' => ['WSS://Gateway.Discord.GG:443', 'wss://gateway.discord.gg/'];
        yield 'an empty login' => ['wss://:@a.example/', 'wss://a.example/'];
        yield 'https' => ['https://a.example/', null];
        yield 'ws' => ['ws://a.example/', null];
        yield 'no scheme' => ['not a url', null];
        yield 'a user and a password' => ['wss://user:pass@a.example/', null];
        yield 'a user' => ['wss://user@a.example/', null];
        yield 'a password' => ['wss://:pass@a.example/', null];
        yield 'no host' => ['wss:///', null];
    }

    #[DataProvider('urls')]
    public function testASessionConnectsToAWssUrlWithNoLogin(string $text, ?string $href): void
    {
        self::assertSame($href, Address::read($text)?->href());
    }

    public function testItsQueryIsReadAndWrittenAsItIs(): void
    {
        $url = static fn(string $text): Url => Address::wss($text);
        self::assertNull($url('wss://a.example/')->query());
        self::assertSame('', $url('wss://a.example/?')->query());
        self::assertSame('b=c', $url('wss://a.example/?b=c#d?e')->query());
        self::assertNull($url('wss://a.example/#d?e')->query());
        self::assertSame('wss://a.example/?d%20e#c', $url('wss://a.example/?b#c')->withQuery('d e')->href());
        self::assertSame('wss://a.example/?', $url('wss://a.example/?b')->withQuery('')->href());
        self::assertSame('wss://a.example/', $url('wss://a.example/?b')->withQuery(null)->href());
        self::assertSame(['bad_url', null], FrameTest::refused(static fn() => Address::wss('https://a.example/')));
    }

    public function testAnAddressIsUnderADomainByWholeLabels(): void
    {
        $discord = Address::hostNames(['discord.gg']);
        $under = static fn(string $text): bool => Address::under(Address::wss($text), $discord);
        self::assertTrue($under('wss://discord.gg/'));
        self::assertTrue($under('wss://gateway-us-east1-b.discord.gg/'));
        self::assertTrue($under('wss://GATEWAY.Discord.GG./'));
        self::assertFalse($under('wss://evildiscord.gg/'));
        self::assertFalse($under('wss://discord.gg.evil.example/'));
        self::assertFalse($under('wss://192.0.2.1/'));
        self::assertFalse($under('wss://0x7f.1/'));
        self::assertFalse($under('wss://[2001:db8::1]/'));
        self::assertTrue(
            Address::under(Address::wss('wss://wss-primary.slack.com/link'), Address::hostNames(['Slack.com.'])),
        );
        self::assertFalse(Address::under(Address::wss('wss://wss-primary.slack.com/'), []));
    }

    public function testADomainIsNamedByAHostName(): void
    {
        self::assertSame(
            ['api.example', 'localhost', 'xn--bcher-kva.example', 'api.0xg'],
            Address::hostNames(['API.example.', 'localhost', 'xn--bcher-kva.example', 'api.0xg']),
        );
        self::assertCount(1, Address::hostNames([str_repeat('a.', 126) . 'a']));
        foreach ([
            '',
            '.',
            'a..b',
            '-a.example',
            'a-.example',
            'a_b.example',
            str_repeat('a', 64) . '.example',
            str_repeat('a.', 126) . 'ab',
            '10.1',
            'api.0x7f',
            'api.0X',
        ] as $name) {
            try {
                Address::hostNames([$name]);
                self::fail("{$name} was taken");
            } catch (ValueError $error) {
                self::assertSame('"' . $name . '" is not a host name', $error->getMessage());
            }
        }
    }

    public function testTheTimeEndsAtTheLastInstantRustHolds(): void
    {
        self::assertSame(1500, Time::later(1000, 500));
        self::assertSame(Time::LAST, Time::later(1000, PHP_INT_MAX - 1000));
        self::assertSame(Time::LAST, Time::later(0, Time::LAST));
        self::assertSame(5000, Time::micros(new DateTimeImmutable('@0.005')));
        self::assertSame(-1_500_000, Time::micros(new DateTimeImmutable('@-1.5')));
        self::assertNull(Time::instant(null));
        self::assertSame('-2 500000', Time::instant(-1_500_000)?->format('U u'));
        self::assertSame('5 000007', Time::instant(5_000_007)?->format('U u'));
        self::assertSame(Time::LAST, Time::named(1e300));
        self::assertSame(1_500_000, Time::named(1.5));
        self::assertSame(7000, Time::chosen(7, 'it'));
        self::assertSame(-8_640_000_000_000_000_000, Time::micros(new DateTimeImmutable('@-8640000000000')));
        $this->expectExceptionObject(new ValueError('the time is farther from 1970 than a session holds'));
        Time::micros(new DateTimeImmutable('@8640000000001'));
    }

    public function testATimeBeforeTheFarthestIsRefused(): void
    {
        $this->expectException(ValueError::class);
        Time::micros(new DateTimeImmutable('@-8640000000001'));
    }

    public function testAWaitAMillisecondTooLongIsRefused(): void
    {
        $this->expectExceptionObject(
            new ValueError('it is a count of milliseconds to 9007199254740991, not 9007199254740992'),
        );
        Time::chosen(9_007_199_254_740_992, 'it');
    }
}
