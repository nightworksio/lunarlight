<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use Lunarlight\Redact\Redactor;
use PHPUnit\Framework\Attributes\RunTestsInSeparateProcesses;
use PHPUnit\Framework\TestCase;

/**
 * What keeps a text from being read more often than it has to be, which no answer shows.
 * Bytes are counted as `counting.php` counts them, in a process of its own, as in
 * {@see WorkTest}. These are few and quick, so that a change to the engine is held to them.
 */
#[RunTestsInSeparateProcesses]
final class LinearTest extends TestCase
{
    public function testATextWithNothingToRemoveIsReadOnce(): void
    {
        require_once __DIR__ . '/counting.php';
        $redactor = new Redactor(shapes: []);
        $text = str_repeat('hello world ', 100);
        // One reading looks at each byte a few times. Each reading more is as many again.
        self::assertLessThan(8 * \strlen($text), Work::of(static fn(): string => $redactor->text($text)));
    }

    public function testWhetherALineHasACommandInItIsAskedOnce(): void
    {
        require_once __DIR__ . '/counting.php';
        $redactor = new Redactor(shapes: []);
        foreach (['-p ', 'mysql -pabc ', 'x -u a:b '] as $part) {
            $work = static function (int $times) use ($redactor, $part): int {
                $text = str_repeat($part, $times);

                return Work::of(static fn(): string => $redactor->text($text));
            };
            self::assertLessThan(5 * $work(200) / 2, $work(400), $part);
        }
    }
}
