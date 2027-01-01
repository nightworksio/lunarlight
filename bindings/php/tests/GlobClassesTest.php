<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Countable;
use Lunarlight\Glob\Candidate;
use Lunarlight\Glob\Capture;
use Lunarlight\Glob\Glob;
use Lunarlight\Glob\GlobError;
use Lunarlight\Glob\Limits;
use Lunarlight\Glob\Options;
use Lunarlight\Glob\Reason;
use Lunarlight\Glob\Wildcard;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use Throwable;
use TypeError;
use ValueError;

/**
 * `Glob`, `Options`, `Limits`, `Captures`, `Capture`, `Candidate` and `GlobError` of
 * `Lunarlight\Glob\`, for what the vectors do not ask: the crate's bounds and words, what a refusal
 * holds, where a capture and a candidate are, a predicate that fails, and a path written back from
 * what a predicate took without asking it again.
 */
final class GlobClassesTest extends TestCase
{
    public function testTheBoundsAreTheCrates(): void
    {
        self::assertSame(
            [
                'LIMITS' => [
                    'bytes' => Limits::MOST_BYTES,
                    'product' => Limits::MOST_PRODUCT,
                    'slot' => Limits::MOST_SLOT,
                ],
            ],
            array_diff_key(Tables::of('glob'), ['KINDS' => true]),
        );
        $limits = new Limits();
        self::assertSame(
            [Limits::MOST_BYTES, Limits::MOST_PRODUCT, Limits::MOST_SLOT],
            [$limits->mostBytes(), $limits->mostProduct(), $limits->mostSlot()],
        );
        $limits = $limits->bytes(3)->product(4)->slot(5);
        self::assertSame([3, 4, 5], [$limits->mostBytes(), $limits->mostProduct(), $limits->mostSlot()]);
    }

    /** @return array<string, array{Closure(): mixed}> */
    public static function belowZero(): array
    {
        return [
            'bytes' => [static fn(): Limits => new Limits()->bytes(-1)],
            'a product' => [static fn(): Limits => new Limits()->product(-1)],
            'a slot' => [static fn(): Limits => new Limits()->slot(-1)],
        ];
    }

