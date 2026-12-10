<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Tests;

use Closure;
use DateTimeImmutable;
use InvalidArgumentException;
use Lunarlight\Cassette\Answered;
use Lunarlight\Cassette\Body;
use Lunarlight\Cassette\Cassette;
use Lunarlight\Cassette\Exchange;
use Lunarlight\Cassette\Internal\Reader;
use Lunarlight\Cassette\Limits;
use Lunarlight\Cassette\Omission;
use Lunarlight\Cassette\ReadError;
use Lunarlight\Http\Unanswered;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/** Reading a cassette's file, and writing one. */
final class FileTest extends TestCase
{
    /** A cassette of one exchange with `text` in place of its URL. */
    private static function withUrl(string $text): string
    {
        return '{"version":1,"exchanges":[{"request":{"method":"GET","url":' . $text
            . ',"headers":[],"body":{"text":[]}},"failure":"broken"}]}';
    }

    /** A cassette of one exchange whose response is `response`, as the file writes it. */
    private static function responding(string $response): string
    {
        return '{"version":1,"exchanges":[{"request":{"method":"GET","url":"https://a.example","headers":[],'
            . '"body":{"text":[]}},"response":' . $response . '}]}';
    }

    /** The error `json` is read with. */
    private static function refusal(string $json): ReadError
    {
        try {
            Cassette::fromJson($json);
        } catch (ReadError $error) {
            return $error;
        }
        self::fail('read');
    }

    public function testAMisspeltNameIsRefusedWithTheNameItMeant(): void
    {
        $failed = static fn(string $failure): string => '{"version":1,"exchanges":[{"request":{"method":"GET",'
            . '"url":"https://a","headers":[],"body":{"text":[]}},"failure":' . $failure . '}]}';
        $misspelt = self::refusal($failed('"timed_ot"'));
        self::assertSame(
            'exchanges[0].failure in the cassette is not a kind of failure; did you mean `timed_out`?',
            $misspelt->getMessage(),
        );
        self::assertSame('timed_out', $misspelt->meant);
        self::assertNull(self::refusal($failed('"lost"'))->meant);
        self::assertNull(self::refusal($failed('7'))->meant);
        self::assertSame(
            'exchanges[0].failure in the cassette is not a kind of failure',
            self::refusal($failed('7'))->getMessage(),
        );
    }

    public function testAnErrorSaysWhereAndQuotesNothing(): void
    {
        self::assertCount(1, Cassette::fromJson(self::withUrl('"https://a"'))->exchanges);
        $wrong = self::refusal(self::withUrl('"hunter2"'));
        self::assertSame(
            'exchanges[0].request.url in the cassette is not an absolute URL without a login or a fragment',
            $wrong->getMessage(),
        );
        self::assertSame(
            ['invalid', 'exchanges[0].request.url', 'an absolute URL without a login or a fragment', null],
            [$wrong->kind, $wrong->at, $wrong->wanted, $wrong->found],
        );
        self::assertSame('exchanges in the cassette is not a list', self::refusal('{"version":1}')->getMessage());
        self::assertSame(
            'exchanges[0] in the cassette is not an object',
            self::refusal('{"version":1,"exchanges":[1]}')->getMessage(),
        );
        self::assertSame(
            'exchanges[0] in the cassette is not a request with either a response or a failure',
            self::refusal('{"version":1,"exchanges":[{"request":{}}]}')->getMessage(),
        );
        self::assertSame(
            'exchanges[0].request in the cassette is not an object',
            self::refusal('{"version":1,"exchanges":[{"request":1,"failure":"broken"}]}')->getMessage(),
        );
    }

