<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use JsonSerializable;
use Lunarlight\Http\Headers;
use Lunarlight\MessageFormat\Formatter;
use Lunarlight\MessageFormat\Message;
use Lunarlight\MessageFormat\MessageFunction;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Rules;
use Lunarlight\Tests\Support\Stopped;
use Lunarlight\Webhook\Proof;
use Lunarlight\Webhook\Signer;
use Lunarlight\Webhook\Vendor;
use Lunarlight\Webhook\Verifier;
use Override;
use PHPUnit\Framework\TestCase;
use Stringable;
use TypeError;

/**
 * What the extension reads while PHP runs the application's code is held until it is read: an array
 * an application gives up meanwhile is read to its end, and a function it gives up is still the one
 * that is called. The sanitizer tells of a read of what nobody holds (sanitized.sh).
 */
final class HeldTest extends TestCase
{
    public function testAListIsReadToItsEndByARedactor(): void
    {
        $list = [];
        $list = [self::givingUp($list), 'a'];

        self::assertSame(['x' => [1, 'a']], new Redactor()->value(['x' => &$list]));
    }

    public function testAMapIsReadToItsEndByARedactor(): void
    {
        $map = [];
        $map = ['one' => self::givingUp($map), 'password' => 'a', 'two' => 'b'];

        self::assertSame(
            ['x' => ['one' => 1, 'password' => '[REDACTED]', 'two' => 'b']],
            new Redactor()->value(['x' => &$map]),
        );
    }

    public function testAListOfKnownValuesIsReadToItsEnd(): void
    {
        $known = [];
        $known = [self::givingUp($known), 'the second'];
        // @phpstan-ignore argument.type (an object written as a text, which PHP takes for one)
        $redactor = new Redactor(new Rules(known: ['name' => &$known]));

        self::assertSame('[REDACTED] and [REDACTED]', $redactor->text('the text and the second'));
    }

    public function testTheValuesOfADeliverysHeaderAreReadToTheirEnd(): void
    {
        $at = new DateTimeImmutable('2026-01-01T00:00:00Z');
        $values = [];
        $values = [self::givingUp($values), 'the second'];
        $headers = ['X-Other' => &$values, ...new Signer(Vendor::Stripe, 'key')->sign('a', $at)];

        self::assertSame(
            Proof::Signed,
            // @phpstan-ignore argument.type (an object written as a text, which PHP takes for one)
            new Verifier(Vendor::Stripe, 'key')->verify($headers, 'a', null, new Stopped($at))->proof,
        );
    }

    public function testAPairOfAHeaderGivenUpBeforeItIsReadIsNone(): void
    {
        $second = [];
        $second = ['X-Second', self::givingUp($second)];
        $first = ['X-First', self::givingUp($second)];

        try {
            // @phpstan-ignore argument.type (an object written as a text, which PHP takes for one)
            Headers::receivedBytes([$first, &$second]);
            self::fail('a pair given up before it was read was taken');
        } catch (TypeError $refused) {
            self::assertSame('each is a pair of a name and a value', $refused->getMessage());
        }
    }

    public function testAPairOfAHeaderIsReadToItsEnd(): void
    {
        $pair = [];
        $pair = ['X-First', self::givingUp($pair)];
        // @phpstan-ignore argument.type (an object written as a text, which PHP takes for one)
        $headers = Headers::receivedBytes([&$pair, ['X-Second', 'b']]);

        self::assertSame('the text', $headers->pairs()[0][1]->expose());
    }

    public function testAFunctionOfAMessageIsTheOneItWasMadeWith(): void
    {
        $function = null;
        $function = new class ($function) implements MessageFunction {
            public function __construct(private mixed &$itself, private readonly string $said = 'said')
            {
            }

            #[Override]
            public function format(array $call): string
            {
                $this->itself = null;

                return $this->said;
            }

            #[Override]
            public function select(array $value, array $keys, string $locale): array
            {
                return ['matches' => []];
            }
        };
        $formatter = new Formatter('en', false, ['own' => &$function]);
        $message = Message::parse('{x :own}');

        self::assertSame('said', (string) $formatter->format($message));
        self::assertSame('said', (string) $formatter->format($message));
    }

    /** An object that gives up `held` as it is written, as JSON or as a text. */
    private static function givingUp(mixed &$held): JsonSerializable&Stringable
    {
        return new class ($held) implements JsonSerializable, Stringable {
            public function __construct(private mixed &$held)
            {
            }

            #[Override]
            public function jsonSerialize(): int
            {
                $this->held = null;

                return 1;
            }

            #[Override]
            public function __toString(): string
            {
                $this->held = null;

                return 'the text';
            }
        };
    }
}
