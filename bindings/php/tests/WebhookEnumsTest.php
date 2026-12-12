<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use Closure;
use Lunarlight\Native\Webhook\Scheme;
use Lunarlight\Webhook\Encoding;
use Lunarlight\Webhook\Hash;
use Lunarlight\Webhook\Proof;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Timing;
use Lunarlight\Webhook\UnsignedReason;
use Lunarlight\Webhook\Vendor;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionEnum;
use Throwable;
use TypeError;

/**
 * The enums of `Lunarlight\Webhook\`, which the extension declares: each case is named as the
 * engine names it, and says what the engine says of it.
 */
final class WebhookEnumsTest extends TestCase
{
    use WebhookTables;

    public function testEachVendorOfTheCatalogueIsACaseThatNamesItsScheme(): void
    {
        self::assertSame(self::tables()['VENDORS'], array_column(Vendor::cases(), 'value'));
        foreach (Vendor::cases() as $vendor) {
            self::assertSame($vendor->value, $vendor->scheme()->name);
        }
        self::assertSame(Vendor::Stripe, Vendor::from('stripe'));
        self::assertNull(Vendor::tryFrom('acme'));
    }

    public function testTheEnumsOfASchemeAndAProofAreNamedAsTheEngineNamesThem(): void
    {
        self::assertSame(['sha1', 'sha256'], array_column(Hash::cases(), 'value'));
        self::assertSame(['text', 'hex', 'base64'], array_column(Encoding::cases(), 'value'));
        self::assertSame(['signed', 'presented'], array_column(Proof::cases(), 'value'));
        $enums = [Vendor::class, Hash::class, Encoding::class, Proof::class, Timing::class, Reason::class];
        foreach ([...$enums, UnsignedReason::class] as $enum) {
            self::assertSame('string', (string) (new ReflectionEnum($enum))->getBackingType(), $enum);
        }
        self::assertSame('X-Sig', Scheme::body('X-Sig', hash: Hash::Sha1, encoding: Encoding::Base64)->name);
    }

    public function testEachTimeSaysWhatTheEngineSays(): void
    {
        $timings = self::tables()['TIMINGS'];
        self::assertSame(array_column($timings, 0), array_column(Timing::cases(), 'value'));
        foreach ($timings as [$name, $says]) {
            self::assertSame($says, Timing::from($name)->says());
        }
    }

    public function testEveryReasonIsARefusalOfTheEngine(): void
    {
        self::assertSame(array_column(self::tables()['REFUSALS'], 0), array_column(Reason::cases(), 'value'));
    }

    #[DataProvider('refusals')]
    public function testEachReasonSaysWhatTheEngineSaysAboutWhatItIsGiven(string $kind, string $message): void
    {
        self::assertSame(self::said($message), Reason::from($kind)->message('x-signature', Timing::NotYet));
    }

    public function testAReasonOfATimeThatNamesNoneSaysItExpired(): void
    {
        $late = Reason::OutsideTolerance->message('');
        self::assertStringEndsWith(self::says('expired'), $late);
        self::assertSame($late, Reason::OutsideTolerance->message('', null));
        self::assertSame('the delivery carries no ', Reason::Missing->message(''));
    }

    public function testEachReasonNotToSignSaysWhatTheEngineSays(): void
    {
        $said = [
            'presented' => 'the scheme signs nothing',
            'wrong_key' => 'the key is not of the kind the scheme signs with',
            'unusable_key' => 'the key cannot be used',
            'unaddressed' => 'the scheme signs the address, and none was given',
            'no_id' => 'the scheme signs an id, and none that can be signed was given',
            'no_key_id' => 'the scheme signs the id of the key, and the key has none',
            'time' => 'the time is before 1970',
            'encoding' => 'the scheme writes its signature as text',
            'label' => 'the scheme names its signatures by a label no delivery can carry',
            'unwritable' => 'a header it would write cannot be written as one header',
        ];
        self::assertSame(array_keys($said), array_column(UnsignedReason::cases(), 'value'));
        foreach (UnsignedReason::cases() as $reason) {
            self::assertSame($said[$reason->value], $reason->message());
        }
    }

    /** @return iterable<string, array{Closure(): mixed, class-string<Throwable>}> */
    public static function misused(): iterable
    {
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        yield 'a message about no text' => [static fn(): string => Reason::Missing->message(1), TypeError::class];
        yield 'a message of a time by its name' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): string => Reason::OutsideTolerance->message('', 'expired'),
            TypeError::class,
        ];
        yield 'a message about nothing' => [
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            static fn(): string => Reason::Missing->message(),
            ArgumentCountError::class,
        ];
        yield 'a message of more' => [
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            static fn(): string => Reason::Missing->message('', null, 1),
            ArgumentCountError::class,
        ];
        // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
        yield 'a time asked of more' => [static fn(): string => Timing::Expired->says(1), ArgumentCountError::class];
        yield 'a scheme asked of more' => [
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            static fn(): Scheme => Vendor::Stripe->scheme(1),
            ArgumentCountError::class,
        ];
        yield 'a reason to sign asked of more' => [
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            static fn(): string => UnsignedReason::Time->message(1),
            ArgumentCountError::class,
        ];
    }

    /**
     * @param Closure(): mixed $call
     * @param class-string<Throwable> $thrown
     */
    #[DataProvider('misused')]
    public function testWhatIsNotItsTypeIsRefusedAsPhpRefusesIt(Closure $call, string $thrown): void
    {
        try {
            $call();
            self::fail('it was taken');
        } catch (Throwable $refused) {
            self::assertSame($thrown, $refused::class, $refused->getMessage());
        }
    }
}
