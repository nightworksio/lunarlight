<?php

declare(strict_types=1);

namespace Lunarlight\Bytes\Tests;

use Closure;
use LogicException;
use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\PcreFailed;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use SensitiveParameter;
use SensitiveParameterValue;

final class PcreTest extends TestCase
{
    /** A pattern that needs more steps than PCRE takes, on a line of this length. */
    private const string SLOW = '/(?:(?:a+)+)+[bc]/';

    public function testWhatMatchesIsReplaced(): void
    {
        self::assertSame('x-x-c', Pcre::replaced('/[ab]/', 'x', 'a-b-c'));
        self::assertSame('abc', Pcre::replaced('/[xy]/', 'x', 'abc'));
        self::assertSame('', Pcre::replaced('/.+/', '', 'abc'), 'an empty answer is an answer');
        self::assertSame(
            '[a]-[b]-c',
            Pcre::replacedBy('/[ab]/', static fn(array $found): string => "[{$found[0]}]", 'a-b-c'),
        );
        self::assertSame('', Pcre::replacedBy('/.+/', static fn(): string => '', 'abc'));
    }

    /** @return iterable<string, array{string, string}> */
    public static function callbacks(): iterable
    {
        yield 'no match' => ['/x/', 'abc'];
        yield 'a match at each end' => ['/a/', 'abca'];
        yield 'characters of more than one byte' => ['/./u', 'aé€😀'];
        yield 'a group that is unmatched before one that matches' => ['/(x)?(b)/', 'abc'];
        yield 'a group that is unmatched at the end' => ['/(b)(x)?/', 'abc'];
        yield 'named groups' => ['/(?<first>a)(?<second>b)?/', 'aab'];
        yield 'the whole text' => ['/.+/s', "a\nb"];
    }

    /** Each match is handed over as `preg_replace_callback` hands it, and replaced where it was. */
    #[DataProvider('callbacks')]
    public function testEachMatchIsReplacedAsPregReplaceCallbackReplacesIt(string $pattern, string $text): void
    {
        $written = static fn(array $found): string => '<' . json_encode($found, JSON_THROW_ON_ERROR) . '>';
        self::assertSame(preg_replace_callback($pattern, $written, $text), Pcre::replacedBy($pattern, $written, $text));
    }

    /** A match of nothing gives no place to go on from, so the pattern is refused. */
    public function testAPatternThatMatchesNothingAtAPlaceIsRefused(): void
    {
        foreach (['/b*/', '/x*/', '/$/'] as $pattern) {
            try {
                Pcre::replacedBy($pattern, static fn(): string => '-', 'b');
                self::fail($pattern);
            } catch (PcreFailed $refused) {
                self::assertSame(
                    'PCRE gave up on a text: the pattern matched nothing at a place',
                    $refused->getMessage(),
                );
            }
        }
    }

    /**
     * Each match is replaced as it is found, so a text of a million escapes is replaced in a few
     * megabytes and not in the hundreds that holding every match first takes.
     */
    public function testALongTextIsReplacedInLittleMemory(): void
    {
        $text = str_repeat('%41', 1_000_000);
        memory_reset_peak_usage();
        $before = memory_get_usage();
        $replaced = Pcre::replacedBy('/%41/', static fn(): string => 'A', $text);
        self::assertSame(str_repeat('A', 1_000_000), $replaced);
        self::assertLessThan(16_000_000, memory_get_peak_usage() - $before);
    }

    /** No built-in function's frame holds the text when the replacement throws. */
    public function testATraceThrownFromTheReplacementHoldsNoText(): void
    {
        $ignored = ini_set('zend.exception_ignore_args', '0');
        $replace = static fn(): string => Pcre::replacedBy(
            '/s/',
            static fn(#[SensitiveParameter] array $found): never => throw new LogicException('thrown'),
            's3cr3t',
        );
        try {
            $replace();
            self::fail('the replacement was not called');
        } catch (LogicException $thrown) {
            $handed = (string) json_encode(array_column($thrown->getTrace(), 'args'), JSON_PARTIAL_OUTPUT_ON_ERROR);
            $frame = array_find(
                $thrown->getTrace(),
                static fn(array $frame): bool => $frame['function'] === 'replacedBy',
            );
            self::assertInstanceOf(SensitiveParameterValue::class, $frame['args'][2] ?? null);
            self::assertStringNotContainsString('s3cr3t', $handed);
        } finally {
            ini_set('zend.exception_ignore_args', (string) $ignored);
        }
    }

    public function testTheEmptyPiecesAreLeftOut(): void
    {
        self::assertSame(['a', 'b', 'c'], Pcre::pieces('/[ ,]+/', ' a, b,,c '));
        self::assertSame([], Pcre::pieces('/[ ,]+/', ' , '));
        self::assertSame([], Pcre::pieces('/[ ,]+/', ''));
    }

    public function testTheFirstPiecesHoldTheRestInTheLast(): void
    {
        self::assertSame(['a', 'b,,c '], Pcre::firstPieces('/[ ,]+/', ' a, b,,c ', 2));
        self::assertSame(['a', 'b', 'c'], Pcre::firstPieces('/[ ,]+/', ' a, b,,c ', 5));
        self::assertSame([' a, b,,c '], Pcre::firstPieces('/[ ,]+/', ' a, b,,c ', 1));
        self::assertSame([], Pcre::firstPieces('/[ ,]+/', '', 2));
    }

    public function testAMatchIsFoundWhereItStarts(): void
    {
        self::assertSame([2, 0, null], [Pcre::at('/[bc]+/', 'aabcb'), Pcre::at('/a*/', 'b'), Pcre::at('/x/', 'abc')]);
    }

    public function testTheFirstGroupOfEachMatchIsFound(): void
    {
        self::assertSame(['b', '', 'c', '', ''], Pcre::groups('/a(b|c)?/', 'xabaacaa'));
        self::assertSame([], Pcre::groups('/a(b)/', 'xyz'));
    }

    /** @return array<string, array{Closure(string): mixed}> */
    public static function calls(): array
    {
        return [
            'replaced' => [static fn(string $text): mixed => Pcre::replaced(self::SLOW, '', $text)],
            'replaced by' => [
                static fn(string $text): mixed => Pcre::replacedBy(self::SLOW, static fn(): string => '', $text),
            ],
            'pieces' => [static fn(string $text): mixed => Pcre::pieces(self::SLOW, $text)],
            'first pieces' => [static fn(string $text): mixed => Pcre::firstPieces(self::SLOW, $text, 2)],
            'at' => [static fn(string $text): mixed => Pcre::at(self::SLOW, $text)],
            'groups' => [static fn(string $text): mixed => Pcre::groups(self::SLOW, $text)],
        ];
    }

    /** @param Closure(string): mixed $call */
    #[DataProvider('calls')]
    public function testGivingUpIsNoAnswer(Closure $call): void
    {
        $jit = ini_set('pcre.jit', '0');
        $limit = ini_set('pcre.backtrack_limit', '1000');
        try {
            $call(str_repeat('a', 5_000) . ' hunter2');
            self::fail('PCRE read it');
        } catch (PcreFailed $failed) {
            self::assertSame('PCRE gave up on a text: Backtrack limit exhausted', $failed->getMessage());
            self::assertStringNotContainsString('hunter2', (string) $failed, 'and the text is not in it');
        } finally {
            ini_set('pcre.jit', (string) $jit);
            ini_set('pcre.backtrack_limit', (string) $limit);
        }
    }
}
