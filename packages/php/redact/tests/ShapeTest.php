<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use Lunarlight\Redact\Internal\Extension;
use Lunarlight\Redact\Internal\Pattern;
use Lunarlight\Redact\InvalidRule;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Report;
use Lunarlight\Redact\Shape;
use PHPUnit\Framework\TestCase;

final class ShapeTest extends TestCase
{
    public function testTheFirstGroupIsWhatIsRemoved(): void
    {
        self::assertSame('pin', new Shape('pin', 'pin=([0-9]+)')->name);
        self::assertSame(['12', '345'], self::found(self::own('pin', 'pin=([0-9]+)'), 'pin=12 pin= pin=345'));
        self::assertSame(['pin=12'], self::found(self::own('pin', 'pin=[0-9]+'), 'a pin=12'));
        self::assertSame(['secret', '1'], self::found(self::own('pin', 'pin=([0-9]+)|secret'), 'a secret pin=1'));
    }

    public function testNothingIsNotSomethingToRemove(): void
    {
        self::assertSame(['xx'], self::found(self::own('none', 'x*'), 'abxxc'));
        self::assertSame([], self::found(self::own('none', '|x'), 'abxxc'));
        self::assertSame(['a', 'a', 'c'], self::found(self::own('none', 'a|c|'), 'aabc'));
    }

    public function testAPatternIsReadOverBytesAndItsEndIsTheEnd(): void
    {
        self::assertSame(["\xC3"], self::found(self::own('byte', '[^a-z]'), "a\xC3"));
        self::assertSame([], self::found(self::own('end', 'a$'), "a\n"));
    }

    public function testAProofDecidesByWhatWouldBeRemoved(): void
    {
        self::assertSame(['id a1'], self::found(self::own('id', 'id [0-9a-z]+', '[0-9]'), 'id card id a1 id'));
    }

    public function testAPatternThatCannotBeReadIsRefusedByName(): void
    {
        foreach ([['(', null], ['a', '['], ['a', '(?i)a']] as [$pattern, $proof]) {
            try {
                new Shape('ours', $pattern, $proof);
                self::fail("{$pattern} can be read");
            } catch (InvalidRule $refused) {
                self::assertSame('pattern', $refused->kind);
                self::assertStringStartsWith('the pattern of the shape ours cannot be read: ', $refused->getMessage());
            }
        }
    }

    /** What the reader takes, PCRE compiles; where it would not, PCRE's reason is the answer. */
    public function testAPatternPcreCannotCompileIsRefusedWithItsReason(): void
    {
        try {
            new Pattern('ours', '(');
            self::fail('( can be compiled');
        } catch (InvalidRule $refused) {
            self::assertSame('pattern', $refused->kind);
            self::assertStringStartsWith(
                'the pattern of the shape ours cannot be read: preg_match(): ',
                $refused->getMessage(),
            );
        }
    }

    /** PCRE answers the same for "nothing found" and "given up" to whoever does not look. */
    public function testALineThatPcreGivesUpOnIsRemoved(): void
    {
        $line = str_repeat('a', 5_000) . ' hunter2';
        $redactors = Extension::without(static fn(): array => [
            new Redactor(shapes: [new Shape('slow', '(?:(?:a+)+)+b(hunter)')]),
            new Redactor(shapes: [new Shape('slow', 'a+', '(?:(?:a+)+)+[bc]')]),
        ]);
        $answers = [];
        $jit = ini_set('pcre.jit', '0');
        $limit = ini_set('pcre.backtrack_limit', '1000');
        try {
            $report = new Report();
            foreach ($redactors as $redactor) {
                $answers[] = $redactor->text("before\n{$line}\nafter", $report);
            }
        } finally {
            ini_set('pcre.jit', (string) $jit);
            ini_set('pcre.backtrack_limit', (string) $limit);
        }
        self::assertSame(["before\n[REDACTED]\nafter", "before\n[REDACTED] hunter2\nafter"], $answers);
        self::assertSame(['shape:slow' => 2], $report->toArray());
    }

    /** A shape the package's own code reads, which is the code these tests are of. */
    private static function own(string $name, string $pattern, ?string $proof = null): Shape
    {
        return Extension::without(static fn(): Shape => new Shape($name, $pattern, $proof));
    }

    /** @return list<string> */
    private static function found(Shape $shape, string $line): array
    {
        return array_map(
            static fn(array $range): string => substr($line, $range[0], $range[1] - $range[0]),
            $shape->found($line),
        );
    }
}
