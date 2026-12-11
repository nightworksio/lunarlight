<?php

declare(strict_types=1);

namespace Lunarlight\Ci\Tests;

use Lunarlight\Ci\Ci;
use Lunarlight\Ci\IdToken;
use Lunarlight\Ci\IdTokenKind;
use Lunarlight\Ci\Workflow\UsesKind;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\TestCase;

/** What is written in two languages is the same in both: the Rust crate's tables say what it is. */
final class TablesTest extends TestCase
{
    public function testTheVariablesAndTheBoundsAreTheCrates(): void
    {
        self::assertSame(
            [
                'AZURE_ACCESS_TOKEN' => IdToken::AZURE_ACCESS_TOKEN,
                'AZURE_API_VERSION' => IdToken::AZURE_API_VERSION,
                'AZURE_REQUEST_URL' => IdToken::AZURE_REQUEST_URL,
                'AZURE_SERVICE_CONNECTION' => IdToken::AZURE_SERVICE_CONNECTION,
                'BITBUCKET_TOKEN' => IdToken::BITBUCKET_TOKEN,
                'CIRCLECI_TOKENS' => IdToken::CIRCLECI_TOKENS,
                'GITHUB_REQUEST_TOKEN' => IdToken::GITHUB_REQUEST_TOKEN,
                'GITHUB_REQUEST_URL' => IdToken::GITHUB_REQUEST_URL,
                'MOST_ID_TOKEN_ANSWER_BYTES' => IdToken::MOST_ANSWER_BYTES,
                'MOST_ID_TOKEN_BYTES' => IdToken::MOST_BYTES,
            ],
            array_diff_key(Tables::of('ci'), ['CIS' => true, 'ID_TOKEN_KINDS' => true, 'USES_KINDS' => true]),
        );
    }

    /** Each CI, kind and refusal in the order Rust declares them, named and said as Rust names and says them. */
    public function testEveryCiAndEveryKindIsTheCrates(): void
    {
        $tables = Tables::of('ci');
        self::assertSame(
            $tables['CIS'] ?? null,
            array_map(static fn(Ci $ci): array => [$ci->value, $ci->title()], Ci::cases()),
        );
        // `bad_token`, a token a header cannot carry as it is written, is the crate's alone: this
        // package does not check one.
        $kinds = $tables['ID_TOKEN_KINDS'] ?? null;
        self::assertIsArray($kinds);
        self::assertSame(
            array_values(array_filter($kinds, static fn(mixed $kind): bool => $kind !== 'bad_token')),
            array_map(static fn(IdTokenKind $kind): string => $kind->value, IdTokenKind::cases()),
        );
        self::assertSame(
            $tables['USES_KINDS'] ?? null,
            array_map(static fn(UsesKind $kind): array => [$kind->value, $kind->says()], UsesKind::cases()),
        );
    }
}
