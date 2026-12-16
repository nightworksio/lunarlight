<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Crypto;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Crypto\` holds can be printed (AGENTS.md rule 3), as
 * NothingPrintsTest holds every other class the extension registers: each made holding a
 * credential wherever it can hold one, printed every way PHP prints an object and refused by
 * `serialize`. A key shows its redaction alone. The credentials here are made up, and spelled in
 * two halves so that no scanner reads them as real ones.
 */
final class CryptoPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of crypto the extension registers objects of, as {@see NothingPrintsTest::made()}
     * lists those of the other components.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        return [
            // A key is held as a secret, which a dump shows redacted; parts are behind a digest, and
            // a digest is of what it was taken of.
            Crypto\SharedKey::class => [
                static fn(): object => new Crypto\SharedKey(self::SECRET, 'RECORD_KEY'),
                self::SHOWN,
            ],
            Crypto\KeyError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Crypto\SharedKey::of(new Secret('', 'RECORD_KEY')),
                ),
                self::SHOWN,
            ],
            Crypto\Parts::class => [
                static fn(): object => new Crypto\Parts(Crypto\Framing::Netstring, 'app/key/1')->part(self::SECRET),
                self::SHOWN,
            ],
            Crypto\Digest::class => [static fn(): object => Crypto\Digest::of(self::SECRET), self::SHOWN],
            Crypto\Bucket::class => [null, self::SHOWN],
            Crypto\Encoding::class => [null, self::SHOWN],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string $held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, $held);
    }
}
