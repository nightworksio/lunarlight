<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use ArrayObject;
use DateTimeImmutable;
use Exception;
use JsonSerializable;
use Lunarlight\Redact\Internal\KeyLines;
use Lunarlight\Redact\InvalidRule;
use Lunarlight\Redact\Keys;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Report;
use Lunarlight\Redact\Shape;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use stdClass;

final class RedactorTest extends TestCase
{
    public function testEverythingThatShipsIsOnUnlessItIsReplaced(): void
    {
        $text = 'Authorization: Bearer ab' . 'c, db://u:p@h';
        self::assertSame('Authorization: [REDACTED] db://[REDACTED]@h', new Redactor()->text($text));

        $only = new Redactor('<gone>', Keys::none()->named('pin'), [new Shape('ours', 'db')], ['Bearer']);
        self::assertSame('Authorization: <gone> abc, <gone>://u:p@h', $only->text($text));
        self::assertSame(['pin' => '<gone>', 'token' => 2], $only->value(['pin' => 1, 'token' => 2]));
        self::assertSame(['original_filename' => '[REDACTED]'], new Redactor()->value(['original_filename' => 'x']));
    }

    public function testASecretIsKnownByItsOwnNameAndOneNameMayHaveSeveralValues(): void
    {
        $redactor = new Redactor(known: [
            'x' => Secret::named('KEY', 'first-line'),
            Secret::named('KEY', 'second-line'),
            Secret::of('unnamed-one'),
            Secret::named('7', 'numbered-one'),
            'DB' => 'database-password',
        ]);
        $report = new Report();
        self::assertSame(
            '[REDACTED] [REDACTED] [REDACTED] [REDACTED] [REDACTED]',
            $redactor->text('first-line second-line unnamed-one numbered-one database-password', $report),
        );
        self::assertSame(
            ['known' => 1, 'known:7' => 1, 'known:DB' => 1, 'known:KEY' => 2],
            (array) $report->jsonSerialize(),
        );
        $one = new Report();
        new Redactor(known: [Secret::named('7', 'numbered-one')])->text('numbered-one', $one);
        self::assertSame(['known:7' => 1], (array) $one->jsonSerialize());
    }

    /** A name that is a number is a name, beside values of none, whichever comes first. */
    public function testANameThatIsANumberIsNoPlaceInAList(): void
    {
        $redactor = new Redactor(known: [
            Secret::of('unnamed-one'),
            Secret::named('0', 'zero-one'),
            Secret::of('unnamed-two'),
            Secret::named('0', 'zero-two'),
            Secret::named('1', 'one-one'),
        ]);
        $report = new Report();
        self::assertSame(
            '[REDACTED] [REDACTED] [REDACTED] [REDACTED] [REDACTED]',
            $redactor->text('unnamed-one zero-one unnamed-two zero-two one-one', $report),
        );
        self::assertSame(['known' => 2, 'known:0' => 2, 'known:1' => 1], $report->toArray());
    }

    /**
     * Where two values start at the same place, the one given first names what is removed,
     * also where the values of its name are apart.
     */
    public function testTheValueGivenFirstNamesWhatIsRemoved(): void
    {
        foreach ([[Secret::of('key')], [Secret::named('b', 'key')]] as [$between]) {
            $redactor = new Redactor(known: [Secret::named('a', 'other'), $between, Secret::named('a', 'key-two')]);
            $report = new Report();
            self::assertSame('[REDACTED]', $redactor->text('key-two', $report));
            self::assertSame([$between->name === null ? 'known' : 'known:b' => 1], $report->toArray());
        }
        $together = new Redactor(
            known: [Secret::named('a', 'other'), Secret::named('a', 'key-two'), Secret::named('b', 'key')],
        );
        $report = new Report();
        self::assertSame('[REDACTED]', $together->text('key-two', $report));
        self::assertSame(['known:a' => 1], $report->toArray());
    }

