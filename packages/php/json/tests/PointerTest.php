<?php

declare(strict_types=1);

namespace Lunarlight\Json\Tests;

use Lunarlight\Json\Json;
use Lunarlight\Json\Limits;
use Lunarlight\Json\Pointer;
use Lunarlight\Json\PointerError;
use Lunarlight\Json\PointerKind;
use PHPUnit\Framework\TestCase;

final class PointerTest extends TestCase
{
    public function testEveryValueHasThePointerThatNamesIt(): void
    {
        $document = Json::parse('{"a/b": [1, {"~": null}], "": true}');
        foreach ($document->values() as $node) {
            $pointer = $node->pointer();
            self::assertSame($node, $document->pointed($pointer), $pointer->written());
            self::assertSame($pointer->tokens(), Pointer::parse($pointer->written())->tokens());
        }
        self::assertTrue($document->root()->pointer()->isRoot());
        self::assertSame('/a~1b/1/~0', Pointer::root()->child('a/b')->child('1')->child('~')->written());
        self::assertNull($document->pointed(Pointer::parse('/a~1b/0/x')));
        self::assertNull($document->pointed(Pointer::parse('/nope/x')));
        self::assertNull($document->pointed(Pointer::parse('/a~1b/9/x')));
        self::assertNull($document->pointed(Pointer::parse('/a~1b/01')));
        self::assertSame(['/ab'], [Pointer::parse('/ab', new Limits()->bytes(3))->written()]);
        try {
            Pointer::parse('/ab', new Limits()->bytes(2));
            self::fail('the pointer was read');
        } catch (PointerError $refused) {
            self::assertSame(PointerKind::TooLong, $refused->reason);
        }
    }

    public function testAnErrorSaysWhereAndNeverWhatAndADumpCountsTheTokens(): void
    {
        try {
            Pointer::parse('/token~s3cr3t');
            self::fail('the pointer was read');
        } catch (PointerError $refused) {
            self::assertSame(PointerKind::Escape, $refused->reason);
            self::assertStringNotContainsString('s3cr3t', $refused->getMessage());
        }
        self::assertSame(['tokens' => 2], Pointer::parse('/a/b')->__debugInfo());
        foreach (PointerKind::cases() as $kind) {
            self::assertNotSame('', $kind->says());
        }
    }
}
