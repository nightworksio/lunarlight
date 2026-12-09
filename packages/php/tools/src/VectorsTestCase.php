<?php

declare(strict_types=1);

namespace Lunarlight\Tools;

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

    /** @return array<string, array{string}> */
    public static function vectors(): array
    {
        return Vector::paths(static::COMPONENT);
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
