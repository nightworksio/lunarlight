<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Tests;

use DateTimeImmutable;
use Lunarlight\Cassette\Answered;
use Lunarlight\Cassette\Asked;
use Lunarlight\Cassette\Body;
use Lunarlight\Cassette\Cassette;
use Lunarlight\Cassette\Exchange;
use Lunarlight\Cassette\Failure;
use Lunarlight\Cassette\Ids;
use Lunarlight\Cassette\Internal\Bytes;
use Lunarlight\Cassette\Internal\Document;
use Lunarlight\Cassette\Internal\Gate;
use Lunarlight\Cassette\Omission;
use Lunarlight\Cassette\Refused;
use Lunarlight\Cassette\Scrub;
use Lunarlight\Redact\Keys;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/** Changing what a document says, finding what is left of a secret, and scrubbing a recording. */
final class ScrubTest extends TestCase
{
    private const string URL = 'https://api.example/';

    /** Assembled, and with every sign that some way of writing escapes. */
    private const string SECRET = 'hunt/er+2&' . "\"é <'\\\n=x";

    public function testWhatIsNotChangedIsCopied(): void
    {
        $text = "{ \"a\" : 10.50,\t\"a\":[ 1 , \"\\u00eb,\\\"]\" ,{ }, [ ]],\r\n\"b\":1e2,\"c\":null}\n";
        self::assertSame($text, Document::rewritten($text, new Shouting()));
        foreach (['', '1', '"a"', '[1', '{"a":"\ud800"}', ' x'] as $wrong) {
            self::assertNull(Document::rewritten($wrong, new Shouting()), $wrong);
        }
        self::assertSame(" \n[1]", Document::rewritten(" \n[1]", new Shouting()));
        self::assertNull(Document::rewritten("\u{3000}[1]", new Shouting()), 'JSON allows no other space');
        self::assertSame('{}', Document::rewritten('{}', new Shouting()));
        self::assertSame('[]', Document::rewritten('[]', new Shouting()));
    }

    /** @return iterable<string, array{string, string}> */
    public static function changes(): iterable
    {
        yield 'a string' => ['["a secret" ]', '["a \"SE\"" ]'];
        yield 'a name and a number' => ['{ "secret" : 170}', '{ "\"SE\"" : 180}'];
        yield 'a number that is written as text' => ['[ 99]', '[ "?"]'];
        yield 'what is no whole number' => ['[17.5,-17]', '[17.5,-17]'];
        yield 'a value taken whole' => ['{"token" : {"a":[1,"}"]} ,"b":1}', '{"token" : "[REDACTED]" ,"b":1}'];
        yield 'a value of zero' => ['{"token":0,"b":{"token":1}}', '{"token":0,"b":{"token":"[REDACTED]"}}'];
        yield 'a marker' => ['{"token":"[REDACTED:A]"}', '{"token":"[REDACTED:A]"}'];
        yield 'a marker with spaces' => ['{"token": "[REDACTED]" }', '{"token": "[REDACTED]" }'];
        yield 'what is no string' => ['[true, null, "17"]', '[true, null, "18"]'];
        yield 'an escape' => ['["\n17"]', '["\n18"]'];
        yield 'a member without a name' => ['[{"a":1}, {"17":"99"}]', '[{"a":1}, {"18":"?"}]'];
    }

    #[DataProvider('changes')]
    public function testWhatIsChangedStaysJson(string $text, string $changed): void
    {
        self::assertSame($changed, Document::rewritten($text, new Shouting()));
    }

    public function testANumberIsWrittenAsANumberOnlyWhereItWasOne(): void
    {
        $numbered = new Shouting(static fn(string $text): string => $text === '5' ? ' 6e2 ' : $text);
        self::assertSame('[ 6e2 , " 6e2 "]', Document::rewritten('[5, "5"]', $numbered));
        $infinite = new Shouting(static fn(string $text): string => $text === '5' ? '1e400' : $text);
        self::assertSame('["1e400"]', Document::rewritten('[5]', $infinite));
        $empty = new Shouting();
        Document::rewritten('[]', $empty);
        self::assertSame([''], $empty->asked);
        $order = new Shouting();
        Document::rewritten('{"12":"34","5":[6]}', $order);
        self::assertSame(['34', '12', '6', '5'], $order->asked, 'a value is read before its name');
    }

