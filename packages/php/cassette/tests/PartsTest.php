<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Tests;

use Lunarlight\Cassette\Asked;
use Lunarlight\Cassette\Body;
use Lunarlight\Cassette\Ids;
use Lunarlight\Cassette\Internal\Address;
use Lunarlight\Cassette\Internal\Bytes;
use Lunarlight\Cassette\Internal\Credentials;
use Lunarlight\Cassette\Internal\Given;
use Lunarlight\Cassette\Internal\Json;
use Lunarlight\Cassette\Internal\Marked;
use Lunarlight\Cassette\Internal\Text;
use Lunarlight\Cassette\Internal\Writer;
use Lunarlight\Cassette\Omission;
use Lunarlight\Cassette\Received;
use Lunarlight\Cassette\Sent;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use stdClass;

/** The parts the reader, the writer, the scrub and the replay are made of. */
final class PartsTest extends TestCase
{
    /** @return iterable<string, array{string, list<string>}> */
    public static function cuts(): iterable
    {
        yield 'nothing' => ['', []];
        yield 'text with a comma' => ['a,b', ['a,b']];
        yield 'lines' => ["a\n\nb", ["a\n", "\n", 'b']];
        yield 'a line' => ["a\n", ["a\n"]];
        yield 'an object' => ['{"a":1,"b":[]}', ['{', '"a":1,', '"b":[]}']];
        yield 'a list' => ["[1, {}]\n", ['[', '1,', " {}]\n"]];
        yield 'lines of JSON' => ["{\n \"a\":1,\r\n \"b\":2}", ["{\n", " \"a\":1,\r\n", ' "b":2}']];
        yield 'escapes' => ['["a,b","\",\\\\",1]', ['[', '"a,b",', '"\",\\\\",', '1]']];
        yield 'an opening alone' => ['[', ['[']];
        yield 'a comma after it' => ['[,', ['[', ',']];
        yield 'an object in a list' => ['[{,}', ['[', '{', ',}']];
        yield 'text before' => ['x{,a', ['x{,a']];
    }

    /** @param list<string> $cut */
    #[DataProvider('cuts')]
    public function testATextIsCutWhereADiffWantsIt(string $text, array $cut): void
    {
        self::assertSame($cut, Writer::pieces($text));
    }

    public function testBytesAreBase64AsEveryWriterWritesIt(): void
    {
        $encodings = [
            '' => '',
            'f' => 'Zg==',
            'fo' => 'Zm8=',
            'foo' => 'Zm9v',
            'foob' => 'Zm9vYg==',
            "\xFF\x00" => '/wA=',
        ];
        foreach ($encodings as $bytes => $encoded) {
            self::assertSame($bytes, Bytes::fromBase64($encoded));
        }
        foreach (['Zg', 'Zh==', 'Zg=', 'Z===', 'Zm9v Zg==', 'Zg==Zg==', '====', 'Zm-v', "Zg==\n"] as $wrong) {
            self::assertNull(Bytes::fromBase64($wrong), $wrong);
        }
        self::assertSame(
            [
                "\0",
                "\x7F",
                "\u{80}",
                'A',
                'é',
                '€',
                "\u{FFFF}",
                "\u{1F600}",
                "\u{1F601}",
                "\u{10FFFF}",
                "\u{7FF}",
                "\u{800}",
                "\u{10000}",
            ],
            array_map(
                Bytes::character(...),
                [0, 0x7F, 0x80, 0x41, 0xE9, 0x20AC, 0xFFFF, 0x1F600, 0x1F601, 0x10FFFF, 0x7FF, 0x800, 0x10000],
            ),
        );
        self::assertSame("\u{D7FF}\u{E000}", Bytes::character(0xD7FF) . Bytes::character(0xE000));
    }