    /** @return iterable<string, array{string, string, string, ?int}> */
    public static function notCassettes(): iterable
    {
        $none = 'the cassette says no version that is a whole number, and this reads version 1 only';
        $of = static fn(int $found): string => "the cassette is of version {$found}, and this reads version 1 only";
        yield 'no JSON' => ['{', 'not_json', 'the cassette is not JSON', null];
        yield 'no UTF-8' => ["\"\xFF\"", 'not_json', 'the cassette is not JSON', null];
        yield 'no version' => ['{}', 'version', $none, null];
        yield 'a list' => ['[]', 'version', $none, null];
        yield 'a number' => ['1', 'version', $none, null];
        yield 'null' => ['null', 'version', $none, null];
        yield 'a text' => ['{"version":"1","exchanges":[]}', 'version', $none, null];
        yield 'a negative' => ['{"version":-1,"exchanges":[]}', 'version', $none, null];
        yield 'a fraction' => ['{"version":1.5,"exchanges":[]}', 'version', $none, null];
        yield 'a negative zero' => ['{"version":-0.0,"exchanges":[]}', 'version', $none, null];
        yield 'too large to tell' => ['{"version":1e300,"exchanges":[]}', 'version', $none, null];
        yield 'past a double' => ['{"version":9007199254740992.0,"exchanges":[]}', 'version', $none, null];
        yield 'the last a double holds' => [
            '{"version":9007199254740991.0,"exchanges":[]}',
            'version',
            $of(9_007_199_254_740_991),
            9_007_199_254_740_991,
        ];
        yield 'zero' => ['{"version":0,"exchanges":[]}', 'version', $of(0), 0];
        yield 'a later one' => ['{"version":2,"exchanges":[]}', 'version', $of(2), 2];
        yield 'a later one with a point' => ['{"version":2.0,"exchanges":[]}', 'version', $of(2), 2];
    }

    #[DataProvider('notCassettes')]
    public function testWhatIsNoCassetteIsToldApart(string $text, string $kind, string $message, ?int $found): void
    {
        $error = self::refusal($text);
        self::assertSame([$kind, $message, $found, null, null], [
            $error->kind,
            $error->getMessage(),
            $error->found,
            $error->at,
            $error->wanted,
        ]);
    }

    public function testAFileIsReadWithinItsLimitsInBytes(): void
    {
        $cassette = '{"version":1,"exchanges":[]}';
        $longest = $cassette . str_repeat(' ', Limits::BYTES - \strlen($cassette));
        self::assertSame([], Cassette::fromJson($longest)->exchanges);
        $error = self::refusal("{$longest} ");
        self::assertSame(
            ['too_long', 'the cassette is longer than 16777216 bytes'],
            [$error->kind, $error->getMessage()],
        );
        $set = new Limits(\strlen($cassette));
        self::assertSame([], Cassette::fromJson($cassette, $set)->exchanges);
        try {
            Cassette::fromJson("{$cassette} ", $set);
            self::fail('a cassette past its limits is read');
        } catch (ReadError $error) {
            self::assertSame('the cassette is longer than 28 bytes', $error->getMessage());
        }
        try {
            Cassette::fromJson('not json', new Limits(7));
            self::fail('a text past its limits is read');
        } catch (ReadError $error) {
            self::assertSame('too_long', $error->kind, 'the length is checked before the text is read');
        }
        self::assertSame(
            [Limits::BYTES, 0, 3, 3],
            [
                (new Limits())->mostBytes(),
                (new Limits(0))->mostBytes(),
                (new Limits())->bytes(3)->mostBytes(),
                new Limits(3)->mostBytes(),
            ],
        );
        try {
            (new Limits())->bytes(-1);
            self::fail('a negative bound is set');
        } catch (InvalidArgumentException) {
        }
        $this->expectException(InvalidArgumentException::class);
        new Limits(-1);
    }

    public function testAWholeNumberMayHaveAPoint(): void
    {
        self::assertSame([], Cassette::fromJson('{"version":1.0,"exchanges":[]}')->exchanges);
        self::assertSame([], Cassette::fromJson('{"version":1E0,"exchanges":[]}')->exchanges);
        $status = Cassette::fromJson(self::responding('{"status":2e2,"headers":[],"body":{"text":[]}}'));
        $answer = $status->exchanges[0]->answer;
        self::assertInstanceOf(Answered::class, $answer);
        self::assertSame(200, $answer->status);
        $encoded = Cassette::fromJson(self::responding(
            '{"status":200,"headers":["Content-Encoding: gzip"],"body":{"omitted":"secret"}}',
        ));
        self::assertCount(1, $encoded->exchanges, 'a body left out is no text, which an encoding cannot have');
    }