    /** @return iterable<string, array{string, string}> */
    public static function named(): iterable
    {
        yield 'a value beside its name' => [
            '[{"name":"Password","value":"a"},{"value":["a"],"Key":"password"}]',
            '[{"name":"Password","value":"a"},{"value":"[REDACTED]","Key":"password"}]',
        ];
        yield 'values beside a header' => [
            '{"header":"password","Values":[1],"other":"a"}',
            '{"header":"password","Values":"[REDACTED]","other":"a"}',
        ];
        yield 'a name that names nothing' => ['{"other":"password","value":"a"}', '{"other":"password","value":"a"}'];
        yield 'a name that is no text' => ['{"name":1,"value":"a"}', '{"name":1,"value":"a"}'];
        yield 'a header and its value' => ['[["Authorization", "a"]]', '[["Authorization", "[REDACTED]"]]'];
        yield 'a header and a marker' => ['[["Authorization", " [REDACTED] "]]', '[["Authorization", "[REDACTED]"]]'];
        yield 'a header and a named marker' => [
            '[["Authorization", "[REDACTED:K]"]]',
            '[["Authorization", "[REDACTED:K]"]]',
        ];
        yield 'a header of no credential' => ['["accept","a"]', '["accept","a"]'];
        yield 'three items' => ['["cookie","a","b"]', '["cookie","a","b"]'];
        yield 'a value that is no text' => ['["cookie",1]', '["cookie",1]'];
        yield 'a name that is no text in a list' => ['[1,"a"]', '[1,"a"]'];
    }

    #[DataProvider('named')]
    public function testAValueIsTakenForTheNameBesideIt(string $text, string $changed): void
    {
        self::assertSame($changed, Document::rewritten($text, new Shouting()));
    }

    private static function gate(): Gate
    {
        return new Gate([self::SECRET, str_repeat('long', 9)]);
    }

    private static function escaped(string $text): string
    {
        return json_encode($text, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE);
    }

    /** `text` in Base64 for a URL, unpadded. */
    private static function urlSafe(string $text): string
    {
        return strtr(rtrim(base64_encode($text), '='), '+/', '-_');
    }

    /** @return iterable<string, array{string}> */
    public static function writings(): iterable
    {
        $secret = self::SECRET;
        $escaped = self::escaped($secret);
        $form = Bytes::formEncoded($secret);
        $lines = base64_encode("a longer text with {$secret} in it");
        $xml = "hunt&#x2F;er&#43;2&amp;&quot;é &lt;&apos;\\\n=x";
        yield 'as it is' => [$secret];
        yield 'in JSON' => [$escaped];
        yield 'in JSON with escapes of its own' => [str_replace(['/', 'é'], ['\/', 'é'], $escaped)];
        yield 'in a form' => [$form];
        yield 'in a URL' => [str_replace('%2B', '+', str_replace('+', '%20', $form))];
        yield 'in Base64 in JSON in JSON' => [self::escaped(base64_encode($escaped))];
        yield 'in XML' => [$xml];
        yield 'in XML otherwise' => [str_replace(['&#x2F;', '=x'], ['&#X2f;', '=x&gt;'], $xml)];
        yield 'in XML with a sign' => [str_replace('&#43;', '&#+43;', $xml)];
        yield 'in Base64 after four' => ['/path/' . self::urlSafe($secret)];
        yield 'in Base64 after three' => ['/pat/' . self::urlSafe($secret)];
        yield 'in Base64 after two' => ['/pa/' . self::urlSafe($secret)];
        yield 'in Base64 after one' => ['/p/' . self::urlSafe($secret)];
        yield 'in Base64 of a mail' => [substr($lines, 0, 30) . "\r\n" . substr($lines, 30)];
        yield 'in Base64 with a character over' => [self::urlSafe("{$secret}.") . 'a'];
        yield 'in hexadecimal' => [bin2hex($secret)];
        yield 'in hexadecimal after one' => ['a' . strtoupper(bin2hex($secret))];
        yield 'in JSON with a line escaped' => [str_replace('\n', '\u000a', $escaped)];
        yield 'in JSON with a sign escaped' => [str_replace('<', '<', $escaped)];
    }

    #[DataProvider('writings')]
    public function testASecretIsFoundHoweverItIsWritten(string $text): void
    {
        self::assertTrue(self::gate()->finds("<{$text}>"));
    }

