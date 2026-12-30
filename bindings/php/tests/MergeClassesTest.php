<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Exception;
use Lunarlight\Merge\Conflict;
use Lunarlight\Merge\Hunk;
use Lunarlight\Merge\Keyed;
use Lunarlight\Merge\Kind;
use Lunarlight\Merge\Limits;
use Lunarlight\Merge\Merged;
use Lunarlight\Merge\MergeError;
use Lunarlight\Merge\Reason;
use Lunarlight\Merge\Side;
use Lunarlight\Merge\TextMerge;
use Lunarlight\Merge\Version;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Problem\Problem;
use Lunarlight\Tests\Support\Said;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use stdClass;
use Throwable;
use TypeError;
use ValueError;

/**
 * The classes of `Lunarlight\Merge\`, for what the vectors do not ask: the crate's tables, what a
 * refusal holds and explains, what a value of PHP is to a merge and how two are the same, keys that
 * read as integers, a base of digests held to its keys, what is refused before the crate is asked,
 * and that only the extension makes a merge, a conflict, a part or a refusal.
 */
final class MergeClassesTest extends TestCase
{
    public function testTheTablesAreTheCrates(): void
    {
        $tables = Tables::of('merge');
        $limits = new Limits();
        $values = static fn(array $cases): array => array_column($cases, 'value');

        self::assertSame(
            [
                'CONFLICTS' => $tables['CONFLICTS'],
                'KINDS' => array_column(self::pairs($tables['KINDS']), 0),
                'MARKERS' => $tables['MARKERS'],
                'MOST_EDITS' => $tables['MOST_EDITS'],
                'MOST_LINES' => $tables['MOST_LINES'],
                'SIDES' => $tables['SIDES'],
                'VERSIONS' => $tables['VERSIONS'],
            ],
            [
                'CONFLICTS' => $values(Kind::cases()),
                'KINDS' => $values(Reason::cases()),
                'MARKERS' => [
                    TextMerge::MARKER_OURS,
                    TextMerge::MARKER_BASE,
                    TextMerge::MARKER_THEIRS,
                    TextMerge::MARKER_END,
                ],
                'MOST_EDITS' => $limits->mostEdits(),
                'MOST_LINES' => $limits->mostLines(),
                'SIDES' => $values(Side::cases()),
                'VERSIONS' => $values(Version::cases()),
            ],
        );
    }

    public function testEachRefusalSaysWhatTheCrateSays(): void
    {
        $lines = new Limits()->lines(1);
        $edits = new Limits()->edits(1);
        $said = [
            'too_many_lines' => self::refused(static fn(): TextMerge => TextMerge::of('', "a\nb\n", '', $lines)),
            'too_many_edits' => self::refused(
                static fn(): TextMerge => TextMerge::of("a\n", "a\n", "b\n", $edits),
            ),
        ];

        foreach (self::pairs(Tables::of('merge')['KINDS']) as [$kind, $message]) {
            self::assertSame($kind, $said[$kind]->kind());
            self::assertSame(Reason::from($kind), $said[$kind]->reason);
            self::assertSame(1, $said[$kind]->most);
            self::assertStringContainsString($message, $said[$kind]->getMessage());
            self::assertSame('merge.part.of', $said[$kind]->said()['id'] ?? null);
            self::assertContains('merge.kind.' . $kind, Said::ids($said[$kind]->said()));
        }
        self::assertSame(Version::Ours, $said['too_many_lines']->version);
        self::assertSame(Version::Theirs, $said['too_many_edits']->version);
        self::assertSame(
            'ours: a text has more lines than are merged, which is 1 line',
            $said['too_many_lines']->getMessage(),
        );
        self::assertSame(
            Version::Base,
            self::refused(static fn(): TextMerge => TextMerge::of("a\nb", '', '', $lines))->version,
        );
        // The limit passed is the one that was set, whatever it is.
        $three = new Limits()->lines(3)->edits(2);
        self::assertSame(3, self::refused(static fn(): TextMerge => TextMerge::of("a\nb\nc\nd", '', '', $three))->most);
        self::assertSame(2, self::refused(static fn(): TextMerge => TextMerge::of("a\nb\nc\n", '', '', $three))->most);
    }

    /** @return array<string, array{Closure(): mixed, string, string}> */
    public static function explained(): array
    {
        return [
            'too_many_lines' => [
                static fn(): TextMerge => TextMerge::of('', "a\nb\n", '', new Limits()->lines(1)),
                'One of the texts has more lines than this application merges.',
                'Check that it is the text you meant, or raise the limit.',
            ],
            'too_many_edits' => [
                static fn(): TextMerge => TextMerge::of("a\n", "a\n", "b\n", new Limits()->edits(1)),
                'One side differs from the base by more lines than this application merges.',
                'Check that the three texts are versions of one text, or raise the limit.',
            ],
        ];
    }

