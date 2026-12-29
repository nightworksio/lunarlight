<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Merge\Conflict;
use Lunarlight\Merge\Hunk;
use Lunarlight\Merge\Keyed;
use Lunarlight\Merge\Kind;
use Lunarlight\Merge\Limits;
use Lunarlight\Merge\MergeError;
use Lunarlight\Merge\Side;
use Lunarlight\Merge\TextMerge;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Tables;
use Lunarlight\Tests\Support\VectorsTestCase;
use RuntimeException;
use stdClass;

/**
 * Every vector under `vectors/merge/`, answered by the extension's classes as the crate's own runner
 * answers it. A case's kind is told by its directories, `keyed/` and `text/`; the shapes are written
 * at the head of `crates/lunarlight-merge/tests/vectors.rs`.
 */
final class MergeVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'merge';

    /** The largest integer every language reads as itself. */
    private const int EXACT = 9_007_199_254_740_991;

    protected function answer(Input $input): array
    {
        $case = (string) $this->dataName();

        return match (true) {
            str_starts_with($case, 'keyed/') => ['ok' => self::keyed($input)],
            str_starts_with($case, 'text/') => self::text($input),
            default => throw new RuntimeException("no kind of case {$case}"),
        };
    }

    /** @return array<string, mixed> */
    private static function keyed(Input $input): array
    {
        $base = self::map($input->any('base'));
        $ours = self::map($input->any('ours'));
        $theirs = self::map($input->any('theirs'));
        $merged = match ($input->maybe('judge') ?? 'equal') {
            'equal' => Keyed::merge(
                self::asWritten($base),
                self::asWritten($ours),
                self::asWritten($theirs),
            ),
            'digest' => Keyed::digested(
                self::held($base),
                $ours,
                $theirs,
                self::digests($ours),
                self::digests($theirs),
            ),
            default => throw new RuntimeException('no judge this runner knows'),
        };
        if ($merged->clean !== ($merged->conflicts() === [])) {
            throw new RuntimeException('a merge is clean where it has no conflict, and only there');
        }

        return [
            // An array with no key is a list to JSON, and a map with none is an object.
            'merged' => (object) $merged->merged(),
            'conflicts' => array_map(self::conflict(...), $merged->conflicts()),
        ];
    }

    /**
     * `side`, refused where it holds a number not every language reads as written: the `equal`
     * judge compares a number as it is written, and a float or an integer past 2^53 - 1 in size is
     * one value in one language and two in another (`1` and `1.0`), so the corpus keeps them out.
     *
     * @param array<array-key, mixed> $side
     * @return array<array-key, mixed>
     */
    private static function asWritten(array $side): array
    {
        array_walk_recursive($side, static function (mixed $value): void {
            if (\is_float($value) || (\is_int($value) && abs($value) > self::EXACT)) {
                throw new RuntimeException(
                    var_export($value, true) . ' is kept out of the corpus: only an integer of at most '
                    . '2^53 - 1 in size is compared alike in every language',
                );
            }
        });

        return $side;
    }

    /**
     * The map a vector writes as an object, and every object within it as the array PHP holds a
     * map as.
     *
     * @return array<array-key, mixed>
     */
    private static function map(mixed $object): array
    {
        if (!$object instanceof stdClass) {
            throw new RuntimeException('a map is an object of its keys');
        }

        return array_map(self::value(...), (array) $object);
    }

    private static function value(mixed $value): mixed
    {
        return match (true) {
            $value instanceof stdClass => self::map($value),
            \is_array($value) => array_map(self::value(...), $value),
            default => $value,
        };
    }

    /**
     * The digest of each value of `side`, the one the crate's tables name: a text up to its first
     * cut, or all of it where it has none. It stands for a digest somebody keeps.
     *
     * @param array<array-key, mixed> $side
     * @return array<array-key, string>
     */
    private static function digests(array $side): array
    {
        $tables = Tables::of('merge');
        $cut = $tables['DIGEST_CUT'];
        if ($tables['DIGEST'] !== 'first-word' || !\is_string($cut) || $cut === '') {
            throw new RuntimeException('the digest of the vectors is first-word, cut at a text');
        }

        return array_map(
            static fn(mixed $value): string => \is_string($value)
                ? explode($cut, $value, 2)[0]
                : throw new RuntimeException('a value judged by its digest is a text'),
            $side,
        );
    }

    /**
     * The digest `base` holds for each key, where a merge is judged by digests: a text each.
     *
     * @param array<array-key, mixed> $base
     * @return array<array-key, string>
     */
    private static function held(array $base): array
    {
        return array_map(
            static fn(mixed $digest): string => \is_string($digest)
                ? $digest
                : throw new RuntimeException('a base judged by digests holds a text for each key'),
            $base,
        );
    }

    /**
     * A conflict as a vector writes it: what each map holds for the key, each left out where its
     * map holds nothing, which the kind tells.
     *
     * @return array<string, mixed>
     */
    private static function conflict(Conflict $conflict): array
    {
        $answer = ['key' => $conflict->key(), 'kind' => $conflict->kind->value];
        if ($conflict->deleted !== null) {
            $answer['deleted'] = $conflict->deleted->value;
        }
        if ($conflict->kind !== Kind::BothAdded) {
            $answer['base'] = $conflict->base();
        }
        if ($conflict->deleted !== Side::Ours) {
            $answer['ours'] = $conflict->ours();
        }
        if ($conflict->deleted !== Side::Theirs) {
            $answer['theirs'] = $conflict->theirs();
        }

        return $answer;
    }

    /** @return array<string, mixed> */
    private static function text(Input $input): array
    {
        $bounds = $input->object('limits');
        $limits = new Limits();
        $limits = $bounds->has('lines') ? $limits->lines($bounds->number('lines')) : $limits;
        $limits = $bounds->has('edits') ? $limits->edits($bounds->number('edits')) : $limits;
        try {
            $merged = TextMerge::of($input->text('base'), $input->text('ours'), $input->text('theirs'), $limits);
        } catch (MergeError $refused) {
            return ['error' => $refused->kind(), 'version' => $refused->version->value];
        }
        if (($merged->text() !== null) !== $merged->clean) {
            throw new RuntimeException('a merge is a text where it is clean, and only there');
        }
        $markers = $input->has('markers') ? $input->object('markers') : null;
        $ours = $markers?->maybe('ours') ?? 'ours';
        $theirs = $markers?->maybe('theirs') ?? 'theirs';
        $base = $markers?->maybe('base');

        return ['ok' => [
            'clean' => $merged->clean,
            'hunks' => array_map(self::hunk(...), $merged->hunks()),
            'written' => $base === null
                ? $merged->written($ours, $theirs)
                : $merged->writtenWithBase($ours, $base, $theirs),
        ]];
    }

    /** @return array<string, ?string> */
    private static function hunk(Hunk $hunk): array
    {
        return $hunk->clean
            ? ['clean' => $hunk->text()]
            : ['base' => $hunk->base(), 'ours' => $hunk->ours(), 'theirs' => $hunk->theirs()];
    }

    public function testAnIntegerAsLargeAsEveryLanguageReadsIsCompared(): void
    {
        $side = ['k' => [self::EXACT, -self::EXACT, 0, '1.0', true, null]];

        self::assertSame($side, self::asWritten($side));
    }

    public function testAFloatIsKeptOutOfTheCorpus(): void
    {
        $this->expectExceptionMessage('1.0 is kept out of the corpus');
        self::asWritten(['k' => ['j' => 1.0]]);
    }

    public function testAnIntegerPastWhatEveryLanguageReadsIsKeptOut(): void
    {
        $this->expectExceptionMessage('9007199254740992 is kept out of the corpus');
        self::asWritten(['k' => self::EXACT + 1]);
    }

    public function testANegativeIntegerPastWhatEveryLanguageReadsIsKeptOut(): void
    {
        $this->expectExceptionMessage('-9007199254740992 is kept out of the corpus');
        self::asWritten([[-self::EXACT - 1]]);
    }
}
