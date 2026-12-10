<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\IdempotencyKey;
use Lunarlight\Http\IdempotencyKeyError;
use Lunarlight\Http\IdempotencyKeyKind;
use Lunarlight\Http\Request;
use Lunarlight\Secret\SecretText;
use PHPUnit\Framework\TestCase;

final class IdempotencyKeyTest extends TestCase
{
    public function testAKeyIsShownAsWrittenAndRefusedWhereItGoesWrong(): void
    {
        self::assertSame('order 17', (string) IdempotencyKey::new('order 17'));
        $refusals = [
            ['a b ', IdempotencyKeyKind::Character, 3],
            ["a\x01 ", IdempotencyKeyKind::Character, 1],
            ['"abc"', IdempotencyKeyKind::Character, 0],
            ["a\x1Fb", IdempotencyKeyKind::Character, 1],
            ["a~\x7F", IdempotencyKeyKind::Character, 2],
        ];
        self::assertSame('a"b"', (string) IdempotencyKey::new('a"b"'));
        foreach ($refusals as [$key, $kind, $at]) {
            try {
                IdempotencyKey::new($key);
                self::fail('the key was taken');
            } catch (IdempotencyKeyError $refused) {
                self::assertSame([$kind, $at], [$refused->reason, $refused->at]);
            }
        }
        self::assertSame(
            'an idempotency key is printable ASCII and spaces, with no space at an end and no `"` first',
            IdempotencyKeyKind::Character->says(),
        );
        $this->expectExceptionMessage('an idempotency key is not empty, at byte 0');
        IdempotencyKey::new('');
    }

    public function testARequestCarriesItsKeyOnceAndMayBeSentAgain(): void
    {
        $request = new Request('POST', 'https://api.example/charges', [
            ['idempotency-key', SecretText::of('old')],
            ['Accept', SecretText::of('application/json')],
        ]);
        self::assertFalse($request->repeats());
        $keyed = $request->idempotent(IdempotencyKey::new('try-1'));
        self::assertTrue($keyed->repeats());
        self::assertSame(
            [['Accept', 'application/json'], ['Idempotency-Key', 'try-1']],
            array_map(static fn(array $header): array => [$header[0], $header[1]->expose()], $keyed->headers),
        );
        self::assertSame(
            ['POST', 'https://api.example/charges', null, Request::MOST],
            [$keyed->method, $keyed->url->expose(), $keyed->body(), $keyed->mostBytes],
        );
    }
}
