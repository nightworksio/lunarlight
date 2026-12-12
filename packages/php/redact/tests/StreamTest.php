<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use Lunarlight\Redact\Internal\Held;
use Lunarlight\Redact\Internal\KeyLines;
use Lunarlight\Redact\Keys;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Report;
use Lunarlight\Redact\Shape;
use Lunarlight\Redact\Stream;
use PHPUnit\Framework\TestCase;
use Random\Engine\Mt19937;
use Random\Randomizer;
use ReflectionProperty;
use SensitiveParameterValue;
use ValueError;

final class StreamTest extends TestCase
{
    private const string BEGIN = '-----BEGIN RSA PRIV' . 'ATE KEY-----';
    private const string END = '-----END RSA PRIV' . 'ATE KEY-----';

    public function testWithKnownValuesAloneOnlyTheirLengthIsHeldBack(): void
    {
        $stream = new Redactor('[X]', Keys::none(), [], ['abcd'])->stream();
        self::assertSame('01', $stream->push('0123456ab'));
        self::assertSame('23', $stream->push('cd'));
        // The marker is written when the value's start is let go of, and once.
        self::assertSame('456[X]', $stream->push('01234'));
        self::assertSame('01234', $stream->finish());
        self::assertSame('', $stream->push('0123456'));
        self::assertSame('0', $stream->push('7'));
    }

    public function testWithShapesOrKeysALineIsHeldUntilItEnds(): void
    {
        foreach ([
            new Redactor(),
            new Redactor(keys: Keys::none()),
            new Redactor(shapes: [], known: ['a value that is long and in one line']),
        ] as $redactor) {
            $stream = $redactor->stream();
            self::assertSame("one\n", $stream->push("one\ntwo"));
            self::assertSame('', $stream->push(' three'));
            self::assertSame("two three\n", $stream->push("\n"));
            self::assertSame("\n", $stream->push("\n"));
            self::assertSame('', $stream->finish());
        }
    }

    public function testTheLinesAValueMayLieAcrossAreHeldToo(): void
    {
        $stream = new Redactor('[X]', known: ["a\nb"])->stream();
        self::assertSame("one\n", $stream->push("one\ntwo\n12345"));
        self::assertSame("two\n", $stream->push('6'));
    }

    public function testALineTooLongToReadWholeBecomesOneMarkerHoweverItIsCut(): void
    {
        $redactor = new Redactor('[X]', known: ["ab\ncd"]);
        // A known value may start within such a line, and end after it.
        foreach ([
            ['12345678', '12345678', 0],
            ['123456789', '[X]', 1],
            ["ok\n123456789\nok", "ok\n[X]\nok", 1],
            ["123456789ab\ncd ok\n", "[X] ok\n", 1],
            ["123456789012345678901234567890\n\n1", "[X]\n\n1", 1],
            ["ab\ncd56789012345\nok", "[X]\nok", 1],
            ["123456789\n123456789", "[X]\n[X]", 2],
            ["[X]456789\nok", "[X]\nok", 1],
        ] as [$text, $expected, $reported]) {
            for ($size = 1; $size <= \strlen($text); ++$size) {
                [$out, $report] = self::streamed($redactor->stream(8), $text, $size);
                self::assertSame($expected, $out, "{$text} in pieces of {$size}");
                self::assertSame($reported, array_sum($report), "{$text} in pieces of {$size}");
            }
        }
    }

    public function testLittleOfALineThatIsTooLongIsHeld(): void
    {
        // What the stream holds is PHP's memory, which is the memory asked about.
        $stream = new Redactor(known: ["ab\ncd"])->stream();
        self::assertSame('', $stream->push(str_repeat('x', 64 * 1024)));
        self::assertSame('[REDACTED]', $stream->push('x'));
        self::assertSame(['overlong' => 1], $stream->report->toArray());

        // A line of a mebibyte stands well clear of what the process takes meanwhile, as a
        // pattern compiled for the first time or a table that grows, which can be kilobytes.
        $mebibyte = 1024 * 1024;
        $stream = new Redactor(known: ["ab\ncd"])->stream($mebibyte);
        self::assertSame('', $stream->push(str_repeat('x', $mebibyte)));
        $held = memory_get_usage();
        self::assertSame('[REDACTED]', $stream->push('x'));
        self::assertGreaterThan($mebibyte - 64 * 1024, $held - memory_get_usage());
    }

    public function testALineHasNoLengthBelowZero(): void
    {
        $redactor = new Redactor('[X]');
        $none = $redactor->stream(0);
        self::assertSame("[X]\n\n[X]", $none->push("a\n\nb") . $none->finish(), 'none is the fewest');
        foreach ([-1, PHP_INT_MIN] as $longest) {
            try {
                $redactor->stream($longest);
                self::fail("{$longest} bytes is a length");
            } catch (ValueError $refused) {
                self::assertSame(
                    "a stream reads lines of 0 bytes or more whole, and {$longest} is fewer",
                    $refused->getMessage(),
                );
            }
        }
    }

