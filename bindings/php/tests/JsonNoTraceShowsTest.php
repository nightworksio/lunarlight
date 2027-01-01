<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Json;
use Lunarlight\Tests\Support\Refusing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * No refusal of `Lunarlight\Json\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class JsonNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a document that is no JSON' => [static fn(): mixed => Json\Json::parse('{"' . self::SECRET)],
            'a list that does not end' => [
                static fn(): mixed => Json\Json::itemised('[{"' . self::SECRET, []),
            ],
            'a pointer that is no pointer' => [static fn(): mixed => Json\Pointer::parse(self::SECRET)],
            'a member added to no object' => [
                static fn(): mixed => Json\Json::parse('[]')
                    ->insert([], self::SECRET, Json\NewValue::string(self::SECRET)),
            ],
            'a raw value that is no JSON' => [
                static fn(): mixed => Json\Json::parse('[1]')->set([0], Json\NewValue::raw(self::SECRET)),
            ],
            'changes to a text they do not fit' => [
                static fn(): mixed => Json\Json::parse('[1]')->set([0], Json\NewValue::string(self::SECRET))
                    ->apply(''),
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