    public function testWhatIsUnderAKeyGoesWhole(): void
    {
        self::assertSame(
            [
                'headers' => [['Authorization' => '[REDACTED]', 'Accept' => 'text/html']],
                'password' => '[REDACTED]',
                'token' => '[REDACTED]',
                'count' => 42,
                'done' => true,
                'part' => 0.5,
                'none' => null,
                7 => 'seven',
            ],
            new Redactor()->value([
                'headers' => [['Authorization' => ['one', 'two'], 'Accept' => 'text/html']],
                'password' => null,
                'token' => ['nested' => 1],
                'count' => 42,
                'done' => true,
                'part' => 0.5,
                'none' => null,
                7 => 'seven',
            ]),
        );
    }

    public function testAWordThatMeansSomethingElseIsLeft(): void
    {
        $left = [
            'PWD' => '/usr/lib', 'pass' => 12, 'first_pass' => true, 'second_pass' => null, 'third_pass' => 0.5,
            'a_pass' => ' 12/12 ', 'b_pass' => '98%', 'c_pass' => str_repeat('1', 100_000) . '.5ms',
        ];
        self::assertSame($left, new Redactor()->value($left));
        foreach ([['pass' => ['12']], ['db_pass' => 12], ['pass' => '12 a'], ['pwd' => '/aB3dE6gH9'],
            ['pass' => str_repeat('1', 100_000) . 'x']] as $gone) {
            self::assertSame(['[REDACTED]'], array_values((array) new Redactor()->value($gone)));
        }
    }

    public function testAFieldNamedByACredentialIsRenamed(): void
    {
        $redactor = new Redactor(known: ['hunter2', 'one1', 'two2', '12345678']);
        self::assertSame(
            ['by [REDACTED]' => ['a' => '[REDACTED]'], 'x' => 1],
            $redactor->value(['by hunter2' => ['a' => 'hunter2'], 'x' => 1]),
        );
        // Whose value is whose cannot be said.
        self::assertSame(
            ['[REDACTED]' => '[REDACTED]', 'three' => 3],
            $redactor->value(['one1' => 1, 'two2' => 2, 'three' => 3]),
        );
        self::assertSame(['[REDACTED]' => 1], $redactor->value([12345678 => 1]));
        $marked = new Redactor('password', known: ['hunter2']);
        self::assertSame(['password' => 'password'], $marked->value(['hunter2' => 1]));
    }

    public function testAnObjectIsWhatJsonWritesOfIt(): void
    {
        $redactor = new Redactor();
        $object = new class implements JsonSerializable {
            public function jsonSerialize(): mixed
            {
                return ['token' => 1, 'empty' => new stdClass(), 'part' => 1.0, 'bytes' => "\xFF"];
            }
        };
        self::assertEquals(
            (object) ['token' => '[REDACTED]', 'empty' => new stdClass(), 'part' => 1.0, 'bytes' => "\u{FFFD}"],
            $redactor->value($object),
        );
        self::assertSame('a [REDACTED]', new Redactor(known: ['b'])->value(new class implements JsonSerializable {
            public function jsonSerialize(): string
            {
                return 'a b';
            }
        }));
        $object = new ArrayObject(['password' => 'x']);
        self::assertEquals((object) ['password' => '[REDACTED]'], $redactor->value($object));
        self::assertSame(7, $redactor->value(new class implements JsonSerializable {
            public function jsonSerialize(): int
            {
                return 7;
            }
        }));
        $date = new DateTimeImmutable();
        self::assertSame([$date, Suit::Hearts], $redactor->value([$date, Suit::Hearts]));
    }

    public function testWhatCannotBeReadIsRemoved(): void
    {
        $redactor = new Redactor();
        $report = new Report();
        $cycle = new stdClass();
        $cycle->self = $cycle;
        $broken = new class implements JsonSerializable {
            public function jsonSerialize(): never
            {
                throw new RuntimeException('no');
            }
        };
        self::assertSame(
            ['[REDACTED]', '[REDACTED]', '[REDACTED]'],
            $redactor->value([$cycle, $broken, STDERR], $report),
        );
        self::assertSame(['overlong' => 3], $report->toArray());
    }

