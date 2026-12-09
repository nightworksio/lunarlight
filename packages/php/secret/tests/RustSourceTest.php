<?php

declare(strict_types=1);

namespace Lunarlight\Secret\Tests;

use Lunarlight\Secret\Internal\Address;
use Lunarlight\Secret\Internal\Names;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\Withholder;
use Lunarlight\Tools\RustConstants;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClassConstant;

/**
 * The marker and every list of words are the Rust crate's, so the two cannot drift, and a scan
 * for the marker finds what either language took out.
 */
final class RustSourceTest extends TestCase
{
    private const string SOURCE = 'crates/lunarlight-secret/src/secret.rs';

    public function testTheMarkerIsTheRustCrates(): void
    {
        self::assertSame(RustConstants::in(self::SOURCE, 'REDACTED'), [Secret::REDACTED]);
        self::assertSame(
            RustConstants::in(self::SOURCE, 'NAMED'),
            [(new ReflectionClassConstant(Secret::class, 'NAMED'))->getValue()],
        );
    }

    /** @return iterable<string, array{string, string, list<string|int>}> */
    public static function constants(): iterable
    {
        $withheld = 'crates/lunarlight-secret/src/withheld';
        yield 'credential words' => ["{$withheld}/names.rs", 'CREDENTIAL_WORDS', Withholder::CREDENTIAL_WORDS];
        yield 'account words' => ["{$withheld}/names.rs", 'ACCOUNT_WORDS', Withholder::ACCOUNT_WORDS];
        yield 'whole words' => ["{$withheld}/names.rs", 'WHOLE_WORDS', Withholder::WHOLE_WORDS];
        yield 'secret headers' => ["{$withheld}/names.rs", 'SECRET_HEADERS', Names::SECRET_HEADERS];
        yield 'key length' => ["{$withheld}/address.rs", 'KEY_LENGTH', [Address::KEY_LENGTH]];
        yield 'redacted' => [self::SOURCE, 'REDACTED', [Withholder::REDACTED]];
    }

    /** @param list<string|int> $php */
    #[DataProvider('constants')]
    public function testTheConstantIsTheRustCrates(string $path, string $name, array $php): void
    {
        self::assertSame(RustConstants::in($path, $name), $php);
    }
}
