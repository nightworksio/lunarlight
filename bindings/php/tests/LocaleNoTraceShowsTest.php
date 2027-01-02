<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Locale\Range;
use Lunarlight\Locale\Spelling;
use Lunarlight\Locale\Tag;
use Lunarlight\Locale\TagError;
use Lunarlight\Tests\Support\Refusing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * No trace of a refusal of `Lunarlight\Locale\` shows what it was handed (AGENTS.md rule 3), nor
 * do the arguments of the extension's frames in it, as {@see Refusing::tracesNothing()} reads them.
 * Its message quotes the part of the tag that is wrong, escaped and of a tag's length at most: the
 * exception ADR-0008 makes for `locale`. What the refusal says in no language, which is what goes
 * on to others, keeps that part private. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class LocaleNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a text that is no tag' => [static fn(): mixed => Tag::parse(self::SECRET)],
            'a text that is no range' => [static fn(): mixed => Range::parse(self::SECRET)],
            'a text in no spelling' => [static fn(): mixed => Spelling::cases()[0]->read(self::SECRET)],
            'a text in none of the spellings' => [static fn(): mixed => Spelling::readAny(self::SECRET)],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('refusals')]
    public function testNoTraceShowsWhatItWasHanded(Closure $refused): void
    {
        $thrown = Refusing::tracesNothing($refused, self::SECRET, self::SHOWN);

        self::assertInstanceOf(TagError::class, $thrown);
        $said = $thrown->said();
        self::assertNotNull($said);
        self::assertSame([null], array_values($said['arguments']));
    }
}