    /** @param Closure(): mixed $limited */
    #[DataProvider('belowZero')]
    public function testALimitBelowZeroIsAValueError(Closure $limited): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('a limit is a count from 0, not -1');
        $limited();
    }

    /**
     * Each kind the crate refuses with, made as the crate's tables write it: the glob too long by
     * 5000 bytes, the slot of an unknown form at byte 4, and the text of 300 bytes given a slot.
     *
     * @return array<string, Closure(): mixed>
     */
    private static function refusing(): array
    {
        $slots = new Options()->slots(true);

        return [
            'too_long' => static fn(): Glob => new Glob(str_repeat('a', 5000)),
            'absolute' => static function (): void {
                Glob::staysBelow('/etc');
            },
            'parent' => static function (): void {
                Glob::staysBelow('a/../b');
            },
            'backslash' => static function (): void {
                Glob::staysBelow('a\b');
            },
            'unclosed' => static fn(): Glob => new Glob('[a', new Options()->classes(true)->strict(true)),
            'backward' => static fn(): Glob => new Glob('[z-a]', new Options()->classes(true)->strict(true)),
            'unknown_form' => static fn(): Glob => new Glob('abcd{x:wrod}', $slots->strict(true)),
            'unfilled' => static fn(): string => new Glob('a?')->fill(self::present(new Glob('a')->captures('a'))),
            'slash' => static fn(): string => self::filled('{x}', 'a', ['x' => 'b/c']),
            'slot_too_long' => static fn(): string => self::filled('{x}', 'a', ['x' => str_repeat('b', 300)]),
            'untaken' => static fn(): string => new Glob('a?')->fill(self::present(new Glob('a*')->captures('abc'))),
        ];
    }

    public function testEachRefusalHasTheCratesKindAndWords(): void
    {
        $refusals = self::refusing();
        self::assertSame(
            Tables::of('glob')['KINDS'] ?? null,
            array_map(
                static fn(string $kind, Closure $refusing): array => [$kind, self::refused($refusing)->getMessage()],
                array_keys($refusals),
                $refusals,
            ),
        );
        self::assertSame(
            array_keys($refusals),
            array_map(static fn(Reason $reason): string => $reason->value, Reason::cases()),
        );
        foreach ($refusals as $kind => $refusing) {
            $refusal = self::refused($refusing);
            self::assertSame($kind, $refusal->kind());
            self::assertSame($kind, $refusal->reason->value);
            self::assertSame($refusal->reason, $refusal->reason());
            self::assertSame('glob.kind.' . $kind, $refusal->said()['id'] ?? null);
        }
    }

    public function testARefusalHoldsItsNumbersAndNothingElse(): void
    {
        $refusals = self::refusing();
        $numbers = static function (GlobError $refusal): array {
            return [$refusal->length, $refusal->most, $refusal->at];
        };
        self::assertSame([5000, 4096, null], $numbers(self::refused($refusals['too_long'])));
        self::assertSame([300, 255, null], $numbers(self::refused($refusals['slot_too_long'])));
        self::assertSame([null, null, 4], $numbers(self::refused($refusals['unknown_form'])));
        self::assertSame([null, null, null], $numbers(self::refused($refusals['absolute'])));
        $said = static fn(string $kind): mixed => self::refused($refusals[$kind])->said()['arguments'] ?? null;
        self::assertSame(['length' => 5000, 'most' => 4096], $said('too_long'));
        self::assertSame(['length' => 300, 'most' => 255], $said('slot_too_long'));
        self::assertSame(['at' => 4], $said('unknown_form'));
        self::assertSame([], $said('absolute'));
        self::assertSame(RuntimeException::class, get_parent_class(self::refused($refusals['parent'])));
    }

    public function testAPathKeepsItsSegmentsAndADriveBehindADotLeaves(): void
    {
        self::assertSame(['a', 'b'], Glob::keptBelow('./a//b/'));
        self::assertSame(['ab:c'], Glob::keptBelow('./ab:c'));
        self::assertSame(['a', 'C:x'], Glob::keptBelow('./a/C:x'));
        // The directory itself and an empty path keep no segment.
        self::assertSame([], Glob::keptBelow('./'));
        self::assertSame([], Glob::keptBelow(''));
        $hidden = self::refused(static fn(): array => Glob::keptBelow('./C:/Windows'));
        self::assertSame(Reason::Absolute, $hidden->reason);
        // What the path breaks as it is written is said before the drive it keeps.
        $climbing = self::refused(static fn(): array => Glob::keptBelow('./C:/..'));
        self::assertSame(Reason::Parent, $climbing->reason);
        $parted = self::refused(static fn(): array => Glob::keptBelow('./C:\\x'));
        self::assertSame(Reason::Backslash, $parted->reason);
    }

    public function testAGlobSaysWhereItsPathsAreAndHowItIsWritten(): void
    {
        $rust = new Glob('src/**/*.rs');
        self::assertSame('src/**/*.rs', (string) $rust);
        self::assertSame('src', $rust->base());
        self::assertNull($rust->depth());
        self::assertFalse($rust->isLiteral());
        self::assertSame(7, $rust->literalCharacters());
        self::assertTrue($rust->matches('src/glob/tests.rs'));
        self::assertFalse($rust->matches('tests/vectors.rs'));
        $claim = new Glob('org/*', new Options()->deep(false));
        self::assertSame(2, $claim->depth());
        self::assertFalse($claim->matches('org/repo/fork'));
        self::assertTrue(new Glob('docs/a.md')->isLiteral());
        self::assertTrue($rust->overlaps(new Glob('src/lib.rs')));
        self::assertFalse($rust->overlaps(new Glob('tests/*.rs')));
    }

    public function testOptionsAreAValueThatEachMethodCopies(): void
    {
        $options = new Options();
        $shallow = $options->deep(false);
        self::assertNotSame($options, $shallow);
        self::assertTrue(new Glob('a/**/b', $options)->matches('a/x/y/b'));
        self::assertFalse(new Glob('a/**/b', $shallow)->matches('a/x/y/b'));
    }

    public function testCapturesSayWhatEachWildcardTookAndWhere(): void
    {
        $glob = new Glob('docs/{locale}/**/[a-z]?.md', new Options()->slots(true)->classes(true));
        $captures = self::present($glob->captures('docs/en/a/b/xy.md'));
        self::assertInstanceOf(Countable::class, $captures);
        self::assertCount(4, $captures);
        self::assertSame(
            [
                [Wildcard::Slot, 'locale', 'en', 5, 7],
                [Wildcard::Deep, null, 'a/b/', 8, 12],
                [Wildcard::CharacterClass, null, 'x', 12, 13],
                [Wildcard::One, null, 'y', 13, 14],
            ],
            array_map(
                static fn(Capture $capture): array => [
                    $capture->wildcard,
                    $capture->name,
                    $capture->text,
                    $capture->start,
                    $capture->end,
                ],
                $captures->all(),
            ),
        );
        self::assertSame('en', $captures->named('locale'));
        self::assertNull($captures->named('region'));
        self::assertSame('a/b/', self::present($captures->get(1))->text);
        self::assertNull($captures->get(4));
        self::assertNull($captures->get(-1));
        self::assertSame(Wildcard::Star, self::present(new Glob('*')->captures('a')?->get(0))->wildcard);
        self::assertNull($glob->captures('docs/en/a.txt'));
    }

    public function testAPredicateIsAskedOfEachCandidateWithWhereItIs(): void
    {
        $asked = [];
        $glob = new Glob('lang/{locale}.json', new Options()->slots(true));
        $found = $glob->captures('lang/pt.BR.json', static function (Candidate $candidate) use (&$asked): bool {
            $asked[] = [$candidate->name, $candidate->text, $candidate->start, $candidate->end, $candidate->after];

            return $candidate->text === 'pt.BR';
        });
        self::assertSame('pt.BR', self::present($found)->named('locale'));
        self::assertContains(['locale', 'pt', 5, 7, '.BR.json'], $asked);
        self::assertContains(['locale', 'pt.BR', 5, 10, '.json'], $asked);
    }

    /** @return array<string, array{mixed, class-string<Throwable>}> */
    public static function failingPredicates(): array
    {
        return [
            'one that is no callable' => ['no-such-function', TypeError::class],
            'one that answers a text' => [static fn(): string => 'yes', TypeError::class],
            'one that throws' => [
                static fn(): bool => throw new RuntimeException('refused by the application'),
                RuntimeException::class,
            ],
        ];
    }

    /** @param class-string<Throwable> $thrown */
    #[DataProvider('failingPredicates')]
    public function testAPredicateThatFailsIsThrownAndAskedNoMore(mixed $predicate, string $thrown): void
    {
        $asked = 0;
        $counted = $predicate;
        if (\is_callable($predicate)) {
            $counted = static function (Candidate $candidate) use ($predicate, &$asked): mixed {
                $asked++;

                return $predicate($candidate);
            };
        }
        $this->expectException($thrown);
        try {
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            new Glob('{a}{b}', new Options()->slots(true))->captures('abcdef', $counted);
        } finally {
            self::assertLessThanOrEqual(1, $asked);
        }
    }

    public function testAPathIsWrittenBackWithoutAskingThePredicateAgain(): void
    {
        $asked = 0;
        $glob = new Glob('lang/{locale}/*.php', new Options()->slots(true));
        $known = static function (Candidate $candidate) use (&$asked): bool {
            $asked++;

            return $candidate->text === 'nl';
        };
        $captures = self::present($glob->captures('lang/nl/auth.php', $known));
        $before = $asked;
        self::assertSame('lang/nl/auth.php', $glob->fill($captures));
        self::assertSame('lang/de/auth.php', $glob->fill($captures, ['locale' => 'de']));
        self::assertSame($before, $asked);
        self::assertSame('7/a', new Glob('{1}/*', new Options()->slots(true))->fill(
            self::present(new Glob('*/*')->captures('x/a')),
            ['1' => '7'],
        ));
    }

    public function testAValueThatIsNoTextIsATypeError(): void
    {
        $glob = new Glob('{x}', new Options()->slots(true));
        $this->expectException(TypeError::class);
        $this->expectExceptionMessage('the value of a slot is a string');
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $glob->fill(self::present($glob->captures('a')), ['x' => 7]);
    }

    /** @param array<string, string> $values */
    private static function filled(string $glob, string $path, array $values): string
    {
        $glob = new Glob($glob, new Options()->slots(true));

        return $glob->fill(self::present($glob->captures($path)), $values);
    }

    /**
     * `value`, which is there.
     *
     * @template T
     * @param ?T $value
     * @return T
     */
    private static function present(mixed $value): mixed
    {
        self::assertNotNull($value);

        return $value;
    }

    /** @param Closure(): mixed $refusing */
    private static function refused(Closure $refusing): GlobError
    {
        try {
            $refusing();
        } catch (GlobError $refused) {
            return $refused;
        }
        self::fail('nothing was refused');
    }
}
