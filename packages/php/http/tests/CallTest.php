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
        $kept = $given("!#$%&'*+-.^_`|~0aZ", "s3 cr3t \téé~");
        self::assertSame("s3 cr3t \téé~", $kept->header('!#$%&\'*+-.^_`|~0az')?->expose());
        self::assertNull(Headers::unwritable('X-Empty', ''));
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
