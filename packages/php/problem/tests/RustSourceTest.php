<?php

declare(strict_types=1);

namespace Lunarlight\Problem\Tests;

use Lunarlight\Problem\Index;
use Lunarlight\Problem\Internal\Address;
use Lunarlight\Problem\Internal\Names;
use Lunarlight\Problem\Withholder;
use Lunarlight\Tools\RustConstants;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/** Every list of words is the Rust crate's, so the two cannot drift. */
final class RustSourceTest extends TestCase
{
    /** @return iterable<string, array{string, string, list<string|int>}> */
    public static function constants(): iterable
    {
        $withheld = 'crates/lunarlight-secret/src/withheld';
        yield 'key markers' => ["{$withheld}/names.rs", 'KEY_MARKERS', Names::KEY_MARKERS];
        yield 'account markers' => ["{$withheld}/names.rs", 'ACCOUNT_MARKERS', Names::ACCOUNT_MARKERS];
        yield 'secret words' => ["{$withheld}/names.rs", 'SECRET_WORDS', Names::SECRET_WORDS];
        yield 'secret headers' => ["{$withheld}/names.rs", 'SECRET_HEADERS', Names::SECRET_HEADERS];
        yield 'key length' => ["{$withheld}/address.rs", 'KEY_LENGTH', [Address::KEY_LENGTH]];
        yield 'redacted' => ['crates/lunarlight-secret/src/secret.rs', 'REDACTED', [Withholder::REDACTED]];
        yield 'version' => ['crates/lunarlight-problem/src/index.rs', 'VERSION', [Index::VERSION]];
    }

    /** @param list<string|int> $php */
    #[DataProvider('constants')]
    public function testTheConstantIsTheRustCrates(string $path, string $name, array $php): void
    {
        self::assertSame(RustConstants::in($path, $name), $php);
    }
}
