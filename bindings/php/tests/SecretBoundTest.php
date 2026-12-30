<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\Secret\Bound;
use Lunarlight\Secret\BoundError;
use Lunarlight\Secret\Carried;
use Lunarlight\Secret\HostFault;
use Lunarlight\Secret\Misdirected;
use Lunarlight\Secret\MisdirectedKind;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use Throwable;
use TypeError;

/**
 * `Bound`, `Carried`, `Misdirected` and `BoundError` of `Lunarlight\Secret\`, and what a `Secret`
 * and a `SecretText` say of the hosts they are bound to, for what the vectors do not ask: what a
 * refusal holds, that a binding is narrowed and never widened, what a copy of a secret keeps, and
 * that only the extension makes a value, which nothing changes.
 */
final class SecretBoundTest extends TestCase
{
    private const string VALUE = 'specimen-' . 'value-1234';

    public function testABindingHoldsEachHostOnceAndTakesHttpsAlone(): void
    {
        $bound = new Bound(['CDN.example.', '192.88.99.10', 'api.example', 'API.example', '[2000::7]']);
        self::assertSame(['api.example', 'cdn.example', '192.88.99.10', '[2000::7]'], $bound->hosts);
        self::assertFalse($bound->takesPlain);
        self::assertTrue($bound->sameAs(Bound::of(['api.example', 'cdn.example', '2000::7', '192.88.99.10'])));
        self::assertSame([], new Bound([])->hosts);
    }

    public function testOverPlainAnswersANewBindingThatTakesPlainHttpToo(): void
    {
        $bound = Bound::of(['api.example']);
        $plain = $bound->overPlain();
        self::assertTrue($plain->takesPlain);
        self::assertFalse($bound->takesPlain);
        self::assertSame($bound->hosts, $plain->hosts);
        self::assertFalse($bound->sameAs($plain));
        self::assertFalse($bound->sameAs(Bound::of(['api.example', 'cdn.example'])));
    }

    public function testABindingAdmitsItsHostsAndNoOther(): void
    {
        $bound = Bound::of(['api.example']);
        self::assertTrue($bound->admits('API.example.', true));
        self::assertFalse($bound->admits('api.example', false));
        self::assertTrue($bound->overPlain()->admits('api.example', false));
        self::assertTrue($bound->overPlain()->admits('api.example', true));
        self::assertFalse($bound->admits('www.api.example', true));
        self::assertFalse($bound->admits('api.example:443', true));
        self::assertFalse($bound->admits(null, true));
        self::assertFalse(Bound::of([])->admits('api.example', true));
    }

    public function testNarrowedHoldsWhatBothHoldAndIsPlainWhereBothAre(): void
    {
        $first = Bound::of(['a.example', 'b.example'])->overPlain();
        $second = Bound::of(['b.example', 'c.example']);
        self::assertSame(['b.example'], $first->narrowed($second)->hosts);
        self::assertFalse($first->narrowed($second)->takesPlain);
        self::assertFalse($second->narrowed($first)->takesPlain);
        self::assertTrue($first->narrowed($second->overPlain())->takesPlain);
        self::assertSame([], $first->narrowed(Bound::of(['d.example']))->hosts);
        self::assertSame(['a.example', 'b.example'], $first->hosts);
    }

    /** @return array<string, array{list<string>, int, HostFault, int}> */
    public static function refusals(): array
    {
        return [
            'an empty host' => [['api.example', ''], 2, HostFault::Empty, 0],
            'a name too long' => [[str_repeat('a.', 127) . 'a'], 1, HostFault::TooLong, 253],
            'an empty label' => [['api.example', 'a..b'], 2, HostFault::EmptyLabel, 2],
            'a label too long' => [['api.' . str_repeat('a', 64)], 1, HostFault::LabelTooLong, 67],
            'a URL' => [['https://api.example'], 1, HostFault::Character, 5],
            'a hyphen first' => [['-api.example'], 1, HostFault::Hyphen, 0],
            'a short address' => [['a.example', 'b.example', '127.1'], 3, HostFault::Address, 0],
            'a number last' => [['api.0x7f'], 1, HostFault::Address, 0],
            'an A-label no client reaches' => [['xn--a.example'], 1, HostFault::Unreached, 0],
            'bytes that are no UTF-8' => [["api\xFF.example"], 1, HostFault::Character, 3],
        ];
    }

