<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Redact\Alike;
use Lunarlight\Redact\Difference;
use Lunarlight\Redact\Gate;
use Lunarlight\Redact\Keys;
use Lunarlight\Redact\Learned;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Reference;
use Lunarlight\Redact\Report;
use Lunarlight\Redact\Rules;
use Lunarlight\Redact\Shape;
use Lunarlight\Redact\Sighting;
use Lunarlight\Redact\Spelling;
use Lunarlight\Redact\TooMany;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Redact\` holds can be printed (AGENTS.md rule 3), as
 * NothingPrintsTest holds every other class the extension registers: each made holding a
 * credential wherever it can hold one, printed every way PHP prints an object and refused by
 * `serialize`. A redactor shows its marker alone, a stream its report, a gate how many secrets
 * it was handed, and values learned the fewest characters they remove one of, how many are many
 * and whether they are told the time; what a redactor took out of a text is a secret that prints
 * nothing, and a difference says where two values differ and never what. The
 * credentials here are made up, and spelled in two halves so that no scanner reads them as real
 * ones.
 */
final class RedactPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of redact the extension registers objects of, as {@see NothingPrintsTest::made()}
     * lists those of the other components.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        return [
            TooMany::class => [static fn(): object => new TooMany(), self::SHOWN],
            'Lunarlight\\Redact\\InvalidRule' => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Redactor(new Rules(shapes: [new Shape('token', '(' . self::SECRET)])),
                ),
                self::SHOWN,
            ],
            'Lunarlight\\Redact\\Leak' => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Gate([self::SECRET])->check(self::SECRET),
                ),
                self::SHOWN,
            ],
            'Lunarlight\\Redact\\Checked' => [
                static fn(): object => new Gate([self::SECRET])->check('nothing to find'),
                self::SHOWN,
            ],
            Keys::class => [static fn(): object => Keys::credentials()->holding(self::SECRET), self::SHOWN],
            Shape::class => [static fn(): object => new Shape('token', self::SECRET), self::SHOWN],
            Rules::class => [
                static fn(): object => new Rules(
                    known: ['token' => self::SECRET],
                    handed: [self::SECRET . '-shown'],
                    marker_key: self::SECRET . self::SECRET,
                ),
                self::SHOWN,
            ],
            Report::class => [static function (): object {
                $report = new Report();
                new Redactor(new Rules(known: ['token' => self::SECRET]))->text('a ' . self::SECRET, $report);

                return $report;
            }, self::SHOWN],
            Redactor::class => [
                static fn(): object => new Redactor(new Rules(known: ['token' => self::SECRET])),
                self::SHOWN,
            ],
            'Lunarlight\\Redact\\Stream' => [static function (): object {
                $stream = new Redactor(new Rules(known: ['token' => self::SECRET]))->stream();
                $stream->push('half of ' . substr(self::SECRET, 0, 12));

                return $stream;
            }, self::SHOWN],
            Sighting::class => [
                static fn(): object => self::present(
                    new Redactor(new Rules(known: [self::SECRET]))->scan('a ' . self::SECRET)[0] ?? null,
                ),
                self::SHOWN,
            ],
            Gate::class => [static fn(): object => new Gate([self::SECRET]), self::SHOWN],
            Alike::class => [static fn(): object => new Alike(true, [32], true), self::SHOWN],
            Difference::class => [
                static fn(): object => self::present(
                    new Alike(true, [32], true)->difference(['token' => self::SECRET], ['token' => 'another']),
                ),
                self::SHOWN,
            ],
            Learned::class => [static fn(): object => self::learned(), self::SHOWN],
            Spelling::class => [null, self::SHOWN],
            Reference::class => [null, self::SHOWN],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string $held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, $held);
    }

    public function testWhatLearnedValuesHandOutPrintsNothing(): void
    {
        $learned = self::learned();
        foreach ([$learned->redactor(), $learned->gate()] as $handed) {
            foreach (Printing::printed($handed) as $printer => $printed) {
                self::assertStringNotContainsString(self::SHOWN, $printed, $printer);
            }
        }
        self::assertSame(['secrets' => null], $learned->gate()->__debugInfo());
    }

    /** Values learned that hold {@see self::SECRET} as a known value, kept, and sent in a text. */
    private static function learned(): Learned
    {
        $learned = new Learned(8, new Rules(known: ['token' => self::SECRET]));
        $learned->keep(new Secret(self::SECRET . '-kept', 'kept'));
        $learned->sent(SecretText::empty()->and('Bearer ')->andSecret(new Secret(self::SECRET . '-sent')));

        return $learned;
    }

    /**
     * `object`, which a test makes sure is there.
     *
     * @template T of object
     *
     * @param ?T $object
     *
     * @return T
     */
    private static function present(?object $object): object
    {
        self::assertNotNull($object);

        return $object;
    }

    public function testWhatARedactorTookOutOfATextIsASecretThatPrintsNothing(): void
    {
        $taken = new Redactor(new Rules(known: ['token' => self::SECRET]))->taken('sent with ' . self::SECRET);
        self::assertCount(1, $taken);
        foreach (Printing::printed($taken[0]) as $printer => $printed) {
            self::assertStringNotContainsString(self::SHOWN, $printed, $printer);
        }
    }
}
