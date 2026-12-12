<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use LogicException;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Runs every vector of one component. The extension's runner of each component extends it and
 * says how a vector is answered by the native classes. It reads all of an input, whatever the
 * answer is: what it leaves alone it does not know, and that fails.
 */
abstract class VectorsTestCase extends TestCase
{
    /** The directory below `vectors/`. */
    protected const string COMPONENT = '';

    /**
     * `{ "ok": … }` or `{ "error": … }`, as the component's vectors say.
     *
     * @return array<string, mixed>
     */
    abstract protected function answer(Input $input): array;

    /**
     * The cases the runner passes over, by the start of their paths: the kinds the code it runs
     * does not answer. Each is named, so the list empties as that code goes.
     *
     * @var list<string>
     */
    protected const array PASSED_OVER = [];

    /** @return array<string, array{string}> */
    public static function vectors(): array
    {
        $cases = Vector::paths(static::COMPONENT);
        foreach (static::PASSED_OVER as $start) {
            // A start no case has passes nothing over, and would stay on the list for ever.
            if (self::starting(array_keys($cases), $start) === []) {
                throw new LogicException(static::COMPONENT . " has no case that starts with {$start}");
            }
        }

        return array_filter(
            $cases,
            static fn(string $case): bool => array_filter(
                static::PASSED_OVER,
                static fn(string $start): bool => str_starts_with($case, $start),
            ) === [],
            ARRAY_FILTER_USE_KEY,
        );
    }

    /**
     * The cases of `cases` that start with `start`.
     *
     * @param list<string> $cases
     * @return list<string>
     */
    private static function starting(array $cases, string $start): array
    {
        return array_values(array_filter($cases, static fn(string $case): bool => str_starts_with($case, $start)));
    }

    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $vector = Vector::read($path);
        $expected = Vector::json($vector->expect);
        $answered = Vector::json($this->answer($vector->input));

        // Compared whole and at once, and where they differ, only the first place they differ is
        // said: PHPUnit writes out both sides of a failed assertSame and diffs them line by line,
        // which for an answer of thousands of lines takes minutes, and a run for each mutant is
        // to fail, not stop.
        self::assertTrue(
            $expected === $answered,
            $expected === $answered ? '' : "{$path}: " . Vector::difference($expected, $answered),
        );
        self::assertSame([], $vector->input->unread(), 'the runner does not know how to read all of it');
    }
}
