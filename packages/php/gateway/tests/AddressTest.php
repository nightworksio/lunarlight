<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Tests;

use DateTimeImmutable;
use Lunarlight\Gateway\Internal\Address;
use Lunarlight\Gateway\Internal\Ip;
use Lunarlight\Gateway\Internal\Time;
use Lunarlight\Gateway\Internal\Url;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ValueError;

final class AddressTest extends TestCase
{
    /** @return iterable<string, array{string, ?string}> */
    public static function urls(): iterable
    {
        yield 'as it is written' => ['wss://gateway.discord.gg/?v=10', 'wss://gateway.discord.gg/?v=10'];
        yield 'no path' => ['wss://gateway.discord.gg', 'wss://gateway.discord.gg/'];
        yield 'space and controls around it' => ["\x01 wss://a.example/ \x1f", 'wss://a.example/'];
        yield 'tabs and newlines in it' => ["ws\ts://a.\nexample/\r", 'wss://a.example/'];
        yield 'the scheme in capitals' => ['WSS://A.Example/', 'wss://a.example/'];
        yield 'backslashes and slashes' => ['wss:\\\\/a.example\\b', 'wss://a.example/b'];
        yield 'no slashes' => ['wss:a.example', 'wss://a.example/'];
        yield 'an empty login' => ['wss://@a.example/', 'wss://a.example/'];
        yield 'an empty login with a colon' => ['wss://:@a.example/', 'wss://a.example/'];
        yield 'a port' => ['wss://a.example:8443/', 'wss://a.example:8443/'];
        yield 'its own port' => ['wss://a.example:443/', 'wss://a.example/'];
        yield 'its own port with zeros' => ['wss://a.example:00443/', 'wss://a.example/'];
        yield 'an empty port' => ['wss://a.example:/', 'wss://a.example/'];
        yield 'the last port' => ['wss://a.example:65535', 'wss://a.example:65535/'];
        yield 'an escape in the host' => ['wss://a%2Eexample/', 'wss://a.example/'];
        yield 'dots in the path' => ['wss://a.example/b/./c/../d/%2e%2E/e/.', 'wss://a.example/b/e/'];
        yield 'two dots last' => ['wss://a.example/b/c/..', 'wss://a.example/b/'];
        yield 'two dots past the root' => ['wss://a.example/../b', 'wss://a.example/b'];
        yield 'what a path escapes' => ["wss://a.example/ \"<>`{}é%41^|", 'wss://a.example/%20%22%3C%3E%60%7B%7D%C3%A9%41%5E|'];
        yield 'what a query escapes' => ["wss://a.example/? \"<>'`{}é", 'wss://a.example/?%20%22%3C%3E%27`{}%C3%A9'];
        yield 'a fragment' => ["wss://a.example/?q#f \"<>`'?#", 'wss://a.example/?q#f%20%22%3C%3E%60\'?#'];
        yield 'an empty query' => ['wss://a.example/?', 'wss://a.example/?'];
        yield 'an IPv4 address' => ['wss://192.0.2.1/', 'wss://192.0.2.1/'];
        yield 'an IPv4 address in short' => ['wss://0x7f.1/', 'wss://127.0.0.1/'];
        yield 'an IPv4 address in octal' => ['wss://0300.0250.0.010./', 'wss://192.168.0.8/'];
        yield 'an IPv4 address as one number' => ['wss://3221225985', 'wss://192.0.2.1/'];
        yield 'an IPv4 address as two' => ['wss://192.513', 'wss://192.0.2.1/'];
        yield 'an IPv4 address with an empty hex' => ['wss://0x.0X', 'wss://0.0.0.0/'];
        yield 'an IPv6 address' => ['wss://[2001:DB8:0:0:0:0:0:1]:8443/', 'wss://[2001:db8::1]:8443/'];
        yield 'an IPv6 address with IPv4' => ['wss://[::ffff:192.0.2.1]/', 'wss://[::ffff:c000:201]/'];
        yield 'an IPv6 address of zeros' => ['wss://[::]/', 'wss://[::]/'];
        yield 'an IPv6 address with the first longest run' => ['wss://[1:0:0:2:0:0:3:4]/', 'wss://[1::2:0:0:3:4]/'];
        yield 'an IPv6 address with one zero' => ['wss://[1:0:2:3:4:5:6:7]/', 'wss://[1:0:2:3:4:5:6:7]/'];
        yield 'an IPv6 address ending in zeros' => ['wss://[1::]/', 'wss://[1::]/'];
        yield 'a label of Punycode' => ['wss://xn--bcher-kva.example/', 'wss://xn--bcher-kva.example/'];
        yield 'a label that is no number' => ['wss://a.09x/', 'wss://a.09x/'];
        yield 'another scheme' => ['https://a.example/', null];
        yield 'ws' => ['ws://a.example/', null];
        yield 'no scheme' => ['not a url', null];
        yield 'a user and a password' => ['wss://user:pass@a.example/', null];
        yield 'a user' => ['wss://user@a.example/', null];
        yield 'a password' => ['wss://:pass@a.example/', null];
        yield 'no host' => ['wss:///', null];
        yield 'a port alone' => ['wss://:8443/', null];
        yield 'a port past the last' => ['wss://a.example:65536/', null];
        yield 'a long port' => ['wss://a.example:1000000/', null];
        yield 'a port that is no number' => ['wss://a.example:x/', null];
        yield 'a host beyond ASCII' => ['wss://bücher.example/', null];
        yield 'an escape beyond ASCII' => ['wss://b%C3%BCcher.example/', null];
        yield 'a forbidden character' => ['wss://a<b.example/', null];
        yield 'a forbidden escape' => ['wss://a%25b.example/', null];
        yield 'Punycode not held to the tables of UTS 46' => ['wss://xn--a-ecp.example/', 'wss://xn--a-ecp.example/'];
        yield 'Punycode that cannot be read' => ['wss://xn--99999999999.example/', null];
        yield 'an IPv4 address out of range' => ['wss://256.0.0.1/', null];
        yield 'an IPv4 address too long' => ['wss://1.2.3.4.5/', null];
        yield 'an IPv4 address with a last part too large' => ['wss://1.2.65536/', null];
        yield 'an IPv4 number past the rest' => ['wss://4294967296/', null];
        yield 'an IPv4 number far past it' => ['wss://99999999999999999999/', null];
        yield 'an IPv4 address with an empty part' => ['wss://1..2/', null];
        yield 'an octal number that is none' => ['wss://a.09/', null];
        yield 'an IPv6 address open' => ['wss://[::1/', null];
        yield 'an open bracket alone' => ['wss://[x/', null];
        yield 'an IPv6 address with three colons' => ['wss://[1:::2]/', null];
        yield 'an IPv6 address with two runs' => ['wss://[1::2::3]/', null];
        yield 'an IPv6 address too long' => ['wss://[1:2:3:4:5:6:7:8:9]/', null];
        yield 'an IPv6 address too short' => ['wss://[1:2:3]/', null];
        yield 'an IPv6 address full with a run' => ['wss://[1:2:3:4::5:6:7:8]/', null];
        yield 'an IPv6 group too long' => ['wss://[12345::]/', null];
        yield 'an IPv6 address with IPv4 out of range' => ['wss://[::1.2.3.256]/', null];
        yield 'an IPv6 address with IPv4 with a zero' => ['wss://[::1.2.3.04]/', null];
        yield 'an IPv6 address with IPv4 before the run' => ['wss://[1.2.3.4::]/', null];
        yield 'an IPv6 address with an empty group' => ['wss://[:1::]/', null];
    }

