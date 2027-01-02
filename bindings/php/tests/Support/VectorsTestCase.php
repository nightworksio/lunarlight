<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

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
     * Every vector of the component the extension answers. What it passes over is marked in
     * `vectors/` alone, by a `CRATE-ONLY.md` or a `PASSED-OVER-BY-PHP.md` the table of
     * `lunarlight-arch` names, so no runner keeps a list of its own.
     *
     * @return array<string, array{string}>
     */
    public static function vectors(): array
    {
        return Vector::paths(static::COMPONENT);
    }

    /** What `expected`, what a vector expects, is of the extension: the same, but where its component says. */
    protected function wanted(mixed $expected): mixed
    {
        return $expected;
    }

    /**
     * A refusal as a vector writes one: its kind, and beside it the byte and the line it is at, each
     * left out where it is at none.
     *
     * @return array<string, int|string>
     */
    final protected static function refusedAt(string $kind, ?int $at, ?int $line): array
    {
        $places = ['at' => $at, 'line' => $line];

        return ['error' => $kind, ...array_filter($places, static fn(?int $place): bool => $place !== null)];
    }

    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $vector = Vector::read($path);
        $expected = Vector::json($this->wanted($vector->expect));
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
