<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Tests;

use Closure;
use DateTimeImmutable;
use InvalidArgumentException;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\OAuth\Failure;
use Lunarlight\OAuth\Held;
use Lunarlight\OAuth\Internal\Answer;
use Lunarlight\OAuth\Internal\Json;
use Lunarlight\OAuth\Internal\JsonNumber;
use Lunarlight\OAuth\Internal\JsonObject;
use Lunarlight\OAuth\Response;
use Lunarlight\OAuth\Token;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class TokenTest extends TestCase
{
    /** The failure `made` throws, or null where it throws none. */
    private static function failed(Closure $made): ?Failure
    {
        try {
            $made();
        } catch (Failure $failed) {
            return $failed;
        }

        return null;
    }

    /** @param list<array{string, string}> $headers */
    private static function read(?string $body, int $status = 200, array $headers = []): Token
    {
        return Token::read(new Response($status, $headers, $body));
    }

    public function testJsonIsReadValueByValue(): void
    {
        self::assertSame([null], Json::read('null', 1));
        self::assertEquals(
            [[true, false, null, "a\"\\/\x08\x0c\n\r\t\u{e9}\u{1f600}", new JsonNumber('-1.5e+3')]],
            Json::read(' [true, false, null, "a\"\\\\\/\b\f\n\r\té😀", -1.5e+3] ', 3),
        );
        self::assertSame([[]], Json::read('[]', 3));
        self::assertEquals([new JsonObject([])], Json::read("\u{feff}{}", 3));
        $object = Json::read('{ "a" : 1 , "b" : null }', 3)[0] ?? null;
        self::assertInstanceOf(JsonObject::class, $object);
        self::assertEquals(new JsonNumber('1'), $object->member('a'));
        self::assertNull($object->member('b'));
        self::assertNull($object->member('c'));
        self::assertSame(["A\u{1f600}"], Json::read('"A😀"', 3));
    }

    /** @return iterable<string, array{string}> */
    public static function notJson(): iterable
    {
        foreach ([
            '', ' ', '{"a":1,"a":2}', '[{"a":{"b":1,"b":2}}]', '[[[[1]]]]', '{"a":{"b":{"c":{}}}}',
            '"\ud800"', '"\ud800A"', '"\udc00"', '"\ud800x"', '"\x"', '"\u12"', '"a', "\"\n\"",
            '[1,]', '[1 2]', '{"a" 1}', '{1:2}', '{"a":1,}', '01', '1.', '-', 'nul', 'true false',
            "\u{feff}\u{feff}1", "\"\xff\"",
        ] as $text) {
            yield json_encode($text, JSON_THROW_ON_ERROR | JSON_INVALID_UTF8_SUBSTITUTE) => [$text];
        }
    }

    #[DataProvider('notJson')]
    public function testJsonIsRefusedWhereItIsNotJsonIsDeeperOrNamesAMemberTwice(string $text): void
    {
        self::assertNull(Json::read($text, 3));
    }

    public function testARefusalIsNamedByACodeOAuthWouldWrite(): void
    {
        self::assertTrue(Answer::isCode('invalid_grant'));
        self::assertFalse(Answer::isCode('Invalid'));
        self::assertFalse(Answer::isCode(''));
        self::assertTrue(Answer::isCode(str_repeat('a', 64)));
        self::assertFalse(Answer::isCode(str_repeat('a', 65)));
    }

    public function testANumberIsCountedWhereAnIntegerHoldsIt(): void
    {
        self::assertSame(0, Answer::count('0'));
        self::assertSame(7, Answer::count('007'));
        self::assertSame(\PHP_INT_MAX, Answer::count((string) \PHP_INT_MAX));
        self::assertNull(Answer::count('9223372036854775808'));
        self::assertNull(Answer::count('10000000000000000000'));
        self::assertSame(999_999_999_999_999_999, Answer::count('999999999999999999'));
        self::assertNull(Answer::count('1.0'));
        self::assertNull(Answer::count(''));
    }

    public function testATokenIsReadWithWhatCameWithItEachTokenASecret(): void
    {
        $token = self::read('{"access_token":"a1","token_type":"Bearer","expires_in":"3600","refresh_token":"r1",'
            . '"id_token":"i1","scope":"a b","issued_token_type":"urn:x"}');
        self::assertSame('a1', $token->accessToken->expose());
        self::assertSame(['Bearer', 3600, 'a b', 'urn:x'], [$token->tokenType, $token->expiresIn, $token->scope, $token->issuedTokenType]);
        self::assertSame(['r1', 'i1'], [$token->refreshToken?->expose(), $token->idToken?->expose()]);
        self::assertDoesNotMatchRegularExpression('/a1|r1|i1/', print_r($token, true));
        self::assertSame('[REDACTED:access_token]', (string) $token->accessToken);
    }

    public function testATokenLastsAsLongAsItSaysInWholeSeconds(): void
    {
        $lasts = static fn(string $written): ?int => self::read("{\"access_token\":\"a\",\"expires_in\":{$written}}")->expiresIn;
        self::assertSame(0, $lasts('0'));
        self::assertSame(0, $lasts('-5'));
        self::assertSame(\PHP_INT_MAX, $lasts('99999999999999999999'));
        foreach (['1.5', '1e3', '"1.5"', '"-5"', '""', 'true'] as $written) {
            self::assertSame('malformed', self::failed(static fn() => $lasts($written))?->kind, $written);
        }
        $token = self::read('{"access_token":"a","refresh_token":"","id_token":null}');
        self::assertNull($token->refreshToken);
        self::assertNull($token->idToken);
        self::assertNull($token->expiresIn);
    }

    public function testATokenIsRefusedAsTheAnswerSays(): void
    {
        $kind = static fn(?string $body, int $status = 200): ?string => self::failed(static fn() => self::read($body, $status))?->kind;
        self::assertSame('tokenless', $kind('{}'));
        self::assertSame('tokenless', $kind('{"access_token":""}'));
        self::assertSame('tokenless', $kind('{"access_token":"a b"}'));
        self::assertSame('malformed', $kind('{"access_token":1}'));
        self::assertSame('malformed', $kind('[]'));
        self::assertSame('malformed', $kind("\xff"));
        self::assertSame('malformed', $kind('{"error":1}'));
        self::assertSame('too_large', $kind(null));
        self::assertSame('too_large', $kind(str_repeat(' ', Token::MOST_ANSWER_BYTES + 1)));
        self::assertSame('refused', $kind('{"access_token":"a"}', 199));
        $failure = self::failed(static fn() => self::read('{"error":"Bad Thing"}'));
        self::assertSame(['refused', 200, null], [$failure?->kind, $failure?->status, $failure?->errorCode]);
        $failure = self::failed(static fn() => self::read('{"error":"invalid_grant","error_codes":[70008]}', 400));
        self::assertSame(['refused', 400, 'invalid_grant', 70_008], [$failure?->kind, $failure?->status, $failure?->errorCode, $failure?->number]);
        $failure = self::failed(static fn() => self::read('{"error_codes":["7"]}', 400));
        self::assertSame([null, null], [$failure?->errorCode, $failure?->number]);
        $failure = self::failed(static fn() => self::read(null, 302));
        self::assertSame(['refused', 302], [$failure?->kind, $failure?->status]);
        $failure = self::failed(static fn() => self::read('', 503, [['Retry-After', '7']]));
        self::assertSame(['busy', 503, 7.0], [$failure?->kind, $failure?->status, $failure?->retryAfter]);
        $failure = self::failed(static fn() => self::read('', 429));
        self::assertSame(['busy', 429, null], [$failure?->kind, $failure?->status, $failure?->retryAfter]);
    }

    private static function lasting(?int $seconds): Token
    {
        return self::read($seconds === null ? '{"access_token":"a"}' : "{\"access_token\":\"a\",\"expires_in\":{$seconds}}");
    }

    public function testATokenIsHeldUntilItsMarginBeforeItsEnd(): void
    {
        $clock = new StoppedClock(new DateTimeImmutable('2027-01-15T08:00:00Z'));
        $held = new Held();
        self::assertNull($held->current($clock));
        self::assertTrue($held->keep(self::lasting(600), $clock));
        $clock->advance(299_999);
        self::assertSame('a', $held->current($clock)?->expose());
        $clock->advance(1);
        self::assertNull($held->current($clock));
        self::assertTrue($held->keep(self::lasting(7200), $clock));
        $clock->advance(3_299_999);
        self::assertSame('a', $held->current($clock)?->expose());
        self::assertStringNotContainsString("'a'", print_r($held, true));
        self::assertSame(['margin' => 300, 'longest' => 3600], array_slice($held->__debugInfo(), 0, 2));
        $held->forget();
        self::assertNull($held->current($clock));
    }

    public function testATokenIsNotHeldWhereItLastsNoLongerThanItsMarginOrDidNotSay(): void
    {
        $clock = new StoppedClock(new DateTimeImmutable('2027-01-15T08:00:00Z'));
        $held = new Held(10, 20);
        self::assertFalse($held->keep(self::lasting(10), $clock));
        self::assertFalse($held->keep(self::lasting(null), $clock));
        self::assertTrue($held->keep(self::lasting(11), $clock));
        self::assertFalse($held->keep(self::lasting(0), $clock));
        self::assertNull($held->current($clock));
        $late = new StoppedClock(new DateTimeImmutable('@253402207190'));
        self::assertTrue(new Held(0)->keep(self::lasting(9), $late));
        self::assertFalse(new Held(0)->keep(self::lasting(11), $late));
    }

    public function testAHeldTokenTakesNoNegativeTime(): void
    {
        $this->expectException(InvalidArgumentException::class);
        new Held(0, -1);
    }

    public function testAHeldTokenTakesNoNegativeMargin(): void
    {
        $this->expectException(InvalidArgumentException::class);
        new Held(-1);
    }
}