    /** @param Closure(): mixed $call */
    #[DataProvider('explained')]
    public function testEachRefusalExplainsItselfAsTheCrateDoes(Closure $call, string $means, string $todo): void
    {
        $refused = self::refused($call);
        $code = Code::declare('ACME_E0015', 422, 'No merge', 'Send other texts.', 'https://acme.example/errors');
        $explained = self::explain($refused, $code);

        self::assertSame(
            ['ACME_E0015', 'The texts cannot be merged.', $means, $todo, $refused->getMessage()],
            [$explained->code->code, $explained->what, $explained->means, $explained->todo, $explained->detail()],
        );
    }

    public function testLimitsAreSetByNameAndTheMergesOwnWhereNoneAreGiven(): void
    {
        $limits = new Limits()->lines(3)->edits(5);

        self::assertSame([3, 5], [$limits->mostLines(), $limits->mostEdits()]);
        self::assertSame([3, 7], [$limits->edits(7)->mostLines(), $limits->edits(7)->mostEdits()]);
        self::assertSame("b\n", TextMerge::of("a\n", "b\n", "a\n")->text());
        self::assertSame("b\n", TextMerge::of("a\n", "b\n", "a\n", null)->text());
        self::assertTrue(TextMerge::of('', '', '', new Limits()->lines(0)->edits(0))->clean);
    }

    public function testATextMergeHandsItsPartsAndIsWrittenWithItsLabels(): void
    {
        $merged = TextMerge::of("a\nb\nc\n", "a\nX\nc\n", "a\nY\nc\n");
        $parts = array_map(
            static fn(Hunk $hunk): array => [
                $hunk->clean,
                $hunk->text(),
                $hunk->base(),
                $hunk->ours(),
                $hunk->theirs(),
            ],
            $merged->hunks(),
        );

        self::assertFalse($merged->clean);
        self::assertNull($merged->text());
        self::assertSame(
            [[true, "a\n", null, null, null], [false, null, "b\n", "X\n", "Y\n"], [true, "c\n", null, null, null]],
            $parts,
        );
        self::assertSame(
            "a\n<<<<<<< mine\nX\n=======\nY\n>>>>>>> yours\nc\n",
            $merged->written('mine', 'yours'),
        );
        self::assertSame(
            "a\n<<<<<<< mine\nX\n||||||| before\nb\n=======\nY\n>>>>>>> yours\nc\n",
            $merged->writtenWithBase('mine', 'before', 'yours'),
        );
        // An empty label is a marker alone, and a label is one line.
        self::assertSame(
            "a\n<<<<<<<\nX\n|||||||\nb\n=======\nY\n>>>>>>> yours\nc\n",
            $merged->writtenWithBase('', '', "yours\nmore"),
        );
    }

    public function testATextThatIsNotUtf8IsReadWithEachPieceReplaced(): void
    {
        $merged = TextMerge::of("a\n", "\xFF\n", "a\n");
        $labelled = TextMerge::of('a', 'b', 'c')->written("\xFF", '');

        self::assertSame("\u{FFFD}\n", $merged->text());
        self::assertSame("<<<<<<< \u{FFFD}\nb\n=======\nc\n>>>>>>>\n", $labelled);
    }

    public function testAMergeHandsBackTheValuesItWasHanded(): void
    {
        $value = ['list' => [1, 2.5, 'x', null, true], 'map' => ['b' => 1, 'a' => [false]], 'bytes' => "\xFF\0"];
        $merged = Keyed::merge([], ['key' => $value, 'empty' => []], []);

        self::assertTrue($merged->clean);
        self::assertSame([], $merged->conflicts());
        // The keys are in the order of their bytes, and a map within a value in the order it was
        // written.
        self::assertSame(['empty' => [], 'key' => $value], $merged->merged());
    }

    public function testAKeyIsTheStringPhpWritesItAs(): void
    {
        $merged = Keyed::merge([], [10 => 'a', 9 => 'b', 'x' => 'c', -1 => 'd'], [10 => 'A', "\xFF" => 'e']);

        // "-1" < "10" < "9" < "x" < "\xFF" by their bytes, and a key that reads as an integer is
        // that integer again.
        self::assertSame([-1 => 'd', 9 => 'b', 'x' => 'c', "\xFF" => 'e'], $merged->merged());
        self::assertFalse($merged->clean);
        self::assertSame(
            ['10'],
            array_map(static fn(Conflict $conflict): string => $conflict->key(), $merged->conflicts()),
        );
    }