    #[DataProvider('urls')]
    public function testAUrlIsReadAndWrittenAsAWebSocketClientDoes(string $text, ?string $href): void
    {
        self::assertSame($href, Url::wss($text)?->href());
    }

    public function testItsQueryIsReadAndWrittenAsItIs(): void
    {
        $url = static fn(string $text): Url => Address::wss($text);
        self::assertNull($url('wss://a.example/')->query);
        self::assertSame('', $url('wss://a.example/?')->query);
        self::assertSame('b=c', $url('wss://a.example/?b=c#d?e')->query);
        self::assertNull($url('wss://a.example/#d?e')->query);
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
        self::assertTrue(Address::under(Address::wss('wss://wss-primary.slack.com/link'), Address::hostNames(['Slack.com.'])));
        self::assertFalse(Address::under(Address::wss('wss://wss-primary.slack.com/'), []));
    }

    public function testADomainIsNamedByAHostName(): void
    {
        self::assertSame(
            ['api.example', 'localhost', 'xn--bcher-kva.example', 'api.0xg'],
            Address::hostNames(['API.example.', 'localhost', 'xn--bcher-kva.example', 'api.0xg']),
        );
        self::assertCount(1, Address::hostNames([str_repeat('a.', 126) . 'a']));
        foreach (['', '.', 'a..b', '-a.example', 'a-.example', 'a_b.example', str_repeat('a', 64) . '.example', str_repeat('a.', 126) . 'ab', '10.1', 'api.0x7f', 'api.0X'] as $name) {
            try {
                Address::hostNames([$name]);
                self::fail("{$name} was taken");
            } catch (ValueError $error) {
                self::assertSame('"' . $name . '" is not a host name', $error->getMessage());
            }
        }
    }

    public function testAnIpv4NumberIsHeldWherePastEveryAddress(): void
    {
        self::assertSame(1 << 32, Ip::number('9999999999999'));
        self::assertSame(0, Ip::number('0'));
        self::assertNull(Ip::number('0x0g'));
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
        $this->expectExceptionObject(new ValueError('it is a count of milliseconds to 9007199254740991, not 9007199254740992'));
        Time::chosen(9_007_199_254_740_992, 'it');
    }
}
