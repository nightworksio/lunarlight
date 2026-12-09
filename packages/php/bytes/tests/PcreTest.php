<?php

declare(strict_types=1);

namespace Lunarlight\Bytes\Tests;

use Closure;
use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\PcreFailed;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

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

    public function testTheEmptyPiecesAreLeftOut(): void
    {
        self::assertSame(['a', 'b', 'c'], Pcre::pieces('/[ ,]+/', ' a, b,,c '));
        self::assertSame([], Pcre::pieces('/[ ,]+/', ' , '));
        self::assertSame([], Pcre::pieces('/[ ,]+/', ''));
    }

    public function testAMatchIsFoundWhereItStarts(): void
    {
        self::assertSame([2, 0, null], [Pcre::at('/[bc]+/', 'aabcb'), Pcre::at('/a*/', 'b'), Pcre::at('/x/', 'abc')]);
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
            'at' => [static fn(string $text): mixed => Pcre::at(self::SLOW, $text)],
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
