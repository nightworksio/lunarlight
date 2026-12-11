<?php

declare(strict_types=1);

namespace Lunarlight\Tools;

use LogicException;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Runs every vector of one component. A package extends it as its `VectorsTest`
 * and says how a vector is answered. It reads all of an input, whatever the answer
 * is: what it leaves alone it does not know, and that fails.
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
     * The cases the package passes over, by the start of their paths: the kinds its own code does
     * not answer, which the extension answers where it carries the component, and no PHP engine
     * answers where it does not. Each is named, so the list empties as the package goes.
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
     * Every case the runner answers, whichever of its providers hands it over: `vectors`, unless
     * a runner answers some of its cases through a provider of their own. What a guard asks
     * each run to have answered.
     *
     * @return list<string>
     */
    public static function allAnswered(): array
    {
        return array_map(strval(...), array_keys(static::vectors()));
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

    /**
     * The first directory of the case this test runs, which says what kind of case it is where
     * the component's kinds are told by directories.
     */
    protected function kind(): string
    {
        $path = $this->providedData()[0] ?? null;

        return Vector::kindOf(static::COMPONENT, \is_string($path) ? $path : '');
    }

    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $vector = Vector::read($path);

        self::assertSame(Vector::json($vector->expect), Vector::json($this->answer($vector->input)));
        self::assertSame([], $vector->input->unread(), 'the runner does not know how to read all of it');
    }
}