    public function testAValueIsReadSoDeepAndNoDeeper(): void
    {
        $nested = static function (mixed $value, int $depth): mixed {
            for (; $depth > 0; --$depth) {
                $value = [$value];
            }

            return $value;
        };
        $redactor = new Redactor();
        self::assertSame($nested([], 255), $redactor->value($nested([], 255)));
        self::assertSame($nested('[REDACTED]', 256), $redactor->value($nested([], 256)));
        self::assertSame($nested('x', 256), $redactor->value($nested('x', 256)));
        $named = static fn(int $depth): array => ['a' => $nested([], $depth)];
        self::assertSame($named(254), $redactor->value($named(254)));
        self::assertSame(['a' => $nested('[REDACTED]', 255)], $redactor->value($named(255)));
        $object = static fn(mixed $value, int $depth): mixed => (object) ['a' => $nested($value, $depth)];
        self::assertEquals($object([], 254), $redactor->value($object([], 254)));
        self::assertEquals($object('[REDACTED]', 255), $redactor->value($object([], 255)));
    }

    public function testAnEndWithNoBeginningRunsBackOverTheBodyAboveIt(): void
    {
        $redactor = new Redactor('[X]', Keys::none());
        $full = str_repeat('QUJD', 16);
        $begin = '-----BEGIN PRIV' . 'ATE KEY-----';
        $end = '-----END PRIV' . 'ATE KEY-----';
        foreach ([
            "x\n{$full}\n{$full}\nQUI=\n{$end}';\ny" => "x\n[X]';\ny",
            "{$full}\r\n{$full}\r\n{$end}\r\ny" => "[X]\r\ny",
            "1 w {$full}\n1 w QUI=\n1 w {$end}" => '1 w [X]',
            "{$full}\n{$end}" => '[X]',
            "{$full}\nx {$end}" => '[X]',
            // The lines of a key that began are its own; the one that is not may be of another.
            "{$begin}\n{$full}\n1 {$full}\n1 {$end}" => '[X]1 [X]',
            "{$full}\n{$begin}QUJD{$end}" => "{$full}\n[X]",
            "QUI=\n{$full}\nQUI=\n{$end}" => "QUI=\n[X]",
            "a b\n{$full}\n{$full}\n{$end}" => "a b\n[X]",
            str_repeat("{$full}\n", KeyLines::RUN + 2) . $end => "{$full}\n{$full}\n[X]",
            "QUI=\n{$end}" => "QUI=\n{$end}",
            "{$full}\n\n{$end}" => "{$full}\n\n{$end}",
        ] as $text => $expected) {
            self::assertSame($expected, $redactor->text($text), $text);
        }
        $report = new Report();
        $redactor->text("{$full}\n{$end}", $report);
        self::assertSame(['shape:private_key' => 1], $report->toArray());
        self::assertSame("{$full}\n{$end}", new Redactor('[X]', Keys::none(), [])->text("{$full}\n{$end}"));
    }

    public function testAnExceptionKeepsWhatIsSafeOfIt(): void
    {
        $thrown = (static fn(string $argument): RuntimeException => new RuntimeException(
            'login failed, password=hunter2',
            previous: new RuntimeException('first'),
        ))('hunter3');
        $line = $thrown->getLine();
        $described = new Redactor()->value(['exception' => $thrown]);
        self::assertIsArray($described);
        $described = $described['exception'];
        self::assertIsArray($described);
        self::assertSame(['class', 'message', 'at', 'trace', 'previous'], array_keys($described));
        self::assertSame(RuntimeException::class, $described['class']);
        self::assertSame('login failed, password=[REDACTED]', $described['message']);
        self::assertSame(__FILE__ . ":{$line}", $described['at']);
        self::assertIsArray($described['trace']);
        self::assertCount(\count($thrown->getTrace()), $described['trace']);
        self::assertContains(__FILE__ . ':' . ($thrown->getTrace()[0]['line'] ?? ''), $described['trace']);
        self::assertStringNotContainsString('hunter', print_r($described, true));
        self::assertIsArray($described['previous']);
        self::assertSame(['class', 'message', 'at', 'trace'], array_keys($described['previous']));
    }