    /** @param list<string> $hosts */
    #[DataProvider('refusals')]
    public function testARefusalSaysWhichHostWhatIsWrongAndWhere(
        array $hosts,
        int $place,
        HostFault $reason,
        int $at,
    ): void {
        foreach ([
            static fn(): mixed => new Bound($hosts),
            static fn(): mixed => Bound::of($hosts),
            static fn(): mixed => Secret::of(self::VALUE)->onlyTo($hosts),
        ] as $refused) {
            try {
                $refused();
                self::fail('nothing was refused');
            } catch (BoundError $error) {
                self::assertSame($place, $error->place);
                self::assertSame($reason, $error->reason);
                self::assertSame($reason, $error->reason());
                self::assertSame($at, $error->at);
                self::assertSame('not_a_host', $error->kind());
                self::assertSame(RuntimeException::class, get_parent_class($error));
                self::assertStringStartsWith(
                    "host number {$place} a secret is bound to is not a name or an address on its own: ",
                    $error->getMessage(),
                );
                self::assertStringEndsWith(", at byte {$at}", $error->getMessage());
                foreach ($hosts as $host) {
                    if (\strlen($host) > 5) {
                        self::assertStringNotContainsString($host, $error->getMessage());
                    }
                }
            }
        }
    }

    public function testARefusalSaysItsFaultInTheCratesWords(): void
    {
        try {
            new Bound(['api.example', 'a..b']);
            self::fail('nothing was refused');
        } catch (BoundError $error) {
            self::assertSame(
                'host number 2 a secret is bound to is not a name or an address on its own: '
                    . 'the host name has an empty label, at byte 2',
                $error->getMessage(),
            );
            self::assertSame(
                [
                    'id' => 'secret.bound.not_a_host',
                    'arguments' => [
                        'place' => 2,
                        'fault' => ['id' => 'idna.host.empty_label', 'arguments' => []],
                        'at' => 2,
                    ],
                ],
                $error->said(),
            );
        }
    }

    public function testEachFaultAndEachKindHasTheNameItHasInEveryLanguage(): void
    {
        self::assertSame(
            [
                'empty',
                'too_long',
                'empty_label',
                'label_too_long',
                'character',
                'hyphen',
                'address',
                'unreached',
            ],
            array_map(static fn(HostFault $fault): string => $fault->value, HostFault::cases()),
        );
        self::assertSame(
            ['hostless', 'unlisted', 'plain'],
            array_map(static fn(MisdirectedKind $kind): string => $kind->value, MisdirectedKind::cases()),
        );
    }

    public function testAHostThatIsNoStringIsRefusedAsAType(): void
    {
        foreach ([[7], ['api.example', null], [['api.example']]] as $hosts) {
            try {
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                new Bound($hosts);
                self::fail('nothing was refused');
            } catch (TypeError $error) {
                self::assertSame('a host a secret is bound to is a string', $error->getMessage());
            }
        }
    }

    public function testASecretIsBoundInACopyAndGoesAnywhereUntilThen(): void
    {
        $secret = Secret::named('API_KEY', self::VALUE);
        $bound = $secret->onlyTo(['api.example']);
        self::assertNull($secret->bound());
        self::assertNull($secret->carried());
        self::assertNull($secret->misdirected('evil.example', false));
        self::assertNull($secret->misdirected(null, false));
        self::assertSame(['api.example'], $bound->bound()?->hosts);
        self::assertFalse($bound->bound()->takesPlain);
        self::assertSame('API_KEY', $bound->name);
        self::assertSame(self::VALUE, $bound->expose());
        self::assertFalse($bound->sameAs($secret));
        self::assertFalse($bound->sameAs($secret->onlyTo(['cdn.example'])));
        self::assertTrue($bound->sameAs($secret->boundTo(new Bound(['API.example.']))));
        self::assertSame(['name' => 'API_KEY', 'expires' => null], get_object_vars($bound));
    }

