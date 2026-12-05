<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use Lunarlight\Redact\Internal\KeyLines;
use PHPUnit\Framework\Attributes\RunInSeparateProcess;
use PHPUnit\Framework\TestCase;

final class KeyLinesTest extends TestCase
{
    private const string BEGIN = '-----BEGIN PRIV' . 'ATE KEY-----';
    private const string END = '-----END PRIV' . 'ATE KEY-----';
    private const string OUTSIDE = 'outside';

    public function testALineOfAKeyIsOneWordOfItsBody(): void
    {
        $lines = ['QUJD+/==', '    QUJD', '', " \t", "'QUJD\\n',", 'Proc-Type: 4,ENCRYPTED', 'web | Version: 1'];
        foreach ($lines as $line) {
            self::assertSame(0, self::read($line, 0), $line);
        }
        foreach (['two words', 'ended.', 'Conversion: 1', '-----BEGIN X-----'] as $line) {
            self::assertSame(self::OUTSIDE, self::read($line, 0), $line);
        }
    }

    public function testALogPutsTheSameWordsBeforeEachLine(): void
    {
        foreach (['12:00 web QUJD', '12:00 web', 'QUJD'] as $line) {
            self::assertSame(2, self::read($line, 2), $line);
        }
        foreach ([['12:00 web the key', 2], ['12:00 web ended.', 2], ['ended.', 1]] as [$line, $before]) {
            self::assertSame(self::OUTSIDE, self::read($line, $before), $line);
        }
    }

    public function testAKeyEndsWhereItSays(): void
    {
        self::assertSame([27, null], new KeyLines()->read('x ' . self::END . ' y', 0));
        self::assertSame(self::OUTSIDE, self::read('-----END CERTIFICATE-----', 0));
    }

    public function testAKeyIsOpenWhereItsLineEndsBeforeItDoes(): void
    {
        [$begin, $end] = [self::BEGIN, self::END];
        $pgp = str_replace('KEY', 'KEY BLOCK', $begin);
        foreach ([
            ["12:00 web {$begin}", [[10, 37]], 2],
            ["12:00 web {$begin} x", [[10, 38]], null],
            ["{$begin}QUJD{$end} x", [[0, 56]], null],
            ["{$end}{$begin}QUJD{$begin}{$end}{$begin}", [[25, 108], [108, 135]], 9],
            ["{$begin}{$begin}", [[0, 27], [27, 54]], 3],
            ["{$pgp}", [[0, 33]], 0],
            [$end, [], null],
        ] as [$line, $found, $open]) {
            self::assertSame([$found, $open], new KeyLines()->found($line), $line);
        }
    }

    public function testALineOfAKeyTellsWhatStandsBeforeTheOthers(): void
    {
        $body = str_repeat('QUJD', 16);
        foreach ([
            "12:00 web {$body}" => 2,
            $body => 0,
            str_repeat('A', 40) => 0,
            str_repeat('A', 39) => KeyLines::UNTOLD,
            '12:00 web Proc-Type: 4,ENCRYPTED' => 2,
            'QUJD' => KeyLines::UNTOLD,
            '' => KeyLines::UNTOLD,
            '12:00 web QUJD' => self::OUTSIDE,
        ] as $line => $learned) {
            self::assertSame($learned, self::read($line, KeyLines::UNTOLD), $line);
        }
    }

    public function testALineThatIsNotReadSaysWhichEdgeWasLast(): void
    {
        [$begin, $end] = [self::BEGIN, self::END];
        foreach ([
            ["x {$begin} y", null, KeyLines::UNTOLD],
            ["{$begin}{$end}", 3, null],
            ["{$end}{$begin}", 3, KeyLines::UNTOLD],
            ['-----BEGIN CERTIFICATE-----', null, null],
            ['xyz', 3, 3],
        ] as [$text, $open, $after]) {
            self::assertSame($after, new KeyLines()->passed($text, $open), $text);
        }
    }

    /**
     * What cannot be read is taken for a key, which removes it. A pattern that was compiled
     * before would not take the limit, so this has a process of its own.
     */
    #[RunInSeparateProcess]
    public function testALineThatPcreGivesUpOnIsWithinAKey(): void
    {
        ini_set('pcre.jit', '0');
        $limit = ini_set('pcre.backtrack_limit', '1');
        $lines = new KeyLines();
        $answers = [
            $lines->found('-----BEGIN NOTHING BUT Y'),
            $lines->passed('-----BEGIN NOTHING BUT Y', null),
            $lines->read('no key', 0),
        ];
        ini_set('pcre.backtrack_limit', (string) $limit);

        self::assertSame([[[[0, 24]], 0], KeyLines::UNTOLD, [null, 0]], $answers);
    }

    private static function read(string $line, int $open): int|string
    {
        [$end, $open] = new KeyLines()->read($line, $open);
        self::assertNull($end);

        return $open ?? self::OUTSIDE;
    }
}