    public function testWhatHoldsNoSecretIsNotFound(): void
    {
        $plain = [
            '',
            'hunter2',
            '\\',
            '\u12',
            '\ud800',
            '%',
            '%zz',
            '&',
            '&#;',
            '&no;',
            '&#x110000;',
            '&#xd800;',
            '&#-5;',
            '&#x;',
            '&amp',
        ];
        foreach ($plain as $text) {
            self::assertFalse(self::gate()->finds($text), $text);
        }
        self::assertFalse(new Gate([])->finds('text'));
        self::assertTrue(new Gate(['abc'])->finds('xabcx'));
    }

    public function testASecretOfWhitespaceAndControlsIsReadAsJsonWritesIt(): void
    {
        self::assertTrue(new Gate(["a\tb\rc"])->finds('a\tb\rc'));
        self::assertTrue(new Gate(["a\tb\rc"])->finds('a\u0009b\rc'));
        self::assertTrue(new Gate(['a"b/c'])->finds('a\"b\/c'));
        self::assertTrue(new Gate(['abc'])->finds('a\bc'));
        self::assertTrue(new Gate(['a&b'])->finds('a&#38;b'));
        self::assertFalse(new Gate(['a&b'])->finds('a&#x;b'));
        self::assertTrue(new Gate(['a b'])->finds('a+b'));
        self::assertTrue(new Gate(["a\0b"])->finds('a&#x;b'));
        self::assertFalse(new Gate(['abcd'])->finds('6162636'));
        self::assertTrue(new Gate(['abcd'])->finds('x61626364'));
        self::assertTrue(new Gate(['abcd'])->finds('YWJjZA'));
        self::assertTrue(new Gate(['abcd'])->finds('xYWJjZA'));
        self::assertFalse(new Gate(['abcd'])->finds('YW Jj ZA'));
        self::assertFalse(new Gate(['abcdefgh'])->finds('YWJj'));
        self::assertTrue(new Gate(['é'])->finds("\xC3\xA9"));
        self::assertTrue(new Gate(['é'])->finds('%C3%A9'));
        self::assertTrue(new Gate(['a&b'])->finds('a&a&amp;b'));
        self::assertFalse(new Gate(['abc'])->finds('a\ubc'), 'a short escape reads its letter');
        self::assertTrue(new Gate(['abcde'])->finds('YWJjZGU'));
        self::assertTrue(new Gate(['éé'])->finds('&#233;&#xE9;'));
    }

    public function testEachPlaceIsNamedAndNothingIsQuoted(): void
    {
        $request = Make::asked(
            self::URL . '?a=' . str_repeat('long', 9),
            Make::headers('Authorization: Bearer token', 'Accept: */*'),
            Body::omitted(Omission::Secret),
        );
        $response = Make::answered(200, '[{"name":"Cookie","value":"a"}]', [['X-Echo', self::escaped(self::SECRET)]]);
        $quiet = Make::exchange(Make::asked(self::URL), Make::answered(200, '[1]'));
        self::assertSame([
            'exchange 1, in the URL',
            'exchange 1, in a header of the request: Authorization',
            'exchange 1, in a header of the response: X-Echo',
            'exchange 1, in the body of the response',
        ], self::gate()->check(new Cassette([$quiet, Make::exchange($request, $response)])));
        self::assertSame(
            [],
            self::gate()->check(new Cassette([$quiet, new Exchange(Make::asked(self::URL), Failure::Broken)])),
        );
        self::assertSame(
            ['exchange 1, in the body of the response'],
            self::gate()->check(new Cassette([
                $quiet,
                Make::exchange(Make::asked(self::URL), Make::answered(200, self::SECRET)),
            ])),
        );
        $sent = Make::asked(self::URL, [], Body::of(self::SECRET));
        self::assertSame(
            ['exchange 0, in the body of the request'],
            self::gate()->check(new Cassette([new Exchange($sent, Failure::Broken)])),
        );
        $masked = Make::asked(self::URL, Make::headers('Cookie: [REDACTED]'));
        self::assertSame([], self::gate()->check(new Cassette([Make::exchange($masked, Make::answered(200, ''))])));
        $binary = new Answered(200, [], Body::of("\xFF"));
        self::assertSame([], self::gate()->check(new Cassette([Make::exchange(Make::asked(self::URL), $binary)])));
        $named = Make::asked(self::URL, [['X-Name', str_repeat('long', 9)]]);
        self::assertSame(
            ['exchange 0, in a header of the request: X-Name'],
            self::gate()->check(new Cassette([new Exchange($named, Failure::Broken)])),
        );
    }

