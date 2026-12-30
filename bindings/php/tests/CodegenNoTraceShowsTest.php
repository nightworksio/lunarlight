<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Codegen;
use Lunarlight\Tests\Support\Refusing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use stdClass;

/**
 * No refusal of `Lunarlight\Codegen\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class CodegenNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'documents that are no schema' => [
                static fn(): mixed => new Codegen\Generator(Codegen\Language::Php)->files(['' => self::SECRET]),
            ],
            'a model of documents that are no schema' => [
                static fn(): mixed => new Codegen\Model(['' => self::SECRET]),
            ],
            'a file of a schema not read back' => [
                static fn(): mixed => new Codegen\Generator(Codegen\Language::Php)->kept(
                    ['' => '{"type": "object", "description": "' . self::SECRET . '", "properties": {"a": {}}}'],
                    static fn(): string => 'not read',
                ),
            ],
            'a literal of no style' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Codegen\Language::Php->literal(self::SECRET, new stdClass()),
            ],
            'a name of no casing' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Codegen\Language::Php->identifier(self::SECRET, 'snake', Codegen\Place::Type),
            ],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('refusals')]
    public function testNoTraceShowsWhatItWasHanded(Closure $refused): void
    {
        Refusing::showsNothing($refused, self::SECRET, self::SHOWN);
    }
}