    public function testTextIsReadAsUnicodeSpacesIt(): void
    {
        $spaces = [0x09, 0x0A, 0x0D, 0x20, 0x85, 0xA0, 0x1680, 0x2000, 0x200A, 0x2028, 0x2029, 0x202F, 0x205F, 0x3000];
        foreach ($spaces as $point) {
            $space = Bytes::character($point);
            self::assertSame(\strlen($space), Text::spaceAt("a{$space}", 1), dechex($point));
            self::assertSame(\strlen($space), Text::spaceBefore("{$space}a", \strlen($space)), dechex($point));
            self::assertSame('', Text::trim($space), dechex($point));
        }
        foreach ([0x08, 0x0E, 0x1F, 0x21, 0x84, 0x86, 0x200B, 0x2030, 0xFEFF, 0x3001, 0x1681] as $point) {
            $other = Bytes::character($point);
            self::assertSame(0, Text::spaceAt($other, 0), dechex($point));
            self::assertSame(0, Text::spaceBefore($other, \strlen($other)), dechex($point));
            self::assertSame($other, Text::trim($other), dechex($point));
        }
        $spaced = "\u{85} a b\u{3000}\t";
        self::assertSame(
            ["a b\u{3000}\t", "\u{85} a b", 'a b'],
            [Text::trimStart($spaced), Text::trimEnd($spaced), Text::trim($spaced)],
        );
        self::assertSame(
            ['', '', "\xFF", "\x85"],
            [Text::trim(" \t "), Text::trimStart(''), Text::trim(" \xFF "), Text::trimEnd("\x85")],
        );
        self::assertSame(
            ['', '', '', '', 'a', 'a', 'a'],
            [
                Text::trimEnd(' '),
                Text::trimEnd("\t "),
                Text::trimEnd("\u{3000}"),
                Text::trimEnd("\u{A0}"),
                Text::trimEnd("a\u{A0}"),
                Text::trimEnd("a\u{85}\u{3000}"),
                Text::trimEnd('a'),
            ],
            'from the end, a space of each length',
        );
        self::assertTrue(Text::sameName('X-Key', 'x-KEY'));
        self::assertFalse(Text::sameName("\u{212A}ey", 'key'));
        self::assertFalse(Text::sameName('É', 'é'));
    }

    public function testJsonIsReadAsEveryReaderOfTheFormatReadsIt(): void
    {
        $object = new stdClass();
        $object->b = null;
        self::assertEquals([[1, 'a', $object]], Json::decoded('[1, "a", {"b": null}]'));
        self::assertSame([false], Json::decoded('false'));
        foreach (['{', '"\ud800"', '{"\udc00":1}', '1e400', '[-1e999]', '{"a":[1e999]}', '', "\"\xFF\""] as $wrong) {
            self::assertNull(Json::decoded($wrong), $wrong);
        }
        self::assertSame(["\u{1F600}"], Json::decoded('"\ud83d\ude00"'));
        self::assertNotNull(Json::decoded(str_repeat('[', 127) . str_repeat(']', 127)));
        self::assertNull(Json::decoded(str_repeat('[', 128) . str_repeat(']', 128)));
        self::assertNotNull(Json::decoded(str_repeat('{"a":', 127) . '1' . str_repeat('}', 127)));
        self::assertNull(Json::decoded(str_repeat('{"a":', 128) . '1' . str_repeat('}', 128)));
        self::assertSame('a"b', Json::string(" \"a\\\"b\"\u{3000}"));
        self::assertNull(Json::string('1'));
        self::assertNull(Json::string('"a'));
        self::assertNull(Json::string('["a"]'));
        self::assertSame('"a\"/\u0000é"', Json::quoted("a\"/\0é"));
        self::assertSame("\"a\u{FFFD}\"", Json::quoted("a\xFF"), 'a byte that is no UTF-8 is a replacement character');
        foreach (['1', ' -0.5e+3 ', "\t2\n", '1E9'] as $number) {
            self::assertTrue(Json::isNumber($number), $number);
        }
        foreach (['01', '1.', '.5', '+1', '1e400', 'a', '', "\u{A0}1", '0x1'] as $other) {
            self::assertFalse(Json::isNumber($other), $other);
        }
    }