    public function testASecretBoundAgainIsNarrowedAndNeverWidened(): void
    {
        $secret = Secret::of(self::VALUE)->boundTo(Bound::of(['a.example', 'b.example'])->overPlain());
        self::assertSame(['b.example'], $secret->onlyTo(['b.example', 'c.example'])->bound()?->hosts);
        self::assertFalse($secret->onlyTo(['a.example'])->bound()?->takesPlain);
        self::assertTrue($secret->boundTo(Bound::of(['a.example'])->overPlain())->bound()?->takesPlain);
        self::assertSame([], $secret->onlyTo(['c.example'])->bound()?->hosts);
        self::assertSame([], Secret::of(self::VALUE)->onlyTo([])->bound()?->hosts);
        self::assertSame('unlisted', Secret::of(self::VALUE)->onlyTo([])->misdirected('a.example', true)?->kind());
    }

    public function testACopyMadeFromASecretKeepsItsNameAndItsHosts(): void
    {
        $until = new DateTimeImmutable('2026-12-14T13:00:00Z');
        $secret = Secret::named('API_KEY', self::VALUE)->onlyTo(['api.example'])->withExpires($until);
        self::assertSame(['api.example'], $secret->bound()?->hosts);
        self::assertNotNull($secret->expires);
        $derived = $secret->derived('c3BlY2ltZW4=');
        self::assertSame('c3BlY2ltZW4=', $derived->expose());
        self::assertSame('API_KEY', $derived->name);
        self::assertSame(['api.example'], $derived->bound()?->hosts);
        self::assertNull($derived->expires);
        self::assertSame(self::VALUE, $secret->expose());
        self::assertNull(Secret::of(self::VALUE)->derived('x')->bound());
        self::assertNull(Secret::of(self::VALUE)->derived('x')->name);
        self::assertSame("\x00\xFF", $secret->derived("\x00\xFF")->expose());
    }

    public function testWhatIsKeptOfABoundSecretIsItsNameAndItsHosts(): void
    {
        $carried = Secret::named('API_KEY', self::VALUE)->onlyTo(['api.example'])->carried();
        self::assertNotNull($carried);
        self::assertSame('API_KEY', $carried->name);
        self::assertSame(['api.example'], $carried->bound()->hosts);
        self::assertNull($carried->misdirected('api.example', true));
        self::assertSame(MisdirectedKind::Plain, $carried->misdirected('api.example', false)?->reason);
        self::assertSame('API_KEY', $carried->misdirected('evil.example', true)?->secret);
        self::assertNull(Secret::of(self::VALUE)->onlyTo(['api.example'])->carried()?->name);
        self::assertSame(['name' => 'API_KEY'], get_object_vars($carried));
    }

    /** @return array<string, array{?string, ?string, bool, MisdirectedKind, ?string, string}> */
    public static function misdirections(): array
    {
        $unlisted = 'a secret bound to hosts goes to no other, and evil.example is not one of them';
        $plain = 'a secret bound to hosts goes over https alone, and the request to api.example is plain http';
        $hostless = 'a secret bound to hosts goes to no URL without a host that is a name or an address'
            . ' every reader finds';

        return [
            'another host' => ['API_KEY', 'EVIL.example.', true, MisdirectedKind::Unlisted, 'evil.example', $unlisted],
            'another host over http' => [
                null,
                'evil.example',
                false,
                MisdirectedKind::Unlisted,
                'evil.example',
                $unlisted,
            ],
            'its host over http' => ['API_KEY', 'api.example', false, MisdirectedKind::Plain, 'api.example', $plain],
            'no host' => ['API_KEY', null, true, MisdirectedKind::Hostless, null, $hostless],
            'what is no host' => [null, 'api.example:443', true, MisdirectedKind::Hostless, null, $hostless],
        ];
    }