    public function testAConflictHoldsWhatEachMapHoldsForItsKey(): void
    {
        $merged = Keyed::merge(
            ['edited' => 'a', 'ours-gone' => 'b', 'theirs-gone' => 'c'],
            ['added' => ['x'], 'edited' => 'x', 'theirs-gone' => 'x'],
            ['added' => ['y'], 'edited' => 'y', 'ours-gone' => 'y'],
        );
        $held = array_map(
            static fn(Conflict $conflict): array => [
                $conflict->key(),
                $conflict->kind,
                $conflict->deleted,
                $conflict->base(),
                $conflict->ours(),
                $conflict->theirs(),
            ],
            $merged->conflicts(),
        );

        self::assertSame([], $merged->merged());
        self::assertSame(
            [
                ['added', Kind::BothAdded, null, null, ['x'], ['y']],
                ['edited', Kind::BothEdited, null, 'a', 'x', 'y'],
                ['ours-gone', Kind::EditedAndDeleted, Side::Ours, 'b', null, 'y'],
                ['theirs-gone', Kind::EditedAndDeleted, Side::Theirs, 'c', 'x', null],
            ],
            $held,
        );
    }

    /** @return array<string, array{mixed, mixed, bool}> */
    public static function compared(): array
    {
        return [
            'a map in another order' => [['a' => 1, 'b' => [2]], ['b' => [2], 'a' => 1], true],
            'a list in another order' => [[1, 2], [2, 1], false],
            'a list and a map of its items' => [[1, 2], [1 => 2, 0 => 1], false],
            'maps of other keys' => [['a' => 1], ['b' => 1], false],
            'maps of other values' => [['a' => 1], ['a' => 2], false],
            'a map with a key more' => [['a' => 1], ['a' => 1, 'b' => 2], false],
            'a list with an item more' => [[1], [1, 1], false],
            'an integer and the float it is' => [1, 1.0, false],
            'the same float' => [0.5, 0.5, true],
            'a number and the text it writes' => [1, '1', false],
            'null and false' => [null, false, false],
            'null and null' => [null, null, true],
            'true and false' => [true, false, false],
            'true and true' => [true, true, true],
            'false and false' => [false, false, true],
            'an empty text and null' => ['', null, false],
            'texts of the same bytes' => ["\xFF", "\xFF", true],
            'an empty array and another' => [[], [], true],
        ];
    }

    #[DataProvider('compared')]
    public function testTwoValuesAreTheSameAsJsonHoldsThem(mixed $one, mixed $other, bool $same): void
    {
        // Both sides add the key: the same value is settled, and any other is a conflict.
        self::assertSame($same, Keyed::merge([], ['key' => $one], ['key' => $other])->clean);
        // Theirs changes the key: ours holds what the base does, or changed it too.
        self::assertSame($same, Keyed::merge(['key' => $one], ['key' => $other], ['key' => 'another'])->clean);
    }

    public function testAValueHeldByReferenceIsTheValue(): void
    {
        $text = 'a';
        $ours = ['key' => &$text];

        self::assertSame(['key' => 'a'], Keyed::merge([], $ours, [])->merged());
    }