    /** PHP gives no object a name that starts with U+0000, and the format allows one. */
    public function testANameThatStartsWithNulIsRead(): void
    {
        $decoded = Json::decoded('{"\u0000a":"\u0000","b":["x\u0000",{"\u0000":1}],"c":"\\\\u0000"}');
        self::assertNotNull($decoded);
        $value = $decoded[0];
        self::assertInstanceOf(stdClass::class, $value);
        $fields = get_object_vars($value);
        self::assertSame(["\u{FDD0}a", 'b', 'c'], array_keys($fields));
        self::assertSame("\0", $fields["\u{FDD0}a"]);
        self::assertSame('\u0000', $fields['c']);
        self::assertIsArray($fields['b']);
        self::assertSame("x\0", $fields['b'][0]);
        self::assertEquals((object) ["\u{FDD0}" => 1], $fields['b'][1]);
        $taken = Json::decoded("{\"\\u0000\":\"\u{FDD0}\",\"\\ufdd1\":2}");
        self::assertNotNull($taken);
        self::assertEquals((object) ["\u{FDD2}" => "\u{FDD0}", "\u{FDD1}" => 2], $taken[0]);
        $every = '';
        foreach (range(0xFDD0, 0xFDEF) as $code) {
            $every .= Bytes::character($code);
        }
        self::assertNull(Json::decoded("{\"\\u0000\":\"{$every}\"}"));
        $last = Json::decoded("{\"\\u0000\":\"" . substr($every, 0, -3) . '"}');
        self::assertNotNull($last, 'the last noncharacter stands in where the text holds every other');
        self::assertInstanceOf(stdClass::class, $last[0]);
        self::assertSame(["\u{FDEF}"], array_keys(get_object_vars($last[0])));
        self::assertNull(Json::decoded('{"\u0000":1e999}'));
    }

    /**
     * A run of backslashes before `u0000` escapes U+0000 where it is odd, its pairs each an escaped
     * backslash, and escapes none where it is even. A name keeps the noncharacter in its place.
     */
    public function testARunOfBackslashesEscapesNulWhereItIsOdd(): void
    {
        $decoded = Json::decoded(<<<'JSON'
            {"\u0000":1,"\\\u0000":3,"\\\\u0000":4,"\\\\\u0000":5}
            JSON);
        self::assertNotNull($decoded);
        self::assertInstanceOf(stdClass::class, $decoded[0]);
        self::assertSame(
            ["\u{FDD0}" => 1, "\\\u{FDD0}" => 3, '\\\\u0000' => 4, "\\\\\u{FDD0}" => 5],
            get_object_vars($decoded[0]),
        );
    }

    public function testATextIsTakenApartAtItsMarkers(): void
    {
        $marked = Marked::of('a[REDACTED]b[REDACTED:KEY]');
        self::assertSame(['a', 'b', ''], $marked->around);
        self::assertSame(['[REDACTED:KEY]'], $marked->named());
        self::assertSame('A[REDACTED]B[REDACTED:KEY]', Marked::outside('a[REDACTED]b[REDACTED:KEY]', strtoupper(...)));
        foreach (['', '[REDACTED', '[REDACTED:]', '[REDACTED:a b]', '[REDACTED:a', '[REDACTED;a]'] as $text) {
            self::assertSame([$text], Marked::of($text)->around, $text);
        }
        foreach ([128 => 1, 129 => 0] as $length => $names) {
            self::assertCount($names, Marked::of('[REDACTED:' . str_repeat('a', $length) . ']')->named());
        }
        self::assertCount(1, Marked::of('[REDACTED:' . str_repeat("\u{1F600}", 128) . ']')->named());
        self::assertCount(0, Marked::of('[REDACTED:' . str_repeat("\u{1F600}", 129) . ']')->named());
        self::assertCount(1, Marked::of('[REDACTED:' . str_repeat('é€', 64) . ']')->named());
        self::assertCount(1, Marked::of('[REDACTED:' . str_repeat("\u{800}", 128) . ']')->named());
        self::assertCount(
            1,
            Marked::of('[REDACTED:' . str_repeat("\xC0\x80", 128) . ']')->named(),
            'as its first byte says',
        );
        self::assertCount(0, Marked::of("[REDACTED:a\u{3000}]")->named());
        self::assertSame(['x[REDACTED', 'y'], Marked::of('x[REDACTED[REDACTED]y')->around);
        self::assertSame(['[REDACTED:a]', '[REDACTED:c]'], Marked::of('[REDACTED:a]b[REDACTED:c]')->markers);
        self::assertTrue(Marked::alone('[REDACTED:KEY]'));
        self::assertFalse(Marked::alone('Bearer [REDACTED]'));
        self::assertFalse(Marked::alone('[REDACTED]x'));
        self::assertFalse(Marked::alone(''));
        self::assertFalse(Marked::alone('[REDACTED][REDACTED]'));
    }

