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

    public function testTheLinesOfABodyAreReadBackOnceForEachLine(): void
    {
        require_once __DIR__ . '/counting.php';
        $redactor = new Redactor();
        $work = static function (int $length) use ($redactor): int {
            $text = str_repeat(str_repeat('QUJD', 16) . "\n", 2) . str_repeat('a ', $length);

            return Work::of(static function () use ($redactor, $text): void {
                $stream = $redactor->stream();
                foreach (str_split($text) as $byte) {
                    $stream->push($byte);
                }
                $stream->finish();
            });
        };
        self::assertLessThan(5 * $work(2_000) / 2, $work(4_000));
    }

    /**
     * What a stream's first reading wrote is read again, where a private key can be found, only
     * as far as a reading finds something or holds something: a text with nothing in it is read
     * again once, and not as often as a text can be. A stream looks along it twice as often as
     * a whole text is read, or a little more, and each reading again would be one time more.
     */
    public function testWhatNothingIsFoundInIsReadAgainOnceInAStream(): void
    {
        require_once __DIR__ . '/counting.php';
        $redactor = new Redactor();
        $text = str_repeat("a plain line\n", 200);
        $whole = Work::of(static fn(): string => $redactor->text($text));
        $streamed = Work::of(static function () use ($redactor, $text): void {
            $stream = $redactor->stream();
            foreach (str_split($text, 13) as $piece) {
                $stream->push($piece);
            }
            $stream->finish();
        });
        // Nothing is counted where the extension redacts.
        self::assertLessThan(4 * $whole + 1, $streamed);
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