    public function testATimeIsWrittenInUtcAndWholeSecondsAndReadOnlySo(): void
    {
        $time = static fn(string $at): string => "{\"version\":1,\"recorded_at\":\"{$at}\",\"exchanges\":[]}";
        self::assertEquals(
            new DateTimeImmutable('2027-01-15T08:00:00Z'),
            Cassette::fromJson($time('2027-01-15T08:00:00Z'))->recordedAt,
        );
        self::assertSame('0001', Cassette::fromJson($time('0001-02-03T04:05:06Z'))->recordedAt?->format('Y'));
        self::assertNotNull(Cassette::fromJson($time('9999-12-30T22:00:00Z'))->recordedAt);
        foreach ([
            '2027-02-30T08:00:00Z',
            '2027-01-15T24:00:00Z',
            '2027-01-15T08:00:60Z',
            '2027-01-15T08:00:00.5Z',
            '2027-01-15T08:00:00+00:00',
            '2027-1-15T08:00:00Z',
            '2027-13-01T08:00:00Z',
            '2027-01-15T08:00:00z',
            '9999-12-30T22:00:01Z',
            ' 2027-01-15T08:00:00Z',
        ] as $wrong) {
            $error = self::refusal($time($wrong));
            self::assertSame(['recorded_at', 'a time in UTC and whole seconds'], [$error->at, $error->wanted], $wrong);
        }
        self::assertSame('invalid', self::refusal('{"version":1,"recorded_at":1,"exchanges":[]}')->kind);
        $made = new Cassette([], new DateTimeImmutable('2027-01-15T09:00:00.999+01:00'));
        self::assertSame(
            "{\n  \"version\": 1,\n  \"recorded_at\": \"2027-01-15T08:00:00Z\",\n  \"exchanges\": []\n}\n",
            $made->toJson(),
        );
        self::assertSame("{\n  \"version\": 1,\n  \"exchanges\": []\n}\n", new Cassette()->toJson());
        self::assertSame('2027-01-15T08:00:00Z', Reader::written(new DateTimeImmutable('2027-01-15T08:00:00.5Z')));
    }

    public function testWhatCannotBeReadIsNotWrittenAndAHeaderIsOneLine(): void
    {
        $written = static fn(string $url): string => new Cassette([
            Make::exchange(Make::asked($url), Make::answered(200, '')),
        ])->toJson();
        self::assertStringContainsString('"url": "https://api.example/"', $written('https://api.example/'));
        self::assertSame('invalid', self::thrown(static fn(): string => $written('/relative'))->kind);
        $request = Make::asked('https://api.example/', Make::headers('Accept: */*', 'X: a: b'));
        $json = new Cassette([Make::exchange($request, Make::answered(200, ''))])->toJson();
        self::assertStringContainsString("\"X: a: b\"\n", $json);
        $broken = Make::asked('https://api.example/', [['X', "\xFF"]]);
        $error = self::thrown(
            static fn(): string => new Cassette([Make::exchange($broken, Make::answered(200, ''))])->toJson(),
        );
        self::assertSame('not_json', $error->kind);
    }

    /** @param Closure(): mixed $writing */
    private static function thrown(Closure $writing): ReadError
    {
        try {
            $writing();
        } catch (ReadError $error) {
            return $error;
        }
        self::fail('written');
    }

    public function testABodyIsWrittenAsTextInBase64OrAsWhyItIsLeftOut(): void
    {
        $response = new Answered(200, [], Body::of("\xFF\x00", true));
        $request = Make::asked('https://api.example/', [], Body::omitted(Omission::Secret));
        $cassette = new Cassette([new Exchange($request, $response, 7)]);
        $json = $cassette->toJson();
        self::assertStringContainsString("\"base64\": \"/wA=\",\n          \"scrubbed\": true", $json);
        self::assertStringContainsString("\"body\": {\n          \"omitted\": \"secret\"\n        }", $json);
        self::assertStringContainsString('"latency_ms": 7', $json);
        self::assertSame(Make::exposed($cassette), Make::exposed(Cassette::fromJson($json)));
        $failed = new Cassette([new Exchange(Make::asked('https://a.example/'), Unanswered::TimedOut)]);
        self::assertStringContainsString("\"failure\": \"timed_out\"\n", $failed->toJson());
        self::assertSame(Unanswered::TimedOut, Cassette::fromJson($failed->toJson())->exchanges[0]->answer);
        $text = new Cassette(
            [Make::exchange(Make::asked('https://a.example/'), Make::answered(200, "{\"a\":1,\n\"b\":\"/\u{2028}\"}"))],
        );
        self::assertStringContainsString("\"text\": [\n            \"{\",\n            \"\\\"a\\\":1,\\n\",\n"
            . "            \"\\\"b\\\":\\\"/\u{2028}\\\"}\"\n          ]", $text->toJson());
    }

