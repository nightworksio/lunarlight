<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\CallError;
use Lunarlight\Http\CallKind;
use Lunarlight\Http\IdempotencyKey;
use Lunarlight\Http\MediaReading;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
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
