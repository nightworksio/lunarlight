<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\MessageFormat\Formatter;
use Lunarlight\MessageFormat\FunctionError;
use Lunarlight\MessageFormat\Message;
use Lunarlight\MessageFormat\Number;
use Lunarlight\MessageFormat\PluralForms;
use Lunarlight\MessageFormat\PluralRules;
use Lunarlight\MessageFormat\Pseudo;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\MessageFormat\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class MessageFormatPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** A bracket of a pseudo-localised message, which is 16 bytes at most and so shorter than {@see self::SHOWN}. */
    private const string BRACKET = 'n0t-a-bracket';

    /**
     * Every class of `Lunarlight\MessageFormat\` the extension registers objects of, each made
     * holding a credential wherever it can hold one, with the text it holds that nothing may show;
     * or `null` for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        return [
            Number::class => [static fn(): object => new Number('1.50'), self::SHOWN],
            Message::class => [static fn(): object => Message::parse('Hello {$name}'), self::SHOWN],
            Formatter::class => [
                static fn(): object => new Formatter('en', null, ['own' => static fn(): string => self::SECRET]),
                self::SHOWN,
            ],
            FunctionError::class => [static fn(): object => new FunctionError('bad_option'), self::SHOWN],
            'Lunarlight\\MessageFormat\\Formatted' => [
                static fn(): object => new Formatter('en')->format(Message::parse('Hello'), ['name' => self::SECRET]),
                self::SHOWN,
            ],
            PluralRules::class => [static fn(): object => PluralRules::cardinal('en'), self::SHOWN],
            'Lunarlight\\MessageFormat\\Samples' => [
                static fn(): object => PluralRules::cardinal('ru')->samples()['one'],
                self::SHOWN,
            ],
            'Lunarlight\\MessageFormat\\Sample' => [
                static fn(): object => PluralRules::cardinal('ru')->samples()['few']->integers[0],
                self::SHOWN,
            ],
            PluralForms::class => [
                static fn(): object => PluralForms::parse('nplurals=2; plural=n != 1;'),
                self::SHOWN,
            ],
            'Lunarlight\\MessageFormat\\Unreadable' => [
                static fn(): object => Printing::thrown(static fn(): mixed => Message::parse('{' . self::SECRET)),
                self::SHOWN,
            ],
            'Lunarlight\\MessageFormat\\Unevaluable' => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => PluralForms::parse('nplurals=2; plural=n/0;')->evaluate('1'),
                ),
                self::SHOWN,
            ],
            Pseudo::class => [
                static fn(): object => new Pseudo(true, 40, self::BRACKET, self::BRACKET),
                self::BRACKET,
            ],
            'Lunarlight\\MessageFormat\\PseudoRefused' => [
                static fn(): object => Printing::thrown(static fn(): mixed => new Pseudo(true, 0, self::SECRET, '')),
                self::SHOWN,
            ],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string $held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, $held);
    }
}
