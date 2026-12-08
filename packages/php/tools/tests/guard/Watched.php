<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests\Guard;

use Lunarlight\Tools\Reached;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * What `ReachedTest` has PHPUnit run under `Guard\Watch`: vectors that pass, one that fails,
 * and a test that answers no vector. It is no test of the tools, so its name does not end
 * as theirs do.
 */
final class Watched extends TestCase
{
    /** @return array<string, array{bool}> */
    public static function vectors(): array
    {
        return ['first/passes' => [true], 'second/fails' => [false], 'third/passes' => [true]];
    }

    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(bool $right): void
    {
        self::assertSame(['native' => 0, 'own' => 0], Reached::between('Tools', [], []));
        self::assertTrue($right);
    }

    public function testThisAnswersNoVector(): void
    {
        self::assertSame(
            ['native' => 1, 'own' => 0],
            Reached::between('Tools', [], ['Lunarlight\\Native\\Tools\\Any::thing' => 1]),
        );
    }
}
