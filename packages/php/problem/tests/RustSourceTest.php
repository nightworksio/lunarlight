<?php

declare(strict_types=1);

namespace Lunarlight\Problem\Tests;

use Lunarlight\Problem\Index;
use Lunarlight\Tools\RustConstants;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/** Every list of words is the Rust crate's, so the two cannot drift. */
final class RustSourceTest extends TestCase
{
    /** @return iterable<string, array{string, string, list<string|int>}> */
    public static function constants(): iterable
    {
        yield 'version' => ['crates/lunarlight-problem/src/index.rs', 'VERSION', [Index::VERSION]];
    }

    /** @param list<string|int> $php */
    #[DataProvider('constants')]
    public function testTheConstantIsTheRustCrates(string $path, string $name, array $php): void
    {
        self::assertSame(RustConstants::in($path, $name), $php);
    }
}
