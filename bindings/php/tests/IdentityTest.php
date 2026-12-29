<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Ip\Address;
use Lunarlight\Secret\Secret;
use Lunarlight\Token;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Two objects of the extension are equal only where they are one object. An object keeps its state
 * in Rust, which its properties do not show in full, so a compare of what they show would find two
 * different secrets or addresses equal, and a check written with `==` or `in_array` would pass for
 * any of them. Every class the extension registers is walked here, as
 * {@see NothingPrintsTest::everyClass()} lists them, so a class it adds is held to it at once.
 *
 * The formatter writes `==` as `===`, so PHP's loose compare is asked here through `in_array`
 * without its strict flag, which answers by it, and `<=>`, which answers what it compared.
 */
final class IdentityTest extends TestCase
{
    /** @return array<string, array{Closure(): object}> */
    public static function made(): array
    {
        $made = [];
        foreach (NothingPrintsTest::everyClass() as $class => $row) {
            if ($row[0] instanceof Closure) {
                $made[$class] = [$row[0]];
            }
        }
        // The rows of these two hand out the one object whose text they look for, so each is made
        // anew here.
        $key = new SharedKey(random_bytes(32));
        $made[Token\Minted::class] = [
            static fn(): object => Token\Signing::hmac('a', $key)->mint(new Token\Mint('invite', 60)),
        ];
        $made[Token\MintedCode::class] = [
            static fn(): object => new Token\Codes($key)->mint('sign-in', 'ada'),
        ];

        return $made;
    }

    /** @param Closure(): object $made */
    #[DataProvider('made')]
    public function testTwoObjectsOfAClassAreEqualOnlyWhereTheyAreOne(Closure $made): void
    {
        $one = $made();
        $other = $made();
        self::assertNotSame($one, $other);
        self::assertFalse(self::equal($one, $other));
        self::assertFalse(self::equal($other, $one));
        self::assertFalse($one < $other);
        self::assertFalse($one > $other);
        self::assertSame(1, $one <=> $other);
        self::assertTrue(self::equal($one, $one));
        self::assertSame(0, $one <=> $one);
    }

    public function testTwoSecretsAreNeverEqualWhateverTheyHold(): void
    {
        $right = Secret::of('right');
        $wrong = Secret::of('wrong');
        self::assertFalse(self::equal($right, $wrong));
        self::assertFalse(self::equal(Secret::named('API', 'a'), Secret::named('API', 'b')));
        // The same value is no more equal: whether two hold the same is asked of `sameAs`.
        $again = Secret::of('right');
        self::assertFalse(self::equal($right, $again));
        self::assertTrue($right->sameAs($again));
        self::assertTrue(self::equal($right, $right));
        // @phpstan-ignore function.strict (the loose search is what is tested)
        self::assertFalse(\in_array($right, [$wrong, $again], false));
    }

    public function testTwoAddressesAreNeverEqualWhateverTheyAre(): void
    {
        $peer = Address::read('10.0.0.1');
        $trusted = [Address::read('8.8.8.8'), Address::read('10.0.0.1')];
        self::assertFalse(self::equal($peer, $trusted[0]));
        // The same address is no more equal: whether two are the same is asked of `same`.
        self::assertFalse(self::equal($peer, $trusted[1]));
        self::assertTrue($peer->same($trusted[1]));
        // @phpstan-ignore function.strict (the loose search is what is tested)
        self::assertFalse(\in_array($peer, $trusted, false));
        // @phpstan-ignore function.strict (the loose search is what is tested)
        self::assertTrue(\in_array($peer, [...$trusted, $peer], false));
    }

    /** An object compared with a value that is no object is compared as PHP compares any object with it. */
    public function testAnObjectAndAValueThatIsNoObjectAreComparedAsPhpComparesThem(): void
    {
        $address = Address::read('10.0.0.1');
        self::assertTrue(self::equal($address, '10.0.0.1'));
        self::assertTrue(self::equal('10.0.0.1', $address));
        self::assertSame(0, $address <=> '10.0.0.1');
        self::assertFalse(self::equal($address, '8.8.8.8'));
        self::assertTrue(self::equal($address, true));
        self::assertFalse(self::equal($address, null));
    }

    /** Whether PHP's `==` holds of the two. */
    private static function equal(mixed $one, mixed $other): bool
    {
        // @phpstan-ignore function.strict (the loose compare is what is tested)
        return \in_array($one, [$other], false);
    }
}
