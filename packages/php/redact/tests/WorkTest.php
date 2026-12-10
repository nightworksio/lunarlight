<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Shape;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\Attributes\CoversNothing;
use PHPUnit\Framework\Attributes\RunTestsInSeparateProcesses;
use PHPUnit\Framework\TestCase;

/**
 * A line is untrusted input, so no line may be read once for every place in it where a rule
 * could start. Bytes are counted and not seconds, which a busy machine makes longer.
 *
 * `counting.php` puts counting functions in the place of those that look along a text, which
 * has to happen before the engine first calls one. So this has a process of its own.
 */
#[CoversNothing]
#[RunTestsInSeparateProcesses]
final class WorkTest extends TestCase
{
    public function testTwiceTheTextIsTwiceTheWork(): void
    {
        require_once __DIR__ . '/counting.php';
        $redactor = new Redactor(shapes: []);
        $work = static function (string $part, int $length) use ($redactor): int {
            $text = str_repeat($part, intdiv($length, \strlen($part)) + 1);

            return Work::of(static fn(): string => $redactor->text($text));
        };
        self::assertGreaterThan(1_000, $work('a=', 1_000), 'the work is counted');
        foreach (self::pairs() as $part) {
            $once = $work($part, 1_000);
            $twice = $work($part, 2_000);
            self::assertLessThan($once * 5 / 2, $twice, $part);
            self::assertLessThan(2_000 * 200, $twice, $part);
        }
    }

    /**
     * What PCRE does cannot be counted from here, so this measures the time of the process
     * and not of the clock, and asks for a hundred times more than it needs: reading this
     * much once for every place in it takes far longer still.
     */
    public function testNoShapeReadsATextAgainFromEveryPlaceInIt(): void
    {
        $shapes = Shape::standard();
        $hostile = [
            'code=', 'sig=a', 'eyJ', 'eyJaaaaaaaaaaaaa.', 'AKIA', '://a:', '://', 'authorization:', 'Bearer ',
            'machine a login ', '-----BEGIN PRIV' . 'ATE KEY', '-----BEGIN PRIV' . 'ATE KEY\n', 'aB', 'ya29.',
            'sk-', ' sk-proj-', 'sk-ant-ab01-', 'SG.', 'SG.aaaaaaaaaaaaaaaaaaaa.', 'cfoat_', 'NL91 ', 'NL91 ABNA ',
            'NL91ABNA', ' 1', ' 1.', '%201',
        ];
        foreach ($hostile as $part) {
            $text = str_repeat($part, intdiv(1_000_000, \strlen($part)));
            $before = self::seconds();
            foreach ($shapes as $shape) {
                $shape->found($text);
            }
            self::assertLessThan(10, self::seconds() - $before, $part);
        }
    }

    /** How long this process has worked. */
    private static function seconds(): int
    {
        $seconds = getrusage()['ru_utime.tv_sec'] ?? null;
        self::assertIsInt($seconds);

        return $seconds;
    }

    /**
     * What a rule may start at, stop at or look past, alone and in pairs: what the Rust
     * crate's own tests slow a rule down with.
     *
     * @return iterable<string>
     */
    private static function pairs(): iterable
    {
        $parts = Tables::of('redact')['PARTS'] ?? null;
        self::assertIsArray($parts);
        self::assertContainsOnlyString($parts);
        $parts = array_map(static fn(string $part): string => str_replace('<>', '', $part), $parts);
        self::assertCount(60, $parts);
        foreach (['', ...$parts] as $first) {
            foreach ($parts as $second) {
                yield $first . $second;
            }
        }
    }
}