    /** @return iterable<string, array{string, string, string}> */
    public static function wrongResponses(): iterable
    {
        $status = 'exchanges[0].response.status';
        $headers = 'exchanges[0].response.headers';
        $header = 'exchanges[0].response.headers[0]';
        $line = 'a header, as `Name: value`';
        $body = 'exchanges[0].response.body';
        $forms = 'a body in one of its forms: `text`, `base64` or `omitted`';
        yield 'a status before the last' => [
            '{"status":199,"headers":[],"body":{"text":[]}}',
            $status,
            'a final status code',
        ];
        yield 'a status past 999' => [
            '{"status":1000,"headers":[],"body":{"text":[]}}',
            $status,
            'a final status code',
        ];
        yield 'the last status of 16 bits' => [
            '{"status":65535,"headers":[],"body":{"text":[]}}',
            $status,
            'a final status code',
        ];
        yield 'a status past 16 bits' => ['{"status":65536,"headers":[],"body":{"text":[]}}', $status, 'a status code'];
        yield 'a status with a fraction' => [
            '{"status":200.5,"headers":[],"body":{"text":[]}}',
            $status,
            'a status code',
        ];
        yield 'a status that is negative' => [
            '{"status":-200,"headers":[],"body":{"text":[]}}',
            $status,
            'a status code',
        ];
        yield 'no status' => ['{"headers":[],"body":{"text":[]}}', $status, 'a status code'];
        yield 'headers as an object' => ['{"status":200,"headers":{},"body":{"text":[]}}', $headers, 'a list'];
        yield 'a header without a space' => ['{"status":200,"headers":["a:b"],"body":{"text":[]}}', $header, $line];
        yield 'a header without a name' => ['{"status":200,"headers":[": b"],"body":{"text":[]}}', $header, $line];
        yield 'a name with a space' => ['{"status":200,"headers":["a b: c"],"body":{"text":[]}}', $header, $line];
        yield 'a value with U+0000' => ['{"status":200,"headers":["A: b\u0000"],"body":{"text":[]}}', $header, $line];
        yield 'a value with a return' => ['{"status":200,"headers":["A: b\r"],"body":{"text":[]}}', $header, $line];
        yield 'a value with a line feed' => ['{"status":200,"headers":["A: b\n"],"body":{"text":[]}}', $header, $line];
        yield 'how it was sent' => [
            '{"status":200,"headers":["Transfer-encoding: chunked"],"body":{"text":[]}}',
            $header,
            $line,
        ];
        yield 'a header that is a number' => ['{"status":200,"headers":[1],"body":{"text":[]}}', $header, $line];
        yield 'a length of a text' => [
            '{"status":200,"headers":["Content-length: 1"],"body":{"text":["a"]}}',
            $headers,
            'without `Content-Length`, which an empty body alone has',
        ];
        yield 'a length of a body left out' => [
            '{"status":200,"headers":["Content-Length: 1"],"body":{"omitted":"secret"}}',
            $headers,
            'without `Content-Length`, which an empty body alone has',
        ];
        yield 'an encoding of a text' => [
            '{"status":200,"headers":["Content-Encoding: gzip"],"body":{"text":["a"]}}',
            $headers,
            'without `Content-Encoding`, which a text has not',
        ];
        yield 'an empty piece' => [
            '{"status":200,"headers":[],"body":{"text":[""]}}',
            "{$body}.text[0]",
            'a piece of text',
        ];
        yield 'a piece that is a number' => [
            '{"status":200,"headers":[],"body":{"text":[1]}}',
            "{$body}.text[0]",
            'a piece of text',
        ];
        yield 'pieces as one text' => ['{"status":200,"headers":[],"body":{"text":"a"}}', "{$body}.text", 'a list'];
        yield 'no bytes' => ['{"status":200,"headers":[],"body":{"base64":""}}', "{$body}.base64", 'bytes in base64'];
        yield 'a space in Base64' => [
            '{"status":200,"headers":[],"body":{"base64":"a b="}}',
            "{$body}.base64",
            'bytes in base64',
        ];
        yield 'Base64 without padding' => [
            '{"status":200,"headers":[],"body":{"base64":"YQ"}}',
            "{$body}.base64",
            'bytes in base64',
        ];
        yield 'Base64 that is a number' => [
            '{"status":200,"headers":[],"body":{"base64":1}}',
            "{$body}.base64",
            'bytes in base64',
        ];
        yield 'another reason' => [
            '{"status":200,"headers":[],"body":{"omitted":"big"}}',
            "{$body}.omitted",
            'a reason to leave a body out',
        ];
        yield 'two forms' => ['{"status":200,"headers":[],"body":{"text":[],"base64":"YQ=="}}', $body, $forms];
        yield 'no form' => ['{"status":200,"headers":[],"body":{}}', $body, $forms];
        yield 'a body that is a list' => ['{"status":200,"headers":[],"body":[]}', $body, 'an object'];
        yield 'not scrubbed' => [
            '{"status":200,"headers":[],"body":{"text":[],"scrubbed":false}}',
            "{$body}.scrubbed",
            '`true`',
        ];
        yield 'scrubbed as a number' => [
            '{"status":200,"headers":[],"body":{"text":[],"scrubbed":1}}',
            "{$body}.scrubbed",
            '`true`',
        ];
    }

