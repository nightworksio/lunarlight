<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArrayObject;
use DateTimeImmutable;
use DateTimeZone;
use Lunarlight\Native\Webhook\Verified;
use Lunarlight\Native\Webhook\Verifier;
use Lunarlight\Webhook\Proof;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Seen;
use Lunarlight\Webhook\Vendor;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionMethod;
use ReflectionParameter;
use stdClass;
use TypeError;

/**
 * `Lunarlight\Webhook\Seen`, which the extension declares and an application implements: the
 * store a delivery is accepted once by.
 */
final class WebhookSeenTest extends TestCase
{
    public function testSeenIsAnInterfaceOfOneMethodThatRemembersAnId(): void
    {
        self::assertTrue((new ReflectionClass(Seen::class))->isInterface());
        $insert = new ReflectionMethod(Seen::class, 'insert');
        self::assertSame(
            ['string $id', 'DateTimeImmutable $until'],
            array_map(
                static fn(ReflectionParameter $parameter): string => "{$parameter->getType()} \${$parameter->name}",
                $insert->getParameters(),
            ),
        );
        self::assertSame('bool', (string) $insert->getReturnType());
        self::assertSame(['insert'], array_column((new ReflectionClass(Seen::class))->getMethods(), 'name'));
    }

    public function testAStoreOfTheApplicationAcceptsADeliveryOnce(): void
    {
        $kept = new ArrayObject();
        $store = new class ($kept) implements Seen {
            /** @param ArrayObject<string, DateTimeImmutable> $kept */
            public function __construct(private readonly ArrayObject $kept) {}

            public function insert(string $id, DateTimeImmutable $until): bool
            {
                $new = !isset($this->kept[$id]);
                $this->kept[$id] = $until;

                return $new;
            }
        };
        $verified = self::delivery();
        self::assertSame(Proof::Signed, $verified->proof);
        $until = new DateTimeImmutable('2026-01-01T00:00:00Z');
        self::assertSame($verified, $verified->once($store, $until));
        self::assertCount(1, $kept);
        self::assertEquals($until, $kept[array_key_first($kept->getArrayCopy())]);
        try {
            $verified->once($store, $until);
            self::fail('a delivery was accepted twice');
        } catch (Refused $refused) {
            self::assertSame(Reason::Replayed, $refused->reason);
        }
    }

    public function testAStoreIsHandedTheDateAsTheCallerGaveIt(): void
    {
        $store = new class implements Seen {
            public ?DateTimeImmutable $until = null;

            public function insert(string $id, DateTimeImmutable $until): bool
            {
                $this->until = $until;

                return true;
            }
        };
        $until = new DateTimeImmutable('2026-01-01T09:30:00.250000', new DateTimeZone('Europe/Amsterdam'));
        self::delivery()->once($store, $until);
        self::assertInstanceOf(DateTimeImmutable::class, $store->until);
        self::assertSame($until->format('Y-m-d\TH:i:s.u e'), $store->until->format('Y-m-d\TH:i:s.u e'));
    }

    public function testWhatIsNoStoreIsRefusedAsPhpRefusesIt(): void
    {
        $this->expectException(TypeError::class);
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        self::delivery()->once(new stdClass(), new DateTimeImmutable());
    }

    /** A delivery Shopify signed, which says which delivery it is. */
    private static function delivery(): Verified
    {
        return (new Verifier(Vendor::Shopify, 'key'))->verify(
            [
                'X-Shopify-Hmac-Sha256' => base64_encode(hash_hmac('sha256', 'body', 'key', true)),
                'X-Shopify-Webhook-Id' => 'b54557e4',
            ],
            'body',
        );
    }
}