    /** The text of the only response of what `scrub` makes of one with `body`, as it is flagged. */
    private static function scrubbed(Scrub $scrub, string $body): string
    {
        $made = $scrub->scrubbed(new Cassette([Make::exchange(Make::asked(self::URL), Make::answered(200, $body))]));
        $answer = $made->exchanges[0]->answer;
        self::assertInstanceOf(Answered::class, $answer);
        $text = (string) $answer->body()->bytes();
        self::assertSame($text !== $body, $answer->body()->scrubbed);

        return $text;
    }

    /** The refusal of what `scrub` makes of a response of `body`. */
    private static function refused(Scrub $scrub, string $body): Refused
    {
        try {
            self::scrubbed($scrub, $body);
        } catch (Refused $refused) {
            return $refused;
        }
        self::fail('scrubbed');
    }

    private static function knowing(string $secret): Scrub
    {
        return new Scrub()->knowing(' ', $secret);
    }

    /** @return iterable<string, array{string, string}> */
    public static function bodies(): iterable
    {
        yield 'members of their own' => [
            '{ "token":12, "a" : "x hunter2", "pass":"ok", "list":[1.50]}',
            '{ "token":"[REDACTED]", "a" : "x [REDACTED]", "pass":"ok", "list":[1.50]}',
        ];
        yield 'a document in a string' => [
            '{"secret":{"a":"b"},"body":"{\"token\":1}","c":[{"token":[1]}]}',
            '{"secret":"[REDACTED]","body":"{\"token\":\"[REDACTED]\"}","c":[{"token":"[REDACTED]"}]}',
        ];
        yield 'a stream of events' => [
            "data: {\"token\":1,\"a\":2}\n\ndata: {\"a\":hunter2\n",
            "data: {\"token\":\"[REDACTED]\",\"a\":2}\n\ndata: {\"a\":[REDACTED]\n",
        ];
        yield 'a header told of' => [
            '[{"name":"Authorization","value":"abc"},{"key":"db_password","value":1}]',
            '[{"name":"Authorization","value":"[REDACTED]"},{"key":"db_password","value":"[REDACTED]"}]',
        ];
        yield 'a setting told of' => ['[{"name":"colour","value":"red"}]', '[{"name":"colour","value":"red"}]'];
        yield 'a form' => ['a=1&token=abc&b=2', 'a=1&token=[REDACTED]&b=2'];
        yield 'the same twice' => ['{"a":"x","b":"x"}', '{"a":"x","b":"x"}'];
        yield 'null' => ['{"token":null}', '{"token":"[REDACTED]"}'];
        yield 'a name that is a number' => ['{"0":"hunter2"}', '{"0":"[REDACTED]"}'];
        yield 'nothing' => ['', ''];
    }

    #[DataProvider('bodies')]
    public function testJsonStaysJsonAndEveryOtherByteStays(string $body, string $scrubbed): void
    {
        self::assertSame($scrubbed, self::scrubbed(self::knowing('hunter2'), $body));
    }

    public function testASecretIsTakenOutInTheWaysItIsUsuallyWritten(): void
    {
        self::assertSame(
            '[REDACTED] [REDACTED] [REDACTED] [REDACTED]',
            self::scrubbed(self::knowing('hunt er/2'), 'hunt er/2 hunt%20er%2F2 hunt+er%2F2 aHVudCBlci8y'),
        );
    }

    public function testASecretWrittenOtherwiseIsRefused(): void
    {
        $refusal = self::refused(self::knowing('hunt/er2'), 'hunt&#47;er2');
        self::assertSame(
            "the cassette would hold a credential:\n- exchange 0, in the body of the response",
            $refusal->getMessage(),
        );
        self::assertSame(['leak', ['exchange 0, in the body of the response']], [$refusal->kind, $refusal->places]);
    }

    public function testASecretIsLookedForBeforeIdsAreRenumberedAndAfterNamesAreReplaced(): void
    {
        $scrub = self::knowing('12345678/1234')->renumbering(new Ids(8, 8, 10_000_001));
        self::assertSame('leak', self::refused($scrub, '12345678&#47;1234')->kind);
        $written = new Scrub()->knowing('hunter2')->replacing('colour', 'hunter2');
        self::assertSame('leak', self::refused($written, 'colour')->kind);
    }

