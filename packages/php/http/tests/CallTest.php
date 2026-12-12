<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\CallError;
use Lunarlight\Http\CallKind;
use Lunarlight\Http\HeaderError;
use Lunarlight\Http\Headers;
use Lunarlight\Http\IdempotencyKey;
use Lunarlight\Http\MediaReading;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Secret\SecretText;
use PHPUnit\Framework\TestCase;

final class CallTest extends TestCase
{
    public function testAJsonRequestKeepsWhatElseItWas(): void
    {
        $request = (new Request('POST', 'https://api.example/', [], null, 10))
            ->idempotent(IdempotencyKey::new('k'))
            ->json('{}');
        self::assertSame(['{}', 10, true], [$request->body(), $request->mostBytes, $request->repeatable]);
    }

    public function testAHeaderThatCannotBeWrittenAsOneIsRefusedWithoutRepeatingIt(): void
    {
        $url = 'https://api.example/';
        $given = static fn(string $name, string $value): Request => new Request('GET', $url, [
            [$name, SecretText::of($value)],
        ]);
        $made = [
            [static fn() => $given('X-Token', "s3cr3t\r\nX-Admin: 1"), 'value', 6],
            [static fn() => $given('X-Token', "s3cr3t\n"), 'value', 6],
            [static fn() => $given('X-Token', "s3\0cr3t"), 'value', 2],
            [static fn() => $given("X-Token\r", 's3cr3t'), 'name', 7],
            [static fn() => $given('X-s3cr3t:', 'a'), 'name', 8],
            [static fn() => $given('', 's3cr3t'), 'name', 0],
            [static fn() => (new Request('GET', $url))->replacing('X-Token', SecretText::of("\rs3cr3t")), 'value', 0],
            [static fn() => $given('X-Token', ' s3cr3t'), 'value', 0],
            [static fn() => $given('X-Token', "s3cr3t\t"), 'value', 6],
            [static fn() => $given('X-Token', 's3cr3t '), 'value', 6],
            [static fn() => $given('X-Token', "s3\x7Fcr3t"), 'value', 2],
            [static fn() => $given('X-Token', "s3\x01cr3t"), 'value', 2],
            [static fn() => $given('X-Token', "caf\u{e9}"), 'value', 3],
            [static fn() => $given('X-Token', "bot/\u{20ac}\n"), 'value', 4],
            [static fn() => $given('X-Token', "\xE9"), 'value', 0],
            // A line feed at the end is a fault of its own, not the end of the text.
            [static fn() => $given('X-Token', "s3 \n"), 'value', 3],
        ];
        foreach ($made as [$make, $kind, $at]) {
            try {
                $make();
                self::fail('the header was taken');
            } catch (HeaderError $refused) {
                self::assertSame([$kind, $at], [$refused->kind, $refused->at]);
                self::assertStringNotContainsString('s3cr3t', $refused->getMessage());
            }
        }
        $kept = $given("!#$%&'*+-.^_`|~0aZ", "s3 cr3t \tee~");
        self::assertSame("s3 cr3t \tee~", $kept->header('!#$%&\'*+-.^_`|~0az')?->expose());
        self::assertNull(Headers::unwritable('X-Empty', ''));
    }

    public function testAHeaderReceivedIsMalformedOnlyWhereRfc9110RefusesIt(): void
    {
        foreach (["caf\u{e9}", "\u{e9}", "a\tb \u{20ac}", '', "\x80"] as $value) {
            self::assertNull(Headers::malformed('X-Note', $value), $value);
        }
        $malformed = [
            ['X-Note', "caf\u{e9} ", 'value', 5],
            ['X-Note', " \u{e9}", 'value', 0],
            ['X-Note', "\u{e9}\r\n", 'value', 2],
            ['X-Note', "a\x7F", 'value', 1],
            ["X-N\u{f6}te", 'a', 'name', 3],
            ['', 'a', 'name', 0],
        ];
        foreach ($malformed as [$name, $value, $kind, $at]) {
            $fault = Headers::malformed($name, $value);
            self::assertSame([$kind, $at], [$fault?->kind, $fault?->at]);
        }
    }

    public function testARefusalQuotesItsBodyWithheldAndWithWhatIsNotUtf8Replaced(): void
    {
        try {
            (new Response(400, [], "bad \xFF input password=hunter2"))->jsonBody();
            self::fail('the refusal was read');
        } catch (CallError $refused) {
            self::assertSame(CallKind::Status, $refused->reason);
            self::assertSame("bad \u{FFFD} input password=[REDACTED]", $refused->said);
            self::assertSame("the service answered 400: {$refused->said}", $refused->getMessage());
        }
        try {
            (new Response(503, [], null))->jsonBody();
            self::fail('the refusal was read');
        } catch (CallError $refused) {
            self::assertSame([null, 'the service answered 503'], [$refused->said, $refused->getMessage()]);
        }
    }

    public function testASuccessThatIsNoJsonOrTooLongSaysSo(): void
    {
        $answers = [
            [[['Content-Type', 'text/html']], '<p>', 'the answer is not JSON'],
            [[], null, 'the answer is longer than the request reads'],
        ];
        foreach ($answers as [$headers, $body, $said]) {
            try {
                (new Response(200, $headers, $body))->jsonBody();
                self::fail('the answer was read');
            } catch (CallError $refused) {
                self::assertSame([$said, null], [$refused->getMessage(), $refused->said]);
            }
        }
    }

    public function testASuccessesTypeIsReadAsTheCallerSaysStrictlyByDefault(): void
    {
        $bare = new Response(200, [['Content-Type', 'application/json; charset']], '{}');
        self::assertSame('{}', $bare->jsonBody(MediaReading::Lenient));
        $html = new Response(200, [['Content-Type', 'text/html; charset']], '<p>');
        $refused = [
            static fn(): string => $bare->jsonBody(),
            static fn(): string => $bare->jsonBody(MediaReading::Strict),
            static fn(): string => $html->jsonBody(MediaReading::Lenient),
        ];
        foreach ($refused as $read) {
            try {
                $read();
                self::fail('the answer was read');
            } catch (CallError $error) {
                self::assertSame(CallKind::NotJson, $error->reason);
            }
        }
    }
}