    public function testAStreamThatFinishedCanBeginAgain(): void
    {
        $stream = new Redactor()->stream(3);
        self::assertSame('[REDACTED]', $stream->push('12345'));
        self::assertSame('', $stream->finish());
        self::assertSame("123\n", $stream->push("123\n"));

        $stream = new Redactor()->stream();
        self::assertSame('[REDACTED]', $stream->push(self::BEGIN . "\n"));
        self::assertSame('', $stream->finish());
        self::assertSame("another\n", $stream->push("another\n"));

        // A key that only a reading after the first found is not open in the next text.
        $stream = new Redactor(known: ['abab'])->stream();
        self::assertSame('[REDACTED][REDACTED]', $stream->push('ababMIIEvQIB' . "ADANBgkqhki\n"));
        self::assertSame('', $stream->finish());
        self::assertSame("EvQ\n", $stream->push("EvQ\n"));
    }

    public function testNothingOfAPrivateKeyIsHeldHoweverLongItIs(): void
    {
        $stream = new Redactor()->stream();
        self::assertSame("a\n[REDACTED]", $stream->push("a\n" . self::BEGIN . "\n"));
        for ($line = 0; $line < 1_000; ++$line) {
            self::assertSame('', $stream->push("QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVo=\n"));
        }
        self::assertSame("the log goes on\n", $stream->push("the log goes on\n"));
        self::assertCount(1, $stream->report);
    }

    public function testTheLinesOfABodyAreHeldUntilOneThatIsNot(): void
    {
        $full = str_repeat('QUJD', 16) . "\n";
        $stream = new Redactor()->stream();
        self::assertSame("a b\n", $stream->push("a b\n"));
        for ($line = 0; $line < KeyLines::RUN; ++$line) {
            self::assertSame('', $stream->push($full));
        }
        self::assertSame($full, $stream->push($full));
        // Any line that ends in a word may be the short last line of a body.
        self::assertSame($full, $stream->push("the log goes on\n"));
        self::assertSame(
            str_repeat($full, KeyLines::RUN - 1) . "the log goes on\nand on.\n",
            $stream->push("and on.\n"),
        );
        $stream = new Redactor()->stream();
        self::assertSame('', $stream->push($full));
        self::assertSame("[REDACTED]\n", $stream->push('-----END PRIV' . "ATE KEY-----\n"));
    }

    public function testTheLinesOfAKeyThatBeganAreNotHeldAsABody(): void
    {
        $full = str_repeat('QUJD', 16) . "\n";
        $begin = '-----BEGIN PRIV' . "ATE KEY-----\n";
        $stream = new Redactor()->stream();
        self::assertSame('[REDACTED]', $stream->push($begin));
        for ($line = 0; $line < 3; ++$line) {
            self::assertSame('', $stream->push($full));
            self::assertSame('', self::held($stream));
        }
        $stream = new Redactor()->stream();
        self::assertSame('[REDACTED]', $stream->push($begin . $full . $full));
        self::assertSame('', $stream->push($full));
        self::assertSame('', self::held($stream));
    }

    /** The line is too long to hold, and what is after it is the key. */
    public function testAPrivateKeyThatBeginsInALineTooLongIsFollowedWhereverItIsCut(): void
    {
        [$begin, $end] = [self::BEGIN, self::END];
        $body = str_repeat('QUJD', 16);
        $before = str_repeat('x ', 60);
        $after = str_repeat('y ', 60);
        foreach ([
            "a\n{$before}{$begin}\n{$body}\nQUI=\n{$end}\nb c" => "a\n[REDACTED]\nb c",
            "{$before}{$begin}{$after}\r\n{$body}\r\n{$end}\r\nb c" => "[REDACTED]\r\nb c",
            "{$before}{$begin}\n1 w {$body}\n1 w QUI=\n1 w {$end}\nb c" => "[REDACTED]\nb c",
            "{$before}{$begin} [REDACTED] {$after}\n{$body}\nb c" => '[REDACTED]b c',
            "{$before}{$begin}{$body}{$end}{$after}\nword\n" => "[REDACTED]\nword\n",
        ] as $text => $expected) {
            foreach ([1, 2, 3, 7, 20, 64, 79, 150, 1_000] as $size) {
                [$out, $report] = self::streamed(new Redactor()->stream(100), $text, $size);
                self::assertSame($expected, $out, "in pieces of {$size}");
                self::assertSame(1, array_sum($report), "in pieces of {$size}");
            }
        }
    }