    public function testNamesAndIdsAreReplacedOutsideTheMarkers(): void
    {
        $scrub = self::knowing('hunter2')
            ->replacing('RED', 'BLUE')
            ->replacing('7777', '8888')
            ->renumbering(new Ids(4, 4, 1001));
        self::assertSame(
            '{"a":"BLUE [REDACTED]","id":1001,"to":[8888,"1001"],"token":"[REDACTED]"}',
            self::scrubbed($scrub, '{"a":"RED hunter2","id":5555,"to":[7777,"5555"],"token":"a"}'),
        );
        $request = Make::asked(
            self::URL . '5555?token=abc',
            Make::headers('X-Id: 5555', 'Cookie: a=5555'),
            Body::of('6666'),
        );
        $made = $scrub->scrubbed(
            new Cassette([new Exchange($request, Failure::Broken, 9)], new DateTimeImmutable('@0')),
        );
        $first = $made->exchanges[0];
        self::assertSame(self::URL . '1001?token=[REDACTED]', $first->request->url());
        self::assertSame(Make::headers('X-Id: 1001', 'Cookie: a=[REDACTED]'), $first->request->headers());
        self::assertSame(Make::exposed(Body::of('1002', true)), Make::exposed($first->request->body()));
        self::assertSame([Failure::Broken, 9], [$first->answer, $first->latencyMs]);
        self::assertEquals(new DateTimeImmutable('@0'), $made->recordedAt);
        self::assertSame('b [REDACTED:a] b', self::scrubbed(new Scrub()->replacing('a', 'b'), 'a [REDACTED:a] a'));
        self::assertSame('a', self::scrubbed(new Scrub()->replacing('', 'b'), 'a'));
    }

    public function testTheHeadersThatSaySomethingOfTheAnswerAreKept(): void
    {
        $request = Make::asked(self::URL, Make::headers(
            'Accept: */*',
            'Content-Length: 3',
            'Transfer-Encoding: chunked',
            'X-My-Token: abc',
            'X-Named-Token: [REDACTED:KEY]',
            'X-Password: a [REDACTED:KEY]',
            'X-Link: https://a.example/[REDACTED:KEY]/b',
            'Content-Encoding: identity',
        ));
        $response = Make::answered(200, 'abc', Make::headers(
            'content-type: text/plain',
            'Content-Encoding: identity',
            'Content-Length: 3',
            'Server: one',
            'X-Page: 2',
            'Set-Cookie: a=abc; Path=/',
        ));
        $scrub = new Scrub()->keeping('x-page')->keeping('content-length');
        $made = $scrub->scrubbed(new Cassette([Make::exchange($request, $response)]))->exchanges[0];
        self::assertSame(Make::headers(
            'Accept: */*',
            'X-My-Token: [REDACTED]',
            'X-Named-Token: [REDACTED:KEY]',
            'X-Password: [REDACTED]',
            'X-Link: https://a.example/[REDACTED:KEY]/b',
        ), $made->request->headers());
        self::assertInstanceOf(Answered::class, $made->answer);
        self::assertSame(
            Make::headers('content-type: text/plain', 'X-Page: 2', 'Set-Cookie: a=[REDACTED]; Path=/'),
            $made->answer->headers(),
        );
        $gzip = Make::answered(200, '', Make::headers('Content-Encoding: gzip'));
        $kept = self::alone(new Scrub(), Make::asked(self::URL), $gzip)->answer;
        self::assertInstanceOf(Answered::class, $kept);
        self::assertSame(Make::headers('Content-Encoding: gzip'), $kept->headers());
    }

    /** The one exchange of `request` and `answer`, as `scrub` scrubs it. */
    private static function alone(Scrub $scrub, Asked $request, Answered|Failure $answer): Exchange
    {
        return $scrub->scrubbed(new Cassette([new Exchange($request, $answer)]))->exchanges[0];
    }

    public function testACredentialOfAHeaderIsRemovedWhereItIsRepeated(): void
    {
        $request = Make::asked(self::URL, Make::headers('Cookie: a=0123456789abcdef'));
        $made = self::alone(new Scrub(), $request, Make::answered(200, 'you are 0123456789abcdef'))->answer;
        self::assertInstanceOf(Answered::class, $made);
        self::assertSame(Make::exposed(Body::of('you are [REDACTED]', true)), Make::exposed($made->body()));
        $echoed = new Scrub()->scrubbed(new Cassette([Make::exchange(
            Make::asked(self::URL),
            Make::answered(200, 'x 0123456789abcdef', Make::headers('Set-Cookie: a=0123456789abcdef')),
        )]));
        self::assertInstanceOf(Answered::class, $echoed->exchanges[0]->answer);
        self::assertSame('x [REDACTED]', $echoed->exchanges[0]->answer->body()->bytes());
    }