    /** @return iterable<string, array{string, string, bool}> */
    public static function covered(): iterable
    {
        yield 'the same' => ['abc', 'abc', true];
        yield 'more' => ['abc', 'abcd', false];
        yield 'nothing for a marker' => ['a[REDACTED]', 'a', true];
        yield 'text for a marker' => ['a[REDACTED]', 'abc', true];
        yield 'another start' => ['a[REDACTED]', 'bc', false];
        yield 'a marker first' => ['[REDACTED]c', 'abc', true];
        yield 'another end' => ['[REDACTED]c', 'ab', false];
        yield 'one letter for two' => ['a[REDACTED]a', 'a', false];
        yield 'two letters for two' => ['a[REDACTED]a', 'aa', true];
        yield 'a path' => ['/[REDACTED]/b/[REDACTED]/d', '/1/b/2/d', true];
        yield 'another path' => ['/[REDACTED]/b/[REDACTED]/d', '/1/c/2/d', false];
        yield 'a piece once for twice' => ['[REDACTED]b[REDACTED]b[REDACTED]', 'abc', false];
        yield 'a piece twice' => ['[REDACTED]b[REDACTED]b[REDACTED]', 'abbc', true];
        yield 'markers alone' => ['[REDACTED][REDACTED]', 'abc', true];
        yield 'a piece that is the end' => ['x[REDACTED]y[REDACTED]y', 'xy', false];
    }

    #[DataProvider('covered')]
    public function testAMarkerCoversAnyText(string $recorded, string $asked, bool $covers): void
    {
        self::assertSame($covers, Marked::covers($recorded, $asked));
    }

    public function testAHeaderIsKnownHoweverItIsSpelledAndOnlyItsCredentialGoes(): void
    {
        foreach (['Authorization', 'X_API_KEY', ' set-cookie ', "\u{85}cookie"] as $name) {
            self::assertTrue(Credentials::carries($name), $name);
        }
        foreach (['accept', 'x-api-keys', "set-\u{212A}", 'COOKIE2'] as $name) {
            self::assertFalse(Credentials::carries($name), $name);
        }
        foreach ([
            ['Authorization', 'Bearer a b', 'Bearer [REDACTED]'],
            ['proxy-authorization', 'a', '[REDACTED]'],
            ['Proxy-Authorization', 'Basic a', 'Basic [REDACTED]'],
            ['Authorization', 'Bot [REDACTED:KEY]', 'Bot [REDACTED:KEY]'],
            ['Authorization', 'Bearer ', 'Bearer '],
            ['Set-Cookie', 'a=b=c; Path=/', 'a=[REDACTED]; Path=/'],
            ['Set-Cookie', 'a=; Max-Age=0', 'a=; Max-Age=0'],
            ['Set-Cookie', 'a', '[REDACTED]'],
            ['Cookie', 'a=1; b=2', 'a=[REDACTED]; b=[REDACTED]'],
            ['Cookie', 'a=1;;b', 'a=[REDACTED];;[REDACTED]'],
            ['Cookie', '', ''],
            ['X-Api-Key', 'a b=c', '[REDACTED]'],
            [' Authorization', 'Bearer a', '[REDACTED]'],
        ] as [$name, $value, $masked]) {
            self::assertSame($masked, Credentials::masked($name, $value), "{$name}: {$value}");
        }
        $long = '0123456789abcdef';
        self::assertSame([$long], Credentials::held('Cookie', "a=nl; b={$long}; c=[REDACTED:LONG_ENOUGH]"));
        self::assertSame([], Credentials::held('Cookie', 'b=0123456789abcde'));
        self::assertSame([str_repeat('é', 8)], Credentials::held('Cookie', 'b=' . str_repeat('é', 8)));
        self::assertSame([$long], Credentials::held('Authorization', "Bearer {$long}"));
        $other = 'fedcba9876543210';
        self::assertSame([$long, $other], Credentials::held('Cookie', "a={$long}; b={$other}"));
    }