    public function testAReportNamesTheRulesAndASecondPassReportsNothing(): void
    {
        $redactor = new Redactor(known: ['DB' => 'hunter2', 'nameless']);
        $report = new Report();
        $once = $redactor->value(['said' => ['hunter2', 'nameless', 'db://u:p@h'], 'api-key' => 'x'], $report);
        self::assertSame(
            ['key:api_key' => 1, 'known' => 1, 'known:DB' => 1, 'shape:login' => 1],
            $report->toArray(),
        );
        self::assertSame([1, 0, 4], [$report->count('known:DB'), $report->count('nobody'), \count($report)]);

        $again = new Report();
        self::assertSame($once, $redactor->value($once, $again));
        self::assertSame('{}', json_encode($again));
        $redactor->text('hunter2 and hunter2', $again);
        self::assertSame('{"known:DB":2}', json_encode($again));
    }

    public function testHalfACharacterIsNotLeftBehind(): void
    {
        $redactor = new Redactor(shapes: [new Shape('byte', '\xC3|<')]);
        self::assertSame("[REDACTED]\u{FFFD}[REDACTED]\u{FFFD}n &amp;", $redactor->text("\u{E9}\u{E9}n &amp;"));
        self::assertSame("[REDACTED]\xFF", $redactor->text("<\xFF"), 'what was no text is not made one');
    }

    public function testAMarkerMustBeToldFromWhatIsAroundIt(): void
    {
        // Each is quoted as the Rust crate's `{:?}` quotes it.
        $refusals = [
            '' => '""',
            ' ' => '" "',
            "\u{2003}" => '"\u{2003}"',
            '***' => '"***"',
            "a\nb" => '"a\nb"',
            "a\rb" => '"a\rb"',
            'xyx' => '"xyx"',
            'abcab' => '"abcab"',
            'aa' => '"aa"',
            "/\u{E9}\x01\u{2028}\x7F/" => "\"/\u{E9}\\u{1}\\u{2028}\\u{7f}/\"",
        ];
        $advice = 'use one line of text that does not end the way it begins, such as [REDACTED]';
        foreach ($refusals as $marker => $quoted) {
            try {
                new Redactor($marker);
                self::fail("{$marker} stands alone");
            } catch (InvalidRule $refused) {
                self::assertSame('marker', $refused->kind);
                self::assertSame("{$quoted} cannot stand in place of a credential; {$advice}", $refused->getMessage());
            }
        }
        foreach (['[REDACTED]', '(set, not shown)', '*', 'aab'] as $marker) {
            self::assertSame($marker, new Redactor($marker, known: ['secret'])->text('secret'));
        }
        // The extension's engine looks for every known value at once, and refuses more than it can.
        $known = InvalidRule::known();
        self::assertSame('known', $known->kind);
        self::assertSame('the known values are too many or too long to be looked for at once', $known->getMessage());
        foreach (["\xFF", "[\xC3]", "\xED\xA0\x80"] as $marker) {
            try {
                new Redactor($marker);
                self::fail(bin2hex($marker) . ' is text');
            } catch (InvalidRule $refused) {
                self::assertSame('marker', $refused->kind, bin2hex($marker));
                self::assertStringContainsString(
                    "\u{FFFD}",
                    $refused->getMessage(),
                    'what is no text is shown as such',
                );
            }
        }
    }

    public function testABlankValueIsNotLookedFor(): void
    {
        $redactor = new Redactor(keys: Keys::none(), shapes: [], known: ['', ' ', "\n", "\u{A0}\u{2028}"]);
        self::assertSame("a b\u{A0}\u{2028}\n", $redactor->text("a b\u{A0}\u{2028}\n"));
        self::assertSame("[REDACTED]", new Redactor(known: ["\xFF "])->text("\xFF "));
    }

