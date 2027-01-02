<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Exception;
use Generator;
use Lunarlight\Named\Budget;
use Lunarlight\Named\Nearest;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use RuntimeException;
use TypeError;
use ValueError;
use WeakReference;

/**
 * `Budget` and `Nearest` of `Lunarlight\Named\`, for what the vectors do not ask: the name a
 * misspelt one meant, the order equals are taken in, characters counted rather than bytes, the
 * budgets, and what is refused.
 */
final class NamedClassesTest extends TestCase
{
    /** @return array<string, array{string, string, list<string>}> */
    public static function meant(): array
    {
        return [
            'the same name in another case' => ['newcode', 'newCode', ['uncovered', 'newCode', 'trees']],
            'one edit from a short name' => ['tress', 'trees', ['runner', 'trees']],
            'one edit from a name too short for a third of it' => ['co', 'ci', ['trees', 'ci']],
            'two edits from a six-letter name' => ['abcxyf', 'abcdef', ['abcdef']],
            'a third of a long name away' => ['prePshBdgt', 'prePushBudget', ['watchBudget', 'prePushBudget']],
            'the first of two equally near' => ['max', 'may', ['may', 'mix']],
            'the nearer of two, whatever their order' => ['abcdef', 'abcdxf', ['abxyef', 'abcdxf']],
            'a nearer name later, and an equal one after it' => ['abcdef', 'abcdxf', ['abxyef', 'abcdxf', 'abcdyf']],
            'a name known as it is written' => ['trees', 'trees', ['tree', 'trees', 'treess']],
            'a name one longer' => ['abc', 'abcd', ['abcde', 'abcd']],
            'a name two shorter, within two' => ['abcdef', 'abcd', ['abc', 'abcd']],
            'nothing, near a name of one letter' => ['', 'a', ['ab', 'a']],
        ];
    }

    /** @param list<string> $known */
    #[DataProvider('meant')]
    public function testSuggestsTheKnownNameAMisspeltOneMostLikelyMeant(string $name, string $meant, array $known): void
    {
        self::assertSame($meant, Nearest::to($name, $known));
    }

    /** @return array<string, array{string, list<string>}> */
    public static function far(): array
    {
        return [
            'three edits from a short name' => ['abc', ['ci']],
            'two edits from a five-letter name' => ['abcde', ['abxye']],
            'more than a third of a long name away' => ['preBudgetPushed', ['prePushBudget']],
            'no name known at all' => ['workers', []],
            'a name two longer' => ['abc', ['abcde']],
            'a name three shorter' => ['abcdef', ['abc']],
            'nothing, and a name of two letters' => ['', ['ab']],
        ];
    }

    /** @param list<string> $known */
    #[DataProvider('far')]
    public function testSuggestsNothingWhenNoKnownNameIsClose(string $name, array $known): void
    {
        self::assertNull(Nearest::to($name, $known));
    }

    public function testOfEquallyNearNamesOneTheNameBeginsWinsAndThenTheFirst(): void
    {
        self::assertSame('KiB', Nearest::to('Ki', ['kB', 'KiB']));
        self::assertSame('GiB', Nearest::to('gi', ['GB', 'GiB', 'Gib']));
        self::assertSame('may', Nearest::to('max', ['may', 'mix']));
        self::assertSame('abcdefg', Nearest::to('abcdef', ['abcdefg', 'abcdxf']));
        self::assertSame('abcdxf', Nearest::to('abcdef', ['abcdefgh', 'abcdxf']));
        self::assertSame('abcdefg', Nearest::to('abcdef', ['abcdxf', 'abcdefgh', 'abcdefg']));
        self::assertSame('abcdefg', Nearest::to('abcdef', ['abcdefg', 'abcdeg']));
        self::assertSame('ab', Nearest::to('ab', ['ab', 'abc']));
    }

    public function testKnownNamesAreReadAsTheyComeAndTheFirstOfEqualsIsTheOne(): void
    {
        $known = (static function () {
            yield 'mix';
            yield 'may';
        })();

        self::assertSame('mix', Nearest::to('max', $known));
        self::assertSame('bat', Nearest::to('cat', ['bat', 'cut', 'car']));
    }

    /** What is walked is let go of once it was, and what it throws is thrown as it is. */
    public function testKnownNamesThatAreWalkedAreKeptNoLongerThanTheCall(): void
    {
        $known = (static fn(): Generator => yield 'may')();
        $held = WeakReference::create($known);
        self::assertSame('may', Nearest::to('max', $known));
        unset($known);
        self::assertNull($held->get());

        $thrown = new RuntimeException('no more names');
        $known = (static function () use ($thrown): Generator {
            yield 'may';
            throw $thrown;
        })();
        self::assertSame($thrown, Printing::thrown(static fn(): ?string => Nearest::to('max', $known)));

        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $refused = Printing::thrown(static fn(): ?string => Nearest::to('max', 'may'));
        self::assertSame(
            [TypeError::class, 'the known names are an iterable'],
            [$refused::class, $refused->getMessage()],
        );
    }

    public function testOnlyAsciiLettersAreFoldedAndTheNameIsAnsweredAsKnown(): void
    {
        self::assertSame('newCode', Nearest::to('NEWCODE', ['newCode']));
        self::assertSame('MAX', Nearest::to('Max', ['MAX', 'max']));
        self::assertSame('école', Nearest::to('ÉCOLE', ['école']));
        self::assertNull(Nearest::to('ÀÉ', ['àé']));
        self::assertSame('k', Nearest::to("\u{212a}", ['k']));
        self::assertNull(Nearest::to("\u{212a}\u{212a}\u{212a}\u{212a}", ['kkkk']));
    }

