<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use LogicException;
use Lunarlight\Redact\Checked;
use Lunarlight\Redact\Gate;
use Lunarlight\Redact\Leak;
use Lunarlight\Redact\Redactor;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;

final class GateTest extends TestCase
{
    private const string SECRET = 'hunter2hunter2';

    public function testATextIsCheckedForTheSecretsItHolds(): void
    {
        $gate = self::gate();
        self::assertTrue($gate->finds('a ' . self::SECRET . ' b'));
        self::assertFalse($gate->finds('an ordinary line'));
        self::assertFalse(new Gate()->finds(self::SECRET));
        self::assertFalse(new Gate(Secret::of(" \t"))->finds(" \t"));
    }

    public function testACheckedTextIsTheTextAndOnlyAGateMakesOne(): void
    {
        $checked = self::gate()->check('an ordinary line');
        self::assertSame('an ordinary line', $checked->text);
        self::assertSame('an ordinary line', (string) $checked);
        self::assertSame('{"checked":"an ordinary line"}', json_encode(['checked' => $checked]));
        self::assertFalse(new ReflectionClass(Checked::class)->getConstructor()?->isPublic());
        try {
            serialize($checked);
            self::fail('it is serialised');
        } catch (LogicException) {
        }
        $this->expectException(LogicException::class);
        unserialize('O:' . \strlen(Checked::class) . ':"' . Checked::class . '":0:{}');
    }

    public function testALeakSaysNeitherWhichNorWhereAndAGateShowsNone(): void
    {
        $gate = self::gate();
        try {
            $gate->check('a ' . self::SECRET . ' b');
            self::fail('it is not refused');
        } catch (Leak $leak) {
            self::assertSame('the text holds a known secret', $leak->getMessage());
            self::assertStringNotContainsString(self::SECRET, (string) $leak);
        }
        self::assertSame(['secrets' => 1], $gate->__debugInfo());
        self::assertStringNotContainsString(self::SECRET, print_r($gate, true));
        self::assertStringNotContainsString(self::SECRET, var_export($gate, true));
        try {
            serialize($gate);
            self::fail('it is serialised');
        } catch (LogicException) {
        }
        $this->expectException(LogicException::class);
        unserialize('O:' . \strlen(Gate::class) . ':"' . Gate::class . '":0:{}');
    }

    public function testWhatARedactorWritesIsChecked(): void
    {
        $gate = self::gate();
        self::assertSame(
            'a [REDACTED] b',
            $gate->redacted(new Redactor(known: [self::SECRET]), 'a ' . self::SECRET . ' b')->text,
        );
        $this->expectException(Leak::class);
        $gate->redacted(new Redactor(), 'a ' . self::SECRET . ' b');
    }

    /** @return iterable<string, array{string}> */
    public static function written(): iterable
    {
        $rest = substr(self::SECRET, 1);
        $hex = bin2hex(self::SECRET);
        yield 'escaped' => ['"' . str_replace('h', \chr(92) . 'u0068', self::SECRET) . '"'];
        yield 'percent' => ["%68{$rest}"];
        yield 'decimal' => ["&#104;{$rest}"];
        yield 'signed' => ["&#+104;{$rest}"];
        yield 'hexadecimal' => ["&#x68;{$rest}"];
        yield 'named' => ['&amp;' . self::SECRET];
        yield 'two bytes' => ['&#xE9;&#x68;' . $rest];
        yield 'three bytes' => ['&#x20AC;&#x68;' . $rest];
        yield 'four bytes' => ['&#x1F600;&#x68;' . $rest];
        yield 'base64' => [base64_encode(self::SECRET)];
        yield 'after a slash' => ['/' . base64_encode('x' . self::SECRET)];
        yield 'hex' => [$hex];
        yield 'hex a digit in' => ["0{$hex}"];
        yield 'deep' => [base64_encode(base64_encode(base64_encode(self::SECRET)))];
    }

    #[DataProvider('written')]
    public function testEveryWayASecretIsWrittenIsRead(string $text): void
    {
        self::assertTrue(self::gate()->finds($text));
    }

    public function testATextIsReadThreeLayersDeepAndNoDeeper(): void
    {
        self::assertFalse(
            self::gate()->finds(base64_encode(base64_encode(base64_encode(base64_encode(self::SECRET))))),
        );
    }

    /**
     * Each text after an escape of its own kind that does say `b`, so that it is read, and is
     * found only where what reads as no escape is left as it is.
     *
     * @return iterable<string, array{string, string}>
     */
    public static function noEscapes(): iterable
    {
        $backslash = \chr(92);
        foreach (['&#xD800;x', '&#x110000;x', '&zz;x', '&#zz;x', '&nothing at all'] as $text) {
            yield $text => ['&#98;', $text];
        }
        foreach (['%zzx', '%2'] as $text) {
            yield $text => ['%62', $text];
        }
        foreach (["a{$backslash}ud800b", "a{$backslash}uzzzzb", "x{$backslash}"] as $text) {
            yield $text => ["{$backslash}u0062", $text];
        }
    }

    #[DataProvider('noEscapes')]
    public function testWhatReadsAsNoEscapeIsTheTextAsItIs(string $escape, string $text): void
    {
        self::assertTrue(new Gate(Secret::of("b{$text}"))->finds($escape . $text));
    }

    public function testAnEscapeOfNoDigitsIsTheFirstCharacter(): void
    {
        self::assertTrue(new Gate(Secret::of("\0x"))->finds('&#x;x'));
        self::assertTrue(new Gate(Secret::of("a\tb\nc\rd/"))->finds(str_replace('|', \chr(92), 'a|tb|nc|rd|/')));
    }

    /** The extension's secrets are text. Bytes that are none are still a secret to look for. */
    public function testASecretThatIsNotTextIsLookedForAllTheSame(): void
    {
        $gate = new Gate(Secret::of("\xFF\xFEkey"), Secret::of('hunter2'));
        self::assertTrue($gate->finds("a \xFF\xFEkey b"));
        self::assertTrue($gate->finds(base64_encode("\xFF\xFEkey")));
        self::assertTrue($gate->finds('hunter2'));
        self::assertFalse($gate->finds('an ordinary line'));
        self::assertSame(['secrets' => 2], $gate->__debugInfo());
    }

    private static function gate(): Gate
    {
        return new Gate(Secret::named('PASSWORD', self::SECRET), Secret::of(' '));
    }
}