    /** @return array<string, array{Closure(): mixed, class-string<Throwable>, string}> */
    public static function refusedBefore(): array
    {
        $value = 'a value is null, a boolean, a number, a string or an array of them';
        $deep = 'x';
        for ($depth = 0; $depth <= 128; $depth++) {
            $deep = [$deep];
        }
        $nested = 'x';
        for ($depth = 0; $depth <= 128; $depth++) {
            $nested = ['within' => $nested];
        }
        $apart = 'has a digest for each key it holds, and no other';

        return [
            'an object' => [
                static fn(): Merged => Keyed::merge([], ['key' => new stdClass()], []),
                TypeError::class,
                $value,
            ],
            'an object within a value' => [
                static fn(): Merged => Keyed::merge([], [], ['key' => [[new stdClass()]]]),
                TypeError::class,
                $value,
            ],
            'an object in the base' => [
                static fn(): Merged => Keyed::merge(['key' => new stdClass()], [], []),
                TypeError::class,
                $value,
            ],
            'a value within too many arrays' => [
                static fn(): Merged => Keyed::merge([], ['key' => $deep], []),
                ValueError::class,
                'a value is within at most 128 arrays',
            ],
            'a value within too many maps' => [
                static fn(): Merged => Keyed::merge([], ['key' => $nested], []),
                ValueError::class,
                'a value is within at most 128 arrays',
            ],
            'a digest that is no string' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): Merged => Keyed::digested(['key' => 1], [], [], [], []),
                TypeError::class,
                'a digest is a string',
            ],
            'a digest of ours that is no string' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): Merged => Keyed::digested([], ['key' => 'a'], [], ['key' => null], []),
                TypeError::class,
                'a digest is a string',
            ],
            'a key of ours with no digest' => [
                static fn(): Merged => Keyed::digested([], ['key' => 'a'], [], [], []),
                ValueError::class,
                "ours {$apart}",
            ],
            'a digest of a key ours does not hold' => [
                static fn(): Merged => Keyed::digested([], ['key' => 'a'], [], ['other' => 'a'], []),
                ValueError::class,
                "ours {$apart}",
            ],
            'a digest of a key theirs does not hold' => [
                static fn(): Merged => Keyed::digested([], [], [], [], ['other' => 'a']),
                ValueError::class,
                "theirs {$apart}",
            ],
            'a value judged by its digest that is none' => [
                static fn(): Merged => Keyed::digested([], [], ['key' => new stdClass()], [], ['key' => 'a']),
                TypeError::class,
                $value,
            ],
            'lines below zero' => [
                static fn(): Limits => new Limits()->lines(-1),
                ValueError::class,
                'a limit is a count from 0, not -1',
            ],
            'edits below zero' => [
                static fn(): Limits => new Limits()->edits(-1),
                ValueError::class,
                'a limit is a count from 0, not -1',
            ],
        ];
    }

    /**
     * @param Closure(): mixed $call
     * @param class-string<Throwable> $class
     */
    #[DataProvider('refusedBefore')]
    public function testWhatIsNoValueDigestOrLimitIsRefused(Closure $call, string $class, string $message): void
    {
        $this->expectException($class);
        $this->expectExceptionMessage($message);
        $call();
    }

    public function testAValueWithinAsManyArraysAsAreReadIsMerged(): void
    {
        $deep = 'x';
        $nested = 'x';
        for ($depth = 0; $depth < 128; $depth++) {
            $deep = [$deep];
            $nested = ['within' => $nested];
        }

        self::assertSame(['key' => $deep], Keyed::merge([], ['key' => $deep], [])->merged());
        self::assertSame(['key' => $nested], Keyed::merge([], ['key' => $nested], [])->merged());
    }

    public function testABaseOfDigestsIsJudgedByTheDigestOfEachSide(): void
    {
        $merged = Keyed::digested(
            ['alike' => 'v1', 'apart' => 'v1', 'still' => 'v1', 'gone' => 'v1'],
            ['alike' => ['ours'], 'apart' => 'ours', 'still' => 'kept by ours', 'gone' => 'edited'],
            ['alike' => ['theirs'], 'apart' => 'theirs', 'still' => 'kept by theirs'],
            ['alike' => 'v2', 'apart' => 'v2', 'still' => 'v1', 'gone' => 'v2'],
            ['alike' => 'v2', 'apart' => 'v3', 'still' => 'v1'],
        );
        $held = array_map(
            static fn(Conflict $conflict): array => [
                $conflict->key(),
                $conflict->kind,
                $conflict->deleted,
                $conflict->base(),
                $conflict->ours(),
                $conflict->theirs(),
            ],
            $merged->conflicts(),
        );

        // Where both came to the same digest, and where neither changed it, it is as ours holds it.
        self::assertSame(['alike' => ['ours'], 'still' => 'kept by ours'], $merged->merged());
        self::assertSame(
            [
                ['apart', Kind::BothEdited, null, 'v1', 'ours', 'theirs'],
                ['gone', Kind::EditedAndDeleted, Side::Theirs, 'v1', 'edited', null],
            ],
            $held,
        );
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        $scope = self::class;
        self::assertSame(
            "Call to private Lunarlight\\Merge\\MergeError::__construct() from scope {$scope}",
            self::made(MergeError::class),
        );
        foreach ([Merged::class, Conflict::class, Keyed::class, TextMerge::class, Hunk::class] as $class) {
            self::assertSame('You cannot instantiate this class from PHP.', self::made($class));
        }
    }

    /**
     * `table`, a list of lists of texts as the crate's tables write them.
     *
     * @return list<list<string>>
     */
    private static function pairs(mixed $table): array
    {
        self::assertIsList($table);

        return array_map(static function (mixed $row): array {
            self::assertIsList($row);

            return array_map(static fn(mixed $text): string => \is_string($text) ? $text : self::fail('no text'), $row);
        }, $table);
    }

    /**
     * The refusal `merged` throws.
     *
     * @param Closure(): mixed $merged
     */
    private static function refused(Closure $merged): MergeError
    {
        try {
            $merged();
        } catch (MergeError $refused) {
            return $refused;
        }
        self::fail('nothing was refused');
    }

    /** `error`, explained as the problem `code`, through the interface alone. */
    private static function explain(Explain $error, Code $code): Problem
    {
        return $error->explain($code);
    }

    /** What making an object of `class` from outside the extension throws, by its message. */
    private static function made(string $class): string
    {
        try {
            new $class();
        } catch (Error|Exception $refused) {
            return $refused->getMessage();
        }

        return 'made';
    }
}
