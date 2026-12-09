<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Closure;
use LogicException;
use Lunarlight\Http\Internal\Domain;
use Lunarlight\Http\Internal\Ip;
use Lunarlight\Http\Url;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * The URLs are those a browser's parser, Node's among them, reads and writes as these say. A host
 * in ASCII is read the same with ext-intl and without it, and each such case is run both ways.
 */
final class UrlTest extends TestCase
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
        yield 'https' => ['https://a.example/', 'https://a.example/'];
        yield 'http on its own port' => ['http://a.example:80/', 'http://a.example/'];
        yield 'ws on the port of wss' => ['ws://a.example:443/', 'ws://a.example:443/'];
        yield 'https on a port with zeros' => ['https://a.example:080/', 'https://a.example:80/'];
        yield 'an empty login' => ['wss://@a.example/', 'wss://a.example/'];
        yield 'an empty login with a colon' => ['wss://:@a.example/', 'wss://a.example/'];
        yield 'a user and a password' => ['https://user:pa ss@A.example:443/x', 'https://user:pa%20ss@a.example/x'];
        yield 'a user' => ['wss://user@a.example/', 'wss://user@a.example/'];
        yield 'a password' => ['wss://:pass@a.example/', 'wss://:pass@a.example/'];
        yield 'what a login escapes' => [
            'wss://u%40;=[|]:p:q@@a.example/',
            'wss://u%40%3B%3D%5B%7C%5D:p%3Aq%40@a.example/',
        ];
        yield 'a port' => ['wss://a.example:8443/', 'wss://a.example:8443/'];
        yield 'its own port' => ['wss://a.example:443/', 'wss://a.example/'];
        yield 'its own port with zeros' => ['wss://a.example:00443/', 'wss://a.example/'];
        yield 'an empty port' => ['wss://a.example:/', 'wss://a.example/'];
        yield 'the last port' => ['wss://a.example:65535', 'wss://a.example:65535/'];
        yield 'an escape in the host' => ['wss://a%2Eexample/', 'wss://a.example/'];
        yield 'dots in the path' => ['wss://a.example/b/./c/../d/%2e%2E/e/.', 'wss://a.example/b/e/'];
        yield 'two dots last' => ['wss://a.example/b/c/..', 'wss://a.example/b/'];
        yield 'two dots past the root' => ['wss://a.example/../b', 'wss://a.example/b'];
        yield 'what a path escapes' => [
            "wss://a.example/ \"<>`{}é%41^|",
            'wss://a.example/%20%22%3C%3E%60%7B%7D%C3%A9%41%5E|',
        ];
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
        yield 'an IPv6 address opening with zeros' => ['wss://[0:0:1:2:3:4:5:6]/', 'wss://[::1:2:3:4:5:6]/'];
        yield 'an IPv6 address opening with one zero' => ['wss://[0:1:2:3:4:5:6:7]/', 'wss://[0:1:2:3:4:5:6:7]/'];
        yield 'an IPv6 address with a longer run after a shorter' => [
            'wss://[1:0:0:2:0:0:0:3]/',
            'wss://[1:0:0:2::3]/',
        ];
        yield 'an IPv6 address with a run between two groups' => ['wss://[1:2:0:0:0:3:4:5]/', 'wss://[1:2::3:4:5]/'];
        yield 'a label of Punycode' => ['wss://xn--bcher-kva.example/', 'wss://xn--bcher-kva.example/'];
        yield 'a label of Punycode in capitals' => ['wss://XN--BCHER-KVA.example/', 'wss://xn--bcher-kva.example/'];
        yield 'a label that is no number' => ['wss://a.09x/', 'wss://a.09x/'];
        yield 'ftp' => ['FTP://A.example:21/b', 'ftp://a.example/b'];
        yield 'ftp on another port' => ['ftp://a.example:8021', 'ftp://a.example:8021/'];
        yield 'another scheme with a host' => [
            'Foo://A.Example:21/b/./c/../d?e f\'#g',
            'foo://A.Example:21/b/d?e%20f\'#g',
        ];
        yield 'another scheme with no path' => ['foo://a.example', 'foo://a.example'];
        yield 'another scheme with a backslash in its path' => ['foo://a.example/b\\c', 'foo://a.example/b\\c'];
        yield 'another scheme with an empty host' => ['foo:///b', 'foo:///b'];
        yield 'another scheme with an escape and more in its host' => ["foo://a%41\u{e9}!/", 'foo://a%41%C3%A9!/'];
        yield 'another scheme with an IPv6 address' => ['foo://[::1]:80/', 'foo://[::1]:80/'];
        yield 'another scheme with a login and no host' => ['foo://user@/b', null];
        yield 'another scheme with a forbidden character in its host' => ['foo://a<b/', null];
        yield 'another scheme with a port that is no number' => ['foo://a:x/', null];
        yield 'another scheme with no authority' => ['mailto:ana@a.example', null];
        yield 'another scheme with one slash' => ['foo:/b', null];
        yield 'a file' => ['file://a.example/b', null];
        yield 'a scheme that opens with a digit' => ['1wss://a.example/', null];
        yield 'no scheme' => ['not a url', null];
        yield 'a login and no host' => ['https://user@/x', null];
        yield 'no host' => ['wss:///', null];
        yield 'a port alone' => ['wss://:8443/', null];
        yield 'a port past the last' => ['wss://a.example:65536/', null];
        yield 'a long port' => ['wss://a.example:1000000/', null];
        yield 'a port that is no number' => ['wss://a.example:x/', null];
        yield 'a forbidden character' => ['wss://a<b.example/', null];
        yield 'a forbidden escape' => ['wss://a%25b.example/', null];
        yield 'Punycode that cannot be read' => ['wss://xn--99999999999.example/', null];
        yield 'Punycode in capitals that cannot be read' => ['wss://XN--99999999999.example/', null];
        yield 'Punycode past the last code point' => ['wss://xn--en32g.example/', null];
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
        yield 'an IPv6 address of eight groups and two runs' => ['wss://[1:2:3:4:5:6:7:8::1::]/', null];
        yield 'an IPv6 address with a run of one zero' => ['wss://[1:2:3:4:5:6::8]/', 'wss://[1:2:3:4:5:6:0:8]/'];
        yield 'an IPv6 address with IPv4 after a letter' => ['wss://[::a1.2.3.4]/', null];
        yield 'an IPv6 address with the last IPv4' => ['wss://[::255.255.255.255]/', 'wss://[::ffff:ffff]/'];
        yield 'an IPv4 address of five numbers' => ['wss://1.2.3.4.0/', null];
        yield 'the last IPv4 address' => ['wss://255.255.255.255/', 'wss://255.255.255.255/'];
        yield 'an IPv4 number with leading zeros' => ['wss://0x0000000000001/', 'wss://0.0.0.1/'];
        yield 'an IPv4 address and a dot' => ['wss://1.2.3.4./', 'wss://1.2.3.4/'];
        yield 'an IPv4 number and a dot' => ['wss://1./', 'wss://0.0.0.1/'];
        yield 'a name that ends in a number and a dot' => ['wss://a.1./', null];
        yield 'a scheme after a digit' => ['1wss://a.example/', null];
        yield 'a login before a host of one letter' => ['wss://u@a/', 'wss://u@a/'];
        yield 'a port after many zeros' => ['wss://a.example:0000000080/', 'wss://a.example:80/'];
        yield 'the last control of ASCII' => ["wss://a.example/a\x7Fb", 'wss://a.example/a%7Fb'];
    }

    /**
     * The hosts the tables of UTS 46 decide, and what each comes to with them and without them.
     *
     * @return iterable<string, array{string, ?string, ?string}>
     */
    public static function mapped(): iterable
    {
        yield 'a host beyond ASCII' => ['wss://bücher.example/', 'wss://xn--bcher-kva.example/', null];
        yield 'an escape beyond ASCII' => ['wss://b%C3%BCcher.example/', 'wss://xn--bcher-kva.example/', null];
        yield 'full-width letters and dots' => ['wss://Ａ．example/', 'wss://a.example/', null];
        yield 'an ideographic full stop' => ["wss://a.b\u{3002}c/", 'wss://a.b.c/', null];
        yield 'a joiner where one may not be' => ["wss://a\u{200D}b.example/", null, null];
        yield 'a label written right to left' => ["wss://\u{05D0}\u{05D1}.example/", 'wss://xn--4dbc.example/', null];
        yield 'Punycode the tables refuse' => ['wss://xn--a-ecp.example/', null, 'wss://xn--a-ecp.example/'];
        // The parser holds a name to no length and no place of a hyphen, which ICU checks.
        yield 'an empty label' => ["wss://\u{E9}..example/", 'wss://xn--9ca..example/', null];
        $long = str_repeat('a', 63);
        yield 'a label longer than DNS takes' => [
            "wss://\u{E9}{$long}.example/",
            "wss://xn--{$long}-9qf.example/",
            null,
        ];
        $labels = implode('.', str_split(str_repeat('a', 242), 60));
        yield 'a name longer than DNS takes' => ["wss://\u{E9}.{$labels}/", "wss://xn--9ca.{$labels}/", null];
        yield 'a hyphen first' => ["wss://-\u{E9}.example/", 'wss://xn----bga.example/', null];
        yield 'a hyphen last' => ["wss://\u{E9}-.example/", 'wss://xn----9fa.example/', null];
        yield 'hyphens third and fourth' => ["wss://ab--\u{E9}.example/", 'wss://xn--ab---epa.example/', null];
    }

    #[DataProvider('urls')]
    public function testAUrlIsReadAndWrittenAsTheParserDoesWithoutTheTables(string $text, ?string $href): void
    {
        self::assertSame($href, Url::read($text, null)?->href());
    }

    #[DataProvider('urls')]
    public function testAUrlIsReadAndWrittenAsTheParserDoesWithTheTables(string $text, ?string $href): void
    {
        self::assertSame($href, Url::read($text, self::icu())?->href());
    }

    #[DataProvider('mapped')]
    public function testAHostTheTablesDecideIsTheParsersWithExtIntlAndRefusedWithout(
        string $text,
        ?string $with,
        ?string $without,
    ): void {
        self::assertSame($with, Url::read($text, self::icu())?->href());
        self::assertSame($with, Url::parse($text)?->href());
        self::assertSame($without, Url::read($text, null)?->href());
    }

    public function testANameLongerThanIcuAnswersForIsRefused(): void
    {
        $long = str_repeat('é.', 127) . 'example';
        self::assertNull(Url::read("wss://{$long}/", self::icu()));
        self::assertNull(Domain::ascii('', self::icu()));
        self::assertSame(
            str_repeat('a.', 127) . 'example',
            Url::read('wss://' . str_repeat('A.', 127) . 'example/', self::icu())?->host(),
        );
    }

    public function testItsPartsAreReadAsTheyAreWritten(): void
    {
        $url = Url::parse('HTTPS://u%41:p@Api.Example:8443/a/b?c=d#e') ?? self::fail('the URL was refused');
        self::assertSame(
            ['https', 'u%41', 'p', 'api.example', true, 8443, '/a/b', 'c=d', 'e'],
            [
                $url->scheme(),
                $url->user()->expose(),
                $url->password()->expose(),
                $url->host(),
                $url->named(),
                $url->port(),
                $url->path(),
                $url->query(),
                $url->fragment(),
            ],
        );
        self::assertFalse(Url::parse('wss://[::1]/')?->named());
        self::assertFalse(Url::parse('wss://10.0.0.1/')?->named());
        self::assertNull(Url::parse('wss://a.example/')?->query());
        self::assertSame('foo://a.example/?%22\'', Url::parse('foo://a.example/')?->withQuery('"\'')->href());
        self::assertSame('https://a.example/?%22%27', Url::parse('https://a.example/')?->withQuery('"\'')->href());
        self::assertFalse(Url::parse('foo:///b')?->named());
        self::assertTrue(Url::parse('foo://a/b')?->named());
        self::assertSame('', Url::parse('wss://a.example/?')?->query());
        self::assertSame('b=c', Url::parse('wss://a.example/?b=c#d?e')?->query());
        self::assertNull(Url::parse('wss://a.example/#d?e')?->query());
    }

    public function testItsQueryIsReplacedAsTheParserWritesIt(): void
    {
        $url = static fn(string $text): Url => Url::parse($text) ?? self::fail("{$text} was refused");
        self::assertSame(
            'wss://u:p@a.example:1/?d%20e#c',
            $url('wss://u:p@a.example:1/?b#c')->withQuery('d e')->href(),
        );
        self::assertSame('wss://a.example/?', $url('wss://a.example/?b')->withQuery('')->href());
        self::assertSame('https://a.example/', $url('https://a.example/?b')->withQuery(null)->href());
    }

    public function testADumpShowsNeitherTheLoginNorWhatThePathHolds(): void
    {
        $url = Url::parse('wss://user:hunter2@a.example:8443/hunter2?hunter2#hunter2')
            ?? self::fail('the URL was refused');
        self::assertSame(
            [
                'scheme' => 'wss',
                'login' => true,
                'host' => 'a.example',
                'port' => 8443,
                'path' => 8,
                'query' => 7,
                'fragment' => 7,
            ],
            $url->__debugInfo(),
        );
        self::assertStringNotContainsString('hunter2', print_r($url, true));
        self::assertSame(['login' => false, 'query' => null, 'fragment' => null], array_intersect_key(
            Url::parse('wss://a.example/')?->__debugInfo() ?? [],
            ['login' => 0, 'query' => 0, 'fragment' => 0],
        ));
        self::assertTrue(Url::parse('wss://:p@a.example/')?->__debugInfo()['login']);
    }

    public function testNoExportOfAUrlShowsItsLoginPathQueryOrFragmentAndNoneIsSerialised(): void
    {
        $url = Url::parse('wss://user:hunter2@a.example/') ?? self::fail('the URL was refused');
        self::assertSame('[REDACTED]', (string) $url->password());
        self::assertSame('[REDACTED]', (string) $url->user());
        self::assertSame('wss://user:hunter2@a.example/', $url->href());
        $exported = var_export($url, true) . var_export((array) $url, true) . json_encode($url);
        self::assertStringNotContainsString('hunter2', $exported);
        $token = Url::parse('https://ghp_TOKEN:pw@github.com/ghp_PATH?access_token=QUERY#FRAGMENT')
            ?? self::fail('the URL was refused');
        $exported = var_export($token, true) . var_export((array) $token, true) . json_encode($token)
            . print_r($token, true);
        foreach (['ghp_TOKEN', 'pw', 'ghp_PATH', 'QUERY', 'FRAGMENT'] as $held) {
            self::assertStringNotContainsString($held, $exported);
        }
        self::assertTrue($token->hasLogin());
        self::assertFalse(Url::parse('https://github.com/')?->hasLogin());
        try {
            serialize($url);
            self::fail('a URL was serialised');
        } catch (LogicException $error) {
            self::assertSame(
                'a URL is not serialised: write it with href where it has to be sent',
                $error->getMessage(),
            );
        }
        $this->expectException(LogicException::class);
        $this->expectExceptionMessage('a URL is not unserialised: read it with Url::parse');
        unserialize('O:' . \strlen(Url::class) . ':"' . Url::class . '":0:{}');
    }

    public function testAnIpv4NumberIsHeldWherePastEveryAddress(): void
    {
        self::assertSame(1 << 32, Ip::number('9999999999999'));
        self::assertSame(0, Ip::number('0'));
        self::assertSame(999_999_999_999, Ip::number('999999999999'));
        self::assertSame(8, Ip::number('010'));
        self::assertNull(Ip::number('0x0g'));
    }

    /**
     * The mapping of UTS 46 as ext-intl gives it. The suite needs ext-intl: without it the parser's
     * answer for a name beyond ASCII cannot be checked.
     *
     * @return Closure(string): ?string
     */
    private static function icu(): Closure
    {
        return Domain::idna()
            ?? self::fail('ext-intl is not loaded, which the parser\'s answer for a name beyond ASCII needs');
    }
}
