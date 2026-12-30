<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\MessageFormat\Message;
use Lunarlight\MessageFormat\PluralForms;
use Lunarlight\MessageFormat\Pseudo;
use Lunarlight\Tests\Support\Refusing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * No refusal of `Lunarlight\MessageFormat\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class MessageFormatNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a message that cannot be read' => [static fn(): mixed => Message::parse('{' . self::SECRET)],
            'a message that cannot be written as a pseudo-localised one' => [
                static fn(): mixed => Pseudo::preset('expanded')->write('{' . self::SECRET, 'mf1'),
            ],
            'a message of Laravel that is too long to write' => [
                static fn(): mixed => Pseudo::preset('expanded')->laravel(str_repeat(self::SECRET, 9000)),
            ],
            'a text with a range to keep out of its place' => [
                static fn(): mixed => Pseudo::preset('expanded')->keeping(self::SECRET, [[1, 0]]),
            ],
            'a count that has no form' => [
                static fn(): mixed => PluralForms::parse('nplurals=2; plural=n/0;')->evaluate('1'),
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