    public function testAnIdIsTheSameNumberWhereverItIs(): void
    {
        $given = new Given(new Ids(4, 5, 1001), ['7777']);
        foreach ([
            '/a/5555/b/44444' => '/a/1001/b/1002',
            '44444 5555 333 666666' => '1002 1001 333 666666',
            '7777' => '7777',
            '%205555%2' => '%201001%2',
            '%e2%805555%e55555' => '%e2%801001%e51001',
            '%x5555' => '%x1001',
            '%1é' => '%1é',
            '%5' => '%5',
            '8888' => '1003',
            'none' => 'none',
            '' => '',
        ] as $text => $renumbered) {
            self::assertSame($renumbered, $given->renumbered((string) $text), (string) $text);
        }
        $ids = new Ids(1, 2, 7);
        self::assertSame([1, 2, 7], [$ids->shortest, $ids->longest, $ids->first]);
        self::assertSame('%7é 8', new Given($ids, [])->renumbered('%1é 9'));
        self::assertSame("%7\u{1F600}", new Given($ids, [])->renumbered("%1\u{1F600}"));
        self::assertSame('%A1 %A17', new Given($ids, [])->renumbered('%A1 %A12'));
    }

    public function testAnAddressHasNoLoginAndNoFragment(): void
    {
        foreach ([
            'https://a.example' => 'https://a.example',
            'https://u:p@w@a.example/@me?x=@#top' => 'https://a.example/@me?x=@',
            'https://u@a.example?q=/' => 'https://a.example?q=/',
            '/relative' => '/relative',
            '/relative#top' => '/relative',
        ] as $url => $address) {
            self::assertSame($address, Address::of($url));
        }
        $request = new Asked('PUT', 'https://u:hunter2@a.example/', [], Body::of(''));
        self::assertSame('PUT https://[REDACTED]@a.example/', $request->shown());
    }

    /** What is dumped shows no credential, and says how long a body is. */
    public function testWhatMayHoldACredentialIsNotShown(): void
    {
        $request = new Asked(
            'GET',
            'https://u:hunter2@a.example/',
            [['Authorization', 'hunter2']],
            Body::of('hunter2'),
        );
        $response = Make::answered(200, 'hunter2', [['Set-Cookie', 'hunter2']]);
        $sent = new Sent('get', 'https://u:hunter2@a.example/', [['Authorization', 'hunter2']], 'hunter2');
        $received = new Received(200, [['Set-Cookie', 'hunter2']], 'hunter2');
        $left = new Received(200, [], null);
        $shown = print_r([$request, $response, $sent, $received, $left, Body::omitted(Omission::TooLong)], true);
        self::assertStringNotContainsString('hunter2', $shown);
        self::assertStringContainsString('https://[REDACTED]@a.example/', $shown);
        self::assertStringContainsString('[body] => 7 bytes', $shown);
        self::assertStringContainsString('[body] => not kept', $shown);
        self::assertStringContainsString('[body] => too_long', $shown);
        self::assertStringContainsString('[0] => Authorization', $shown);
        self::assertStringContainsString('[0] => Set-Cookie', $shown);
        self::assertSame(
            [
                [
                    'method' => 'GET',
                    'url' => 'https://[REDACTED]@a.example/',
                    'headers' => ['Authorization'],
                    'body' => $request->body(),
                ],
                ['status' => 200, 'headers' => ['Set-Cookie'], 'body' => $response->body()],
                [
                    'method' => 'GET',
                    'url' => 'https://[REDACTED]@a.example/',
                    'headers' => ['Authorization'],
                    'body' => '7 bytes',
                ],
                ['status' => 200, 'headers' => ['Set-Cookie'], 'body' => '7 bytes'],
                ['body' => '7 bytes'],
            ],
            [
                $request->__debugInfo(),
                $response->__debugInfo(),
                $sent->__debugInfo(),
                $received->__debugInfo(),
                $request->body()->__debugInfo(),
            ],
        );
        self::assertFalse(Body::omitted(Omission::TooLong)->scrubbed);
        self::assertSame('GET', $sent->method);
        self::assertSame(['GET', 'PATCH', 'M-SEARCH', 'search'], [
            new Sent('gEt', '/')->method,
            new Sent('patch', '/')->method,
            new Sent('M-SEARCH', '/')->method,
            new Sent('search', '/')->method,
        ]);
    }
}