    /** What is in a line too long to read is not known, so it is no line of a body to run back over. */
    public function testAnEndRunsBackOverNoLineTooLongToRead(): void
    {
        $body = str_repeat('QUJD', 16);
        $text = "{$body}\n" . str_repeat('QUJD', 30) . "\n" . self::END . "\nb\n";
        self::assertSame("[REDACTED]\nb\n", new Redactor()->text($text));
        foreach ([1, 7, 64, 99, 1_000] as $size) {
            [$out, $report] = self::streamed(new Redactor()->stream(100), $text, $size);
            self::assertSame("{$body}\n[REDACTED]\n" . self::END . "\nb\n", $out, "in pieces of {$size}");
            self::assertSame(1, array_sum($report), "in pieces of {$size}");
        }
    }

    public function testWithoutTheShapeNoPrivateKeyIsFollowed(): void
    {
        $text = '12345678 ' . self::BEGIN . "\nQUJD\n";
        self::assertSame("[REDACTED]\nQUJD\n", self::streamed(new Redactor(shapes: [])->stream(8), $text, 99)[0]);
    }

    /** Short texts over a small alphabet, where every value, marker and shape meets every other
     * in every way there is. */
    public function testAnyTextIsRedactedTheSameWholeTwiceAndInPieces(): void
    {
        $values = ['ab', 'bca', "a\nb", 'X', ']a', 'b[', "c\n\nc", 'aaa'];
        $shapes = [new Shape('run', '#([a-c]+)'), new Shape('end', 'c$'), new Shape('pair', 'b\[?b')];
        $random = new Randomizer(new Mt19937(1));
        for ($round = 0; $round < 150; ++$round) {
            $known = $random->shuffleArray($values);
            $redactor = new Redactor(
                '[X]',
                Keys::none(),
                \array_slice($shapes, 0, $random->getInt(0, 3)),
                \array_slice($known, 0, $random->getInt(0, 3)),
            );
            self::assertTheSame($redactor, ['a', 'b', 'c', '#', '[X]', '[', 'X', ']', "\n", "\r", 'ab'], $random, 20);
        }
    }

    /** Pieces of real text, put together in ways nobody writes it. */
    public function testKeysAndPrivateKeysAreRedactedTheSameWholeTwiceAndInPieces(): void
    {
        $parts = [
            self::BEGIN, self::END, 'QUJDRA==', 'log |', "\n", "\n", "\r\n", '\n', ' ', ' ', '[REDACTED]',
            'hunter2', 'password', 'api_key', '"token"', '=', ': ', ':', '"', '\"', '&', ';', '{', ']',
            "one\ntwo", 'Version: 1', 'Authorization: ', 'Token', 'a="b', 'dek', '<token>', '</token>',
            ' --password ', 'curl -u a:b', "secret: |\n  ", "\n    ",
        ];
        self::assertTheSame(new Redactor(known: ["one\ntwo", 'QUJD']), $parts, new Randomizer(new Mt19937(2)), 1_000);
    }

    /** @param list<string> $parts */
    private static function assertTheSame(Redactor $redactor, array $parts, Randomizer $random, int $times): void
    {
        for (; $times > 0; --$times) {
            $text = '';
            for ($length = $random->getInt(0, 15); $length > 0; --$length) {
                $text .= $parts[$random->getInt(0, \count($parts) - 1)];
            }
            $report = new Report();
            $once = $redactor->text($text, $report);
            self::assertSame($once, $redactor->text($once), $text);

            $size = $random->getInt(1, 9);
            self::assertSame([$once, $report->toArray()], self::streamed($redactor->stream(), $text, $size), $text);
            self::assertSame(
                self::streamed($redactor->stream(40), $text, 999),
                self::streamed($redactor->stream(40), $text, $size),
                $text,
            );
        }
    }

    public function testAStreamCountsEachRuleOnce(): void
    {
        $stream = new Redactor('[X]', known: ['hunter2'])->stream();
        self::assertSame("a [X]\n", $stream->push("a hunter2\n"));
        self::assertSame(['known' => 1], $stream->report->toArray());
        self::assertSame("nothing\n", $stream->push("nothing\n"));
        self::assertSame(['known' => 1], $stream->report->toArray());
        self::assertSame("[X] password=[X]\n", $stream->push("hunter2 password=b\n"));
        self::assertSame('', $stream->finish());
        self::assertSame(['key:password' => 1, 'known' => 2], $stream->report->toArray());
        self::assertSame('[X]', $stream->push('hunter2') . $stream->finish());
        self::assertSame(['key:password' => 1, 'known' => 3], $stream->report->toArray());
    }

    /** @return array{string, array<string, int>} */
    private static function streamed(Stream $stream, string $text, int $size): array
    {
        $out = implode('', array_map($stream->push(...), str_split($text, max(1, $size)))) . $stream->finish();

        return [$out, $stream->report->toArray()];
    }

    /** What a stream holds, which nothing else shows. */
    private static function held(Stream $stream): string
    {
        $held = new ReflectionProperty(Stream::class, 'held')->getValue($stream);
        \assert($held instanceof SensitiveParameterValue);
        $held = $held->getValue();
        \assert($held instanceof Held);

        return $held->text;
    }
}