    #[DataProvider('wrongResponses')]
    public function testAResponseIsReadAsTheSchemaSays(string $response, string $at, string $wanted): void
    {
        $error = self::refusal(self::responding($response));
        self::assertSame(['invalid', $at, $wanted], [$error->kind, $error->at, $error->wanted]);
    }

    public function testWhatTheSchemaAllowsIsRead(): void
    {
        $kept = Cassette::fromJson(self::responding(
            '{"status":999,"headers":["Content-Encoding: gzip"],"body":{"base64":"YQ==","scrubbed":true}}',
        ))->exchanges[0]->answer;
        self::assertSame(
            Make::exposed(new Answered(999, [['Content-Encoding', 'gzip']], Body::of('a', true))),
            Make::exposed($kept),
        );
        $gzip = Cassette::fromJson(self::responding(
            '{"status":200,"headers":["Content-Encoding: gzip","content-length: 0","X: a: b"],"body":{"text":[]}}',
        ));
        self::assertInstanceOf(Answered::class, $gzip->exchanges[0]->answer);
        self::assertSame(
            [['Content-Encoding', 'gzip'], ['content-length', '0'], ['X', 'a: b']],
            $gzip->exchanges[0]->answer->headers(),
        );
        $other = Cassette::fromJson(self::responding(
            '{"status":200,"headers":[],"body":{"text":["a\u0000","b"],"more":1},"more":[]}',
        ));
        self::assertInstanceOf(Answered::class, $other->exchanges[0]->answer);
        self::assertSame(Make::exposed(Body::of("a\0b")), Make::exposed($other->exchanges[0]->answer->body()));
        $omitted = Cassette::fromJson(self::responding('{"status":200,"headers":[],"body":{"omitted":"too_long"}}'));
        self::assertInstanceOf(Answered::class, $omitted->exchanges[0]->answer);
        self::assertSame(
            Make::exposed(Body::omitted(Omission::TooLong)),
            Make::exposed($omitted->exchanges[0]->answer->body()),
        );
    }

    public function testARequestNamesItsMethodInCapitalsAndItsUrlInFull(): void
    {
        $request = static fn(string $method, string $url): string => '{"version":1,"exchanges":[{"request":'
            . '{"method":' . $method . ',"url":' . $url . ',"headers":[],"body":{"text":[]}},'
            . '"failure":"refused","latency_ms":4294967295}]}';
        $read = Cassette::fromJson($request('"M-SEARCH"', '"http://a"'))->exchanges[0];
        self::assertSame(
            [0xFFFF_FFFF, 'M-SEARCH', Unanswered::Refused],
            [$read->latencyMs, $read->request->method, $read->answer],
        );
        foreach (['"get"', '"-A"', '""', '1', '"A B"', '"G1"'] as $method) {
            self::assertSame('a method', self::refusal($request($method, '"http://a"'))->wanted, $method);
        }
        $file = $request('"GET"', '"http://a"');
        self::assertSame('a kind of failure', self::refusal(str_replace('"refused"', '"lost"', $file))->wanted);
        self::assertSame(
            'a number of milliseconds',
            self::refusal(str_replace('4294967295', '4294967296', $file))->wanted,
        );
        self::assertSame('a number of milliseconds', self::refusal(str_replace('4294967295', '-0.0', $file))->wanted);
        self::assertSame(
            'a request with either a response or a failure',
            self::refusal(str_replace('"failure"', '"response":1,"failure"', $file))->wanted,
        );
        self::assertSame('a method', self::refusal(str_replace('"method":"GET",', '', $file))->wanted);
        self::assertSame(
            'exchanges[0].request.headers',
            self::refusal(str_replace('"headers":[]', '"headers":null', $file))->at,
        );
    }