    public function testTheBudgetCountsCharactersAndNotBytes(): void
    {
        self::assertSame('éééézz', Nearest::to('éééééé', ['éééézz']));
        self::assertNull(Nearest::to('éééééé', ['èèèééé']));
        self::assertSame(2, Budget::standard()->allows('éééééé'));
        self::assertSame(1, Budget::standard()->allows('🦀🦀🦀'));
    }

    public function testTheDistanceCountsCharactersAndCase(): void
    {
        self::assertSame(3, Nearest::edits('kitten', 'sitting'));
        self::assertSame(3, Nearest::edits('', 'abc'));
        self::assertSame(3, Nearest::edits('abc', ''));
        self::assertSame(0, Nearest::edits('', ''));
        self::assertSame(2, Nearest::edits('flaw', 'lawn'));
        self::assertSame(1, Nearest::edits('a', 'A'));
        self::assertSame(1, Nearest::edits('naïve', 'naive'));
        self::assertSame(1, Nearest::edits('🦀', '🐘'));
    }

    public function testACountWithinABoundAnswersOnlyWhereItIsAtMostTheBound(): void
    {
        self::assertSame(3, Nearest::within('kitten', 'sitting', 3));
        self::assertNull(Nearest::within('kitten', 'sitting', 2));
        self::assertSame(1, Nearest::within('🦀', '🐘', 1));
        self::assertNull(Nearest::within('a', 'abcd', 2));
        $this->expectException(ValueError::class);
        Nearest::within('a', 'b', -1);
    }

    public function testBytesThatAreNoUtf8AreReadAsTheReplacementCharacter(): void
    {
        self::assertSame(0, Nearest::edits("a\xFF", "a\u{FFFD}"));
        self::assertSame(1, Budget::standard()->allows("\xFF\xFE\xFD"));
        self::assertSame("ab\xFF", Nearest::to('abc', ["ab\xFF"]));
    }

    public function testABudgetAllowsItsFewestOrItsShareOfTheLength(): void
    {
        $standard = Budget::standard();
        self::assertSame([1, 3], [$standard->fewest(), $standard->lettersPerEdit()]);
        self::assertSame([1, 1, 2, 2, 3], array_map(
            $standard->allows(...),
            ['', 'abcde', 'abcdef', 'abcdefgh', 'abcdefghi'],
        ));
        self::assertSame(0, Budget::of(0, 0)->allows('abcdefghi'));
        self::assertSame(2, Budget::of(2, 0)->allows('abcdefghi'));
        self::assertSame([2, 4], [Budget::of(2, 4)->fewest(), Budget::of(2, 4)->lettersPerEdit()]);
        $adding = Budget::adding(2, 4);
        self::assertSame([2, 4, true], [$adding->fewest(), $adding->lettersPerEdit(), $adding->adds()]);
        self::assertFalse(Budget::of(2, 4)->adds());
        self::assertSame([4, 2], [$adding->allows('abcdefgh'), Budget::of(2, 4)->allows('abcdefgh')]);
        self::assertSame(2, Budget::of(0, 4)->allows('abcdefgh'));
        self::assertSame(5, Budget::of(5, 1)->allows('abc'));
    }

    public function testATighterOrALooserBudgetMovesWhatIsNear(): void
    {
        self::assertNull(Nearest::to('tress', ['trees'], Budget::of(0, 0)));
        self::assertSame('trees', Nearest::to('trees', ['trees'], Budget::of(0, 0)));
        self::assertSame('xyz', Nearest::to('abc', ['xyz'], Budget::of(3, 0)));
        self::assertNull(Nearest::to('abc', ['xyz'], Budget::of(2, 0)));
        self::assertSame('abxy', Nearest::to('abcd', ['abxy'], Budget::of(0, 2)));
    }

    public function testABudgetOfANegativeCountIsRefused(): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('a budget is a count');
        Budget::of(1, -1);
    }

    public function testANegativeFewestIsRefused(): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('a budget is a count');
        Budget::of(-1, 3);
    }

    public function testAKnownNameThatIsNoStringIsRefused(): void
    {
        $this->expectException(TypeError::class);
        $this->expectExceptionMessage('a known name is a string');
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        Nearest::to('a', ['b', 1]);
    }

    public function testTheStandardBudgetIsTheCratesAndItsConstantsSayIt(): void
    {
        $standard = Budget::standard();
        self::assertSame(
            Tables::of('named')['STANDARD_BUDGET'] ?? null,
            ['fewest' => $standard->fewest(), 'letters_per_edit' => $standard->lettersPerEdit()],
        );
        self::assertSame(
            [Budget::FEWEST, Budget::LETTERS_PER_EDIT],
            [$standard->fewest(), $standard->lettersPerEdit()],
        );
    }

    public function testNeitherClassIsMadeWithNewNorSerialised(): void
    {
        foreach ([Budget::class, Nearest::class] as $class) {
            $reflected = new ReflectionClass($class);
            self::assertTrue($reflected->isFinal(), $class);
            try {
                $reflected->newInstance();
                self::fail("{$class} was made with new");
            } catch (Exception $refused) {
                self::assertSame('You cannot instantiate this class from PHP.', $refused->getMessage());
            }
        }
        self::assertSame([], get_object_vars(Budget::standard()));
    }

    public function testALongNameFarFromEveryKnownOneIsAnsweredWithoutCountingIt(): void
    {
        self::assertNull(Nearest::to(str_repeat('a', 1 << 16), ['a', 'b']));
    }
}