    /** @return iterable<string, array{string, string, Body}> */
    public static function leftOut(): iterable
    {
        yield 'as long as it may be' => ['identity', '0123456789', Body::of('0123456789')];
        yield 'longer' => ['identity', '0123456789a', Body::omitted(Omission::TooLong)];
        yield 'bytes with a secret' => ['identity', "\xFFhunter2", Body::omitted(Omission::Secret)];
        yield 'bytes without one' => ['identity', "\xFFhunter", Body::of("\xFFhunter")];
        yield 'compressed' => ['gzip', 'a', Body::omitted(Omission::Secret)];
        yield 'compressed and empty' => ['gzip', '', Body::of('')];
    }

    #[DataProvider('leftOut')]
    public function testABodyThatCannotBeScrubbedIsLeftOut(string $encoding, string $body, Body $kept): void
    {
        $scrub = self::knowing('hunter2')->atMost(10);
        $response = new Answered(200, [['Content-Encoding', $encoding]], Body::of($body));
        $answer = self::alone($scrub, Make::asked(self::URL), $response)->answer;
        self::assertInstanceOf(Answered::class, $answer);
        self::assertSame(Make::exposed($kept), Make::exposed($answer->body()));
    }

    public function testABodyLeftOutStaysLeftOut(): void
    {
        $leftOut = Make::asked(self::URL, [], Body::omitted(Omission::TooLong));
        $recorded = new Cassette([Make::exchange($leftOut, Make::answered(200, ''))]);
        self::assertSame(
            Make::exposed($recorded),
            Make::exposed(self::knowing('hunter2')->atMost(10)->scrubbed($recorded)),
        );
        $long = str_repeat('a', Scrub::LONGEST_BODY);
        self::assertSame($long, self::scrubbed(new Scrub(), $long));
        $made = self::alone(new Scrub(), Make::asked(self::URL), Make::answered(200, "{$long}a"))->answer;
        self::assertInstanceOf(Answered::class, $made);
        self::assertSame(Make::exposed(Body::omitted(Omission::TooLong)), Make::exposed($made->body()));
    }

    public function testTheRulesAreTheCallers(): void
    {
        $scrub = new Scrub()->redacting(Keys::none()->named('colour'), []);
        self::assertSame('{"colour":"[REDACTED]","token":"a"}', self::scrubbed($scrub, '{"colour":"red","token":"a"}'));
        self::assertSame(
            '{"colour":"red","token":"[REDACTED]"}',
            self::scrubbed($scrub->redacting(), '{"colour":"red","token":"a"}'),
        );
    }

    public function testWhatAScrubKnowsIsNotShown(): void
    {
        $scrub = new Scrub()
            ->knowing('hunter2')
            ->replacing('Jane Doe', 'A. Customer')
            ->renumbering(new Ids(4, 4, 1001));
        $shown = print_r($scrub, true) . var_export($scrub->__debugInfo(), true);
        self::assertStringNotContainsString('hunter2', $shown);
        self::assertStringNotContainsString('Jane', $shown);
        self::assertSame(['keys', 'shapes', 'ids', 'headers', 'longest'], array_keys($scrub->__debugInfo()));
        self::assertSame(
            [Scrub::KEPT, Scrub::LONGEST_BODY],
            [$scrub->__debugInfo()['headers'], $scrub->__debugInfo()['longest']],
        );
        self::assertSame(
            'hunter2',
            self::scrubbed(new Scrub(), 'hunter2'),
            'a scrub is not changed by another made of it',
        );
    }

    public function testAMarkerInARecordingIsKept(): void
    {
        $request = new Asked(
            'POST',
            self::URL . '[REDACTED:KEY]',
            [['Authorization', 'Bearer [REDACTED:KEY]']],
            Body::of('[REDACTED:KEY]'),
        );
        $made = self::knowing('hunter2')->scrubbed(new Cassette([new Exchange($request, Failure::Refused)]));
        self::assertSame(Make::exposed($request), Make::exposed($made->exchanges[0]->request));
    }
}
