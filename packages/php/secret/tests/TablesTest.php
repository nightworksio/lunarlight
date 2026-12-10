<?php

declare(strict_types=1);

namespace Lunarlight\Secret\Tests;

use Lunarlight\Secret\Internal\Address;
use Lunarlight\Secret\Internal\Names;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\Withholder;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClassConstant;

/**
 * The marker and every list of words are the Rust crate's tables, so the two cannot drift, and
 * a scan for the marker finds what either language took out.
 */
final class TablesTest extends TestCase
{
    /** @return iterable<string, array{string, mixed}> */
    public static function constants(): iterable
    {
        yield 'credential words' => ['CREDENTIAL_WORDS', Withholder::CREDENTIAL_WORDS];
        yield 'account words' => ['ACCOUNT_WORDS', Withholder::ACCOUNT_WORDS];
        yield 'whole words' => ['WHOLE_WORDS', Withholder::WHOLE_WORDS];
        yield 'the JWT rule' => ['JWT', Withholder::JWT];
        yield 'secret headers' => ['SECRET_HEADERS', Names::SECRET_HEADERS];
        yield 'key length' => ['KEY_LENGTH', Address::KEY_LENGTH];
        yield 'redacted' => ['REDACTED', Secret::REDACTED];
        yield 'withheld' => ['REDACTED', Withholder::REDACTED];
        yield 'named' => ['NAMED', new ReflectionClassConstant(Secret::class, 'NAMED')->getValue()];
    }

    #[DataProvider('constants')]
    public function testTheConstantIsTheRustCrates(string $name, mixed $php): void
    {
        self::assertSame(Tables::of('secret')[$name] ?? null, $php);
    }
}
