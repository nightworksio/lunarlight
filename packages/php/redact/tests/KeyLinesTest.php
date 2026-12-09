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

    public function testABodyBeginsWithNoLineBeforeItAsOnlyAPrivateKeyDoes(): void
    {
        $lines = new KeyLines();
        foreach ([
            'MIIEvQIB' . 'ADANBgkq',
            'MIIBVAIB' . 'ADANBgkq',
            'MIICXgIB' . 'ADCCAjcG',
            'MIIEowIB' . 'AAKCAQEA',
            'MIIBOgIB' . 'AAJBAL',
            'MIGHAgEA' . 'MBMGByqG',
            'MIHuAgEA' . 'MBAGByqG',
            'MC4CAQAw' . 'BQYDK2Vw',
            'MHcCAQEE' . 'IP9USn',
            'MIGkAgEB' . 'BDCkTI',
            'MIHcAgEB' . 'BEIBjH',
            'MF8CAQEE' . 'GMPMH6',
            'b3BlbnNz' . 'aC1rZXktdjEAAAAA',
        ] as $start) {
            self::assertSame([[[0, \strlen($start)]], 0], $lines->found($start), $start);
            $quoted = "key = \"{$start}\";";
            self::assertSame([[[7, 7 + \strlen($start)]], null], $lines->found($quoted), $quoted);
        }
        // Certificates, requests, public keys and keys that are sealed, and a start within a
        // word.
        foreach ([
            'MIIC+TCCAeGgAwIBAgIU',
            'MIIDrTCCA1oCAQAwDDEK',
            'MIIBIjANBgkqhkiG9w0B',
            'MCowBQYDK2VwAyEA',
            'MIIFNTBfBgkqhkiG9w0B',
            'xMIIEvQIBADANBgkq',
        ] as $other) {
            self::assertSame([[], null], $lines->found($other), $other);
        }
    }

    public function testABodyAfterABeginningIsOfTheKeyThatBegan(): void
    {
        [$begin, $end] = [self::BEGIN, self::END];
        $lines = new KeyLines();
        $line = "{$begin}MIIEvQIB" . 'ADANBgkq';
        self::assertSame([[0, \strlen($line)]], $lines->found($line)[0]);
        $line = "{$begin}MIIEvQIB" . "ADAN{$end} MIIEvQIB" . 'ADAN';
        self::assertSame([[0, 64], [65, 77]], $lines->found($line)[0]);
    }

    /**
     * A body the key before it goes on into is of that key, and what follows them is read on:
     * another key after them is a key of its own. A body that key stops short of is a key of
     * its own as well, and it is that key that goes on into the lines after it.
     */
    public function testABodyIsOfTheKeyThatGoesOnIntoItAndAKeyAfterThemIsAnother(): void
    {
        $lines = new KeyLines();
        $body = 'MIIEvQIB' . 'ADANBgkqhki';
        $line = self::BEGIN . $body . ' x ' . self::BEGIN . ' y';
        self::assertSame([[[0, 47], [49, 77]], null], $lines->found($line));
        self::assertSame([[[0, 20], [20, 39]], 1], $lines->found("{$body} {$body}"));
        self::assertSame([[[0, 19], [21, 40]], 1], $lines->found("{$body}``{$body}"));
    }

    /**
     * A header in a line is read before a word of the body, and its value goes on past up to four
     * dashes, the last of them before a backslash or at the end of the line as well, to a
     * backslash or to the end of the line, and stops at the five dashes an edge begins with.
     */
    public function testAHeaderGoesOnToABackslashOrToTheNextEdge(): void
    {
        $lines = new KeyLines();
        $begin = '-----BEGIN RSA PRIV' . 'ATE KEY-----';
        $values = [
            'Proc-Type: 4,ENCRYPTED\\nDEK-Info: AES-128-CBC,00FF\\nQUJD',
            'Comment: a--',
            'Comment: a----b',
            'Comment: a-\\nQUJD',
        ];
        foreach ($values as $value) {
            $line = "{$begin}\\n{$value}";
            self::assertSame([[[0, \strlen($line)]], 0], $lines->found($line), $value);
        }
        $next = "{$begin}\\nComment: a {$begin} b";
        $second = \strlen($next) - \strlen($begin) - 2;
        self::assertSame([[[0, $second], [$second, $second + \strlen($begin) + 1]], null], $lines->found($next));
    }

    public function testAnEndThatIsFirstInItsLineIsTold(): void
    {
        $lines = new KeyLines();
        self::assertSame([1, 26], $lines->firstEnd("'" . self::END . "';"));
        self::assertNull($lines->firstEnd(self::BEGIN . 'QUJD' . self::END));
        self::assertNull($lines->firstEnd('QUJD'));
    }

    public function testALineOfABodySaysWhereItsWordIs(): void
    {
        $lines = new KeyLines();
        self::assertSame([10, 14], $lines->body('12:00 web QUJD ', 2));
        self::assertSame([1, 5], $lines->body("\tQUJD", 2));
        self::assertNull($lines->body('12:00 QUJD', 2));
        self::assertNull($lines->body('ended.', 0));
        self::assertNull($lines->body('', 0));
        self::assertSame([17, 21], $lines->mayBeBody('any words at all QUJD'));
        self::assertNull($lines->mayBeBody('any words at all.'));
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
        // PHPUnit searches with PCRE too, in this process and after the test, so the limit goes
        // back however the test ends.
        try {
            $lines = new KeyLines();
            $answers = [
                $lines->found('-----BEGIN NOTHING BUT Y'),
                $lines->passed('-----BEGIN NOTHING BUT Y', null),
                $lines->read('no key', 0),
            ];
        } finally {
            ini_set('pcre.backtrack_limit', (string) $limit);
        }

        self::assertSame([[[[0, 24]], 0], KeyLines::UNTOLD, [null, 0]], $answers);
    }

    private static function read(string $line, int $open): int|string
    {
        [$end, $open] = new KeyLines()->read($line, $open);
        self::assertNull($end);

        return $open ?? self::OUTSIDE;
    }
}