    public function testNothingShowsAKnownValueOrWhatAStreamHolds(): void
    {
        $redactor = new Redactor(known: ['DB' => 'hunter2']);
        $stream = $redactor->stream();
        $stream->push('on hunter2 and hunter3');
        foreach ([$redactor, $stream] as $object) {
            ob_start();
            var_dump($object, (array) $object);
            $shown = ob_get_clean() . print_r($object, true) . var_export($object, true) . json_encode($object);
            self::assertStringNotContainsString('hunter', $shown);
            try {
                serialize($object);
                self::fail('it can be serialised');
            } catch (Exception $refused) {
                self::assertStringNotContainsString('hunter', $refused->getMessage());
            }
        }
    }

    /** If it were, each marker would uncover the key before it, and a line would be read
     * again for every key in it. */
    public function testAMarkerIsNotTheEndOfALine(): void
    {
        foreach ([
            "password: password: password: b \t" => "password: password: password: [REDACTED] \t",
            'Authorization: a Authorization: b c' => 'Authorization: a Authorization: [REDACTED]',
            'password: the [REDACTED]' => 'password: the [REDACTED]',
        ] as $text => $expected) {
            self::assertSame($expected, new Redactor()->text($text));
        }
    }

    /** `x` is found at the end of what is left each time, which would be a reading for every
     * one of them. */
    public function testATextIsReadAFewTimesAtMost(): void
    {
        $redactor = new Redactor(keys: Keys::none(), shapes: [new Shape('end', 'x$')]);
        self::assertSame("ok\nxxx [REDACTED] y", $redactor->text("ok\nxxx [REDACTED] y"));
        self::assertSame("ok\na[REDACTED][REDACTED]\nok", $redactor->text("ok\naxx\nok"));
        $eight = str_repeat('[REDACTED]', 8);
        self::assertSame("a{$eight}", $redactor->text('a' . str_repeat('x', 8)));
        self::assertSame('[REDACTED]', $redactor->text('a' . str_repeat('x', 9)));

        $many = "ok\na" . str_repeat('x', 99) . "\r\n[REDACTED] ok\nb" . str_repeat('x', 99);
        $report = new Report();
        self::assertSame("ok\n[REDACTED]\r\n[REDACTED] ok\n[REDACTED]", $redactor->text($many, $report));
        self::assertSame(['shape:end' => 18], $report->toArray());
    }

    public function testValuesThatOverlapBecomeOneMarkerAndValuesThatTouchTwo(): void
    {
        $redactor = new Redactor('[X]', Keys::none(), [], ['abcd', 'cdef', 'gh', 'aaa', 'X']);
        foreach ([
            '-abcdef-' => '-[X]-', '-abcdefgh-' => '-[X][X]-', '-aaaa-' => '-[X]-', 'X[X]X' => '[X][X][X]',
        ] as $text => $expected) {
            self::assertSame($expected, $redactor->text($text));
        }
    }

    /** Bytes that are not UTF-8 are a credential to look for as much as text is. */
    public function testWhatIsNotTextIsLookedForAllTheSame(): void
    {
        $report = new Report();
        self::assertSame('a [REDACTED] b', new Redactor(known: ["\xFF\xFEkey"])->text("a \xFF\xFEkey b", $report));
        self::assertSame(['known' => 1], $report->toArray());

        $named = new Redactor(
            keys: Keys::none()->named('pin'),
            shapes: [new Shape('word', 'hunter')],
            known: ["\xFF" => 'abc'],
        );
        $report = new Report();
        self::assertSame('pin=[REDACTED] [REDACTED]2 [REDACTED]', $named->text('pin=1 hunter2 abc', $report));
        self::assertSame(["key:pin" => 1, "known:\xFF" => 1, 'shape:word' => 1], $report->toArray());
    }

    public function testOneMarkerCountsForTheRuleThatStartsFirstAndThenTheFirstRule(): void
    {
        $shapes = [new Shape('one', 'T[a-z]+'), new Shape('two', 'T[a-z]+')];
        $report = new Report();
        new Redactor('[X]', Keys::none(), $shapes, ['Tab', 'mid'])->text('Tabc Txyz aTxmidy', $report);
        self::assertSame(['known' => 1, 'shape:one' => 2], $report->toArray());
    }
}

enum Suit
{
    case Hearts;
}