    #[DataProvider('misdirections')]
    public function testARefusalNamesTheSecretAndTheHostAndNeverTheValue(
        ?string $name,
        ?string $host,
        bool $secure,
        MisdirectedKind $reason,
        ?string $named,
        string $said,
    ): void {
        $refused = new Secret(self::VALUE, $name)->onlyTo(['api.example'])->misdirected($host, $secure);
        self::assertNotNull($refused);
        self::assertSame($reason, $refused->reason);
        self::assertSame($reason->value, $refused->kind());
        self::assertSame($name, $refused->secret);
        self::assertSame($named, $refused->host);
        self::assertSame($name === null ? $said : "{$said}, in the secret {$name}", (string) $refused);
        $held = get_object_vars($refused);
        ksort($held);
        self::assertSame(['host' => $named, 'reason' => $reason, 'secret' => $name], $held);
        self::assertStringNotContainsString(self::VALUE, print_r($refused, true) . json_encode($refused));
    }

    public function testATextKeepsWhatItsBoundSecretsAreBoundTo(): void
    {
        $first = Secret::named('FIRST', self::VALUE)->onlyTo(['a.example', 'b.example']);
        $second = Secret::named('SECOND', self::VALUE)->boundTo(Bound::of(['b.example'])->overPlain());
        $text = SecretText::of('a=')->andSecret($first)->and('&b=')->andSecret(Secret::of('free'))->andSecret($second);
        $carried = $text->carried();
        self::assertSame(['FIRST', 'SECOND'], array_map(static fn(Carried $one): ?string => $one->name, $carried));
        self::assertSame(['a.example', 'b.example'], $carried[0]->bound()->hosts);
        self::assertTrue($carried[1]->bound()->takesPlain);
        self::assertSame(['b.example'], $text->bound()?->hosts);
        self::assertFalse($text->bound()->takesPlain);
        self::assertSame(['a.example', 'b.example'], $text->secrets()[0]->bound()?->hosts);
        self::assertSame([], SecretText::of('plain')->andSecret(Secret::of('free'))->carried());
        self::assertNull(SecretText::of('plain')->andSecret(Secret::of('free'))->bound());
        self::assertSame(['b.example'], SecretText::of($second)->bound()?->hosts);
        self::assertTrue(SecretText::of($second)->bound()->takesPlain);
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        foreach ([Carried::class, Misdirected::class, BoundError::class] as $class) {
            $scope = self::class;
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
        }
    }

    public function testAValueIsReadOnlyAndHoldsNothingElse(): void
    {
        $secret = Secret::named('API_KEY', self::VALUE)->onlyTo(['api.example']);
        $values = [
            [new Bound(['api.example']), 'hosts'],
            [self::present($secret->carried()), 'name'],
            [self::present($secret->misdirected('evil.example', true)), 'host'],
        ];
        foreach ($values as [$value, $property]) {
            $class = $value::class;
            self::assertSame('No setter available for this property.', self::written($value, $property));
            self::assertSame("Cannot create dynamic property {$class}::\$more", self::written($value, 'more'));
            $serialised = static function () use ($value): void {
                serialize($value);
            };
            self::assertSame("Serialization of '{$class}' is not allowed", self::refusal($serialised));
        }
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

    /** What making an object of `class` from outside the extension throws, by its message. */
    private static function made(string $class): string
    {
        return self::refusal(static function () use ($class): void {
            new $class();
        });
    }

    /** What writing `property` of `value` throws, by its message. */
    private static function written(object $value, string $property): string
    {
        return self::refusal(static function () use ($value, $property): void {
            // @phpstan-ignore property.dynamicName (each value's own property, written on purpose, to be refused)
            $value->{$property} = 1;
        });
    }

    /** What `call` throws, by its message. */
    private static function refusal(Closure $call): string
    {
        try {
            $call();
        } catch (Throwable $refused) {
            return $refused->getMessage();
        }
        self::fail('nothing was refused');
    }
}
