<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Egress\Inward;
use Lunarlight\Egress\InwardKind;
use Lunarlight\Egress\Outward;
use Lunarlight\Egress\Policy;
use Lunarlight\Ip\Address;
use Lunarlight\Socket\Dial;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionMethod;
use RuntimeException;
use TypeError;

/**
 * A dial a policy judges for the application's own client, past what the vectors under
 * `vectors/egress/dial/` ask: how the name is looked up, what a lookup may answer, and what is
 * thrown where it fails. No name here is under `example.com`, which is a special-use name, refused
 * before it is looked up.
 */
final class EgressDialingTest extends TestCase
{
    public function testAClientIsPinnedToTheAddressesThatWereJudged(): void
    {
        $asked = [];
        $lookup = static function (string $host) use (&$asked): array {
            $asked[] = $host;

            return ['192.88.99.10', '2000::7'];
        };
        $dial = Dial::tls('hooks.out-there', 443);
        $judged = new Policy()->dialing($dial, $lookup);
        $addresses = implode(',', $judged->addresses ?? []);
        $pinned = "{$judged->host}:{$judged->port}:{$addresses}";

        self::assertSame('hooks.out-there:443:192.88.99.10,2000::7', $pinned);
        self::assertSame(['hooks.out-there'], $asked);
        self::assertNull($dial->addresses, 'the dial handed over is left as it was');
    }

    public function testANameThatLeadsInwardIsRefused(): void
    {
        $refused = Printing::thrown(
            static fn(): Dial => new Policy()->dialing(
                Dial::tls('hooks.out-there', 443),
                static fn(): array => ['192.88.99.10', '10.0.0.5'],
            ),
        );

        self::assertInstanceOf(Inward::class, $refused);
        self::assertSame(InwardKind::Internal, $refused->reason);
        self::assertSame(InwardKind::Internal, $refused->reason());
        self::assertSame('internal', $refused->kind());
        self::assertNull($refused->misdirected());
        self::assertNull($refused->getPrevious());
        self::assertStringNotContainsString('10.0.0.5', $refused->getMessage());
    }

    public function testPhpLooksTheNameUpWhereNoLookupIsGiven(): void
    {
        $policy = new Policy()->specialUseLookedUp();
        // No name under `invalid` is ever found (RFC 6761).
        $dial = Dial::tls('hooks.invalid', 443);
        $calls = [
            static fn(): Dial => $policy->dialing($dial),
            static fn(): Dial => $policy->dialing($dial, null),
        ];
        foreach ($calls as $made) {
            $refused = Printing::thrown($made);

            self::assertInstanceOf(Inward::class, $refused);
            self::assertSame(InwardKind::Unresolved, $refused->reason);
        }
    }

    public function testWhatALookupThrowsIsBeforeTheRefusal(): void
    {
        $failed = new RuntimeException('no nameserver answers');
        $refused = Printing::thrown(
            static fn(): Dial => new Policy()->dialing(
                Dial::tls('hooks.out-there', 443),
                static fn(): array => throw $failed,
            ),
        );

        self::assertInstanceOf(Inward::class, $refused);
        self::assertSame(InwardKind::Unresolved, $refused->reason);
        self::assertSame($failed, $refused->getPrevious());
    }

    /** @return array<string, array{mixed}> */
    public static function noAddresses(): array
    {
        return [
            'nothing' => [null],
            'one address alone' => ['192.88.99.10'],
            'an address that is no text' => [[Address::read('192.88.99.10')]],
            'a text that is no address' => [['192.88.99.10', 'hooks.out-there']],
        ];
    }

    #[DataProvider('noAddresses')]
    public function testALookupAnswersAddressesOrFalse(mixed $answered): void
    {
        $method = new ReflectionMethod(Policy::class, 'dialing');

        $this->expectException(TypeError::class);
        $this->expectExceptionMessage('a lookup answers false, or a list of addresses, each as a text');

        $method->invoke(new Policy(), Dial::tls('hooks.out-there', 443), static fn(): mixed => $answered);
    }

    public function testALookupThatIsNoCallableIsRefusedBeforeAnythingIsJudged(): void
    {
        $method = new ReflectionMethod(Policy::class, 'dialing');

        $this->expectException(TypeError::class);
        $this->expectExceptionMessage('a callable that looks a name up was expected');

        $method->invoke(new Policy(), Dial::tls('10.0.0.5', 443), 'no such function');
    }

    public function testADialIsHeldToTheAddressesItIsGiven(): void
    {
        $address = Address::read('10.0.0.5');
        $held = Dial::plain('db.out-there', 5432)->heldTo([$address]);
        $judged = new Policy()->outward(Outward::InternalAllowed)->dialing($held);

        self::assertSame(['10.0.0.5'], array_map(strval(...), $judged->addresses ?? []));
    }

    public function testADialIsHeldToAddressesAlone(): void
    {
        $method = new ReflectionMethod(Dial::class, 'heldTo');

        $this->expectException(TypeError::class);

        $method->invoke(Dial::plain('db.out-there', 5432), ['10.0.0.5']);
    }
}
