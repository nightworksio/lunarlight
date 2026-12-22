<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArrayObject;
use DateTimeImmutable;
use DateTimeZone;
use Lunarlight\Tests\Support\Stopped;
use Lunarlight\Webhook\Key;
use Lunarlight\Webhook\Proof;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Scheme;
use Lunarlight\Webhook\Seen;
use Lunarlight\Webhook\Vendor;
use Lunarlight\Webhook\Verified;
use Lunarlight\Webhook\Verifier;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionMethod;
use ReflectionParameter;
use RuntimeException;
use SensitiveParameter;
use stdClass;
use TypeError;

/**
 * `Lunarlight\Webhook\Seen`, which the extension declares and an application implements: the
 * store a delivery is accepted once by.
 */
final class WebhookSeenTest extends TestCase
{
    public function testSeenIsAnInterfaceThatRemembersAnIdAndForgetsIt(): void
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
        $release = new ReflectionMethod(Seen::class, 'release');
        self::assertSame(['id'], array_column($release->getParameters(), 'name'));
        self::assertSame('string', (string) $release->getParameters()[0]->getType());
        self::assertNotSame([], $release->getParameters()[0]->getAttributes(SensitiveParameter::class));
        self::assertSame('void', (string) $release->getReturnType());
        self::assertSame(
            ['insert', 'release'],
            array_column((new ReflectionClass(Seen::class))->getMethods(), 'name'),
        );
    }

    public function testAStoreOfTheApplicationAcceptsADeliveryOnce(): void
    {
        $kept = new ArrayObject();
        $store = new class ($kept) implements Seen {
            /** @param ArrayObject<string, DateTimeImmutable> $kept */
            public function __construct(private readonly ArrayObject $kept)
            {
            }

            public function insert(string $id, DateTimeImmutable $until): bool
            {
                $new = !isset($this->kept[$id]);
                $this->kept[$id] = $until;

                return $new;
            }

            public function release(string $id): void
            {
                unset($this->kept[$id]);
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

    /** A delivery whose handling failed is forgotten, and its sender's next attempt accepted. */
    public function testADeliveryReleasedIsAcceptedAgain(): void
    {
        $kept = new ArrayObject();
        $store = new class ($kept) implements Seen {
            /** @param ArrayObject<string, true> $kept */
            public function __construct(private readonly ArrayObject $kept)
            {
            }

            public function insert(string $id, DateTimeImmutable $until): bool
            {
                $new = !isset($this->kept[$id]);
                $this->kept[$id] = true;

                return $new;
            }

            public function release(string $id): void
            {
                unset($this->kept[$id]);
            }
        };
        $until = new DateTimeImmutable('2026-01-01T00:00:00Z');
        $verified = self::delivery()->once($store, $until);
        $verified->release($store);
        self::assertCount(0, $kept);
        self::assertSame($verified, $verified->once($store, $until));
        self::assertCount(1, $kept);
    }

    /** A store that throws where it is asked to forget refuses the release: the delivery may still be remembered. */
    public function testAStoreThatDoesNotForgetRefusesTheRelease(): void
    {
        $store = new class implements Seen {
            public function insert(string $id, DateTimeImmutable $until): bool
            {
                return true;
            }

            public function release(string $id): void
            {
                throw new RuntimeException('the store is down');
            }
        };
        try {
            self::delivery()->release($store);
            self::fail('it was forgotten');
        } catch (Refused $refused) {
            self::assertSame(Reason::Unkept, $refused->reason);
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

            public function release(string $id): void
            {
            }
        };
        $until = new DateTimeImmutable('2026-01-01T09:30:00.250000', new DateTimeZone('Europe/Amsterdam'));
        self::delivery()->once($store, $until);
        self::assertInstanceOf(DateTimeImmutable::class, $store->until);
        self::assertSame($until->format('Y-m-d\TH:i:s.u e'), $store->until->format('Y-m-d\TH:i:s.u e'));
    }

    /**
     * A delivery whose signed time is accepted past the date the caller gave is remembered as long
     * as it is accepted, and the store is handed that later date, not the caller's.
     */
    public function testAStoreIsHandedTheLaterDateADeliveryIsAcceptedUntil(): void
    {
        $store = new class implements Seen {
            public ?DateTimeImmutable $until = null;

            public function insert(string $id, DateTimeImmutable $until): bool
            {
                $this->until = $until;

                return true;
            }

            public function release(string $id): void
            {
            }
        };
        // Signed at 2027-01-15T08:00:00Z, the instant the clock and the caller give, and accepted
        // for the scheme's tolerance after it.
        $now = new DateTimeImmutable('2027-01-15T08:00:00Z');
        $verified = new Verifier(
            Scheme::vendor('standard_webhooks'),
            new Key('whsec_YWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFh'),
        )->verify(
            [
                'webhook-id' => 'msg_1',
                'webhook-timestamp' => '1800000000',
                'webhook-signature' => 'v1,iGnRt2Gy8HoG/be515ehrbOBjaHBV55CR1a03bDGk9U=',
            ],
            '{"event":"order.paid","id":42,"name":"Zoë"}',
            null,
            new Stopped($now),
        );
        self::assertInstanceOf(DateTimeImmutable::class, $verified->until);
        self::assertGreaterThan($now, $verified->until);
        $verified->once($store, $now);
        self::assertInstanceOf(DateTimeImmutable::class, $store->until);
        self::assertEquals($verified->until, $store->until);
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