    /** @return iterable<string, array{string, bool}> */
    public static function addresses(): iterable
    {
        yield 'a path and a query' => ['https://a.example/b?c', true];
        yield 'a host alone' => ['http://a', true];
        yield 'a query with a slash' => ['https://a.example?b/c', true];
        yield 'another scheme' => ['ftp://a.example', false];
        yield 'a scheme in capitals' => ['HTTPS://a.example', false];
        yield 'no host before a path' => ['https:///b', false];
        yield 'no host before a query' => ['https://?b', false];
        yield 'a login' => ['https://u@a.example', false];
        yield 'a login without TLS' => ['http://u@a.example', false];
        yield 'no host without TLS' => ['http:///b', false];
        yield 'an @ in the path' => ['https://a.example/@b', true];
        yield 'a fragment' => ['https://a.example/#b', false];
        yield 'a space' => ['https://a.example/ b', false];
        yield 'U+0000' => ["https://a.example/\0", false];
        yield 'a control' => ["https://a.example/\x1F", false];
        yield 'U+007F' => ["https://a.example/\x7Fb", true];
        yield 'no scheme' => ['//a.example', false];
        yield 'nothing' => ['', false];
    }

    #[DataProvider('addresses')]
    public function testAnAddressIsAbsoluteWithAHost(string $url, bool $address): void
    {
        self::assertSame($address, Reader::isAddress($url));
    }

    public function testACassetteThatHoldsTheSameExchangesKeepsTheFileItWouldReplace(): void
    {
        $one = Make::asked('https://api.example/');
        $written = new Cassette([new Exchange($one, Make::answered(200, ''), 3)], new DateTimeImmutable('@0'));
        $again = new Cassette([new Exchange($one, Make::answered(200, ''), 4)], new DateTimeImmutable('@1'));
        self::assertSame($written, $again->over($written));
        $url = 'https://api.example/';
        foreach ([
            [Make::exchange(Make::asked($url), Make::answered(404, ''))],
            [Make::exchange($one, Make::answered(200, '')), Make::exchange($one, Make::answered(200, ''))],
            [],
            [new Exchange($one, Unanswered::Broken)],
            [Make::exchange(new \Lunarlight\Cassette\Asked('POST', $url, [], Body::of('')), Make::answered(200, ''))],
            [Make::exchange(Make::asked("{$url}x"), Make::answered(200, ''))],
            [Make::exchange(Make::asked($url, [['A', 'b']]), Make::answered(200, ''))],
            [Make::exchange(Make::asked($url, [], Body::of('a')), Make::answered(200, ''))],
            [Make::exchange(Make::asked($url), Make::answered(200, 'a'))],
            [Make::exchange(Make::asked($url), Make::answered(200, '', [['A', 'b']]))],
            [Make::exchange(Make::asked($url), new Answered(200, [], Body::omitted(Omission::Secret)))],
            [Make::exchange(Make::asked($url), new Answered(200, [], Body::of('', true)))],
        ] as $at => $other) {
            $recorded = new Cassette($other);
            self::assertSame($recorded, $recorded->over($written), (string) $at);
        }
        $left = new Exchange($one, new Answered(200, [], Body::omitted(Omission::Secret)));
        self::assertTrue($left->sameAs($left));
        self::assertFalse($left->sameAs(new Exchange($one, new Answered(200, [], Body::omitted(Omission::TooLong)))));
        $failed = new Exchange($one, Unanswered::Broken);
        self::assertTrue($failed->sameAs(new Exchange($one, Unanswered::Broken)));
        self::assertFalse($failed->sameAs(new Exchange($one, Unanswered::Refused)));
        self::assertFalse($failed->sameAs($left));
    }
}
