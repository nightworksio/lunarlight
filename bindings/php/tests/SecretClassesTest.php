<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTime;
use DateTimeImmutable;
use Error;
use Exception;
use Lunarlight\Secret\HoldsSecret;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Secret\Withholder;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionMethod;
use RuntimeException;
use stdClass;
use Throwable;
use TypeError;
use ValueError;

/**
 * `Secret`, `SecretText`, `Withholder` and `HoldsSecret` of `Lunarlight\Secret\`: a secret shows
 * its name and never its value, a text its plain pieces and the redaction of each secret, and the
 * withholder answers what the crate's rules answer, asking the application's callables as it goes
 * and throwing what they throw.
 */
final class SecretClassesTest extends TestCase
{
    private const string VALUE = 'specimen-' . 'value-1234';

    public function testASecretShowsItsNameAndNeverItsValue(): void
    {
        $secret = Secret::named('API_TOKEN', self::VALUE);
        self::assertSame('API_TOKEN', $secret->name);
        self::assertSame(self::VALUE, $secret->expose());
        self::assertSame('[REDACTED:API_TOKEN]', $secret->redacted());
        self::assertSame('[REDACTED:API_TOKEN]', (string) $secret);
        self::assertSame('"[REDACTED:API_TOKEN]"', json_encode($secret));
        self::assertSame(['name' => 'API_TOKEN', 'expires' => null], get_object_vars($secret));
    }

    public function testASecretWithNoNameShowsTheMarkerAlone(): void
    {
        foreach ([Secret::of(self::VALUE), new Secret(self::VALUE)] as $secret) {
            self::assertNull($secret->name);
            self::assertSame(self::VALUE, $secret->expose());
            self::assertSame(Secret::REDACTED, $secret->redacted());
            self::assertSame('[REDACTED]', (string) $secret);
            self::assertSame('"[REDACTED]"', json_encode($secret));
        }
        self::assertSame('[REDACTED:A]', new Secret(self::VALUE, 'A')->redacted());
    }

    public function testASecretIsBytesAsAPhpStringIs(): void
    {
        self::assertSame("\x00\xFF\xFE", Secret::of("\x00\xFF\xFE")->expose());
        self::assertSame('', Secret::of('')->expose());
    }

    public function testSecretsAreTheSameByTheirNameAndTheirWholeValue(): void
    {
        $token = Secret::named('TOKEN', 'hunter2');
        self::assertTrue($token->sameAs(Secret::named('TOKEN', 'hunter2')));
        self::assertFalse($token->sameAs(Secret::named('TOKEN', 'hunter3')));
        self::assertFalse($token->sameAs(Secret::named('TOKEN', 'hunter')));
        self::assertFalse($token->sameAs(Secret::named('TOKEN', 'hunter22')));
        self::assertFalse($token->sameAs(Secret::named('OTHER', 'hunter2')));
        self::assertFalse($token->sameAs(Secret::of('hunter2')));
        self::assertTrue(Secret::of('')->sameAs(Secret::of('')));
    }

    /** What a request presented matches the value alone, whatever the secret is named or when it expires. */
    public function testWhatWasPresentedMatchesTheWholeValue(): void
    {
        $token = Secret::named('TOKEN', 'hunter2')->withExpires(new DateTimeImmutable('2000-01-01T00:00:00Z'));
        self::assertTrue($token->matches('hunter2'));
        self::assertFalse($token->matches('hunter3'));
        self::assertFalse($token->matches('hunter'));
        self::assertFalse($token->matches('hunter22'));
        self::assertFalse($token->matches(''));
        self::assertTrue(Secret::of('')->matches(''));
        self::assertTrue(Secret::of("\x00\xFF")->matches("\x00\xFF"));
        self::assertFalse(Secret::of("\x00\xFF")->matches("\x00\xFE"));
    }

    public function testARedactionByANameIsWhatASecretOfThatNameShows(): void
    {
        self::assertSame(Secret::named('A', self::VALUE)->redacted(), Secret::redaction('A'));
        self::assertSame(Secret::REDACTED, Secret::redaction(null));
        self::assertSame(Secret::REDACTED, Secret::redaction());
        self::assertSame('[REDACTED:a]b]', Secret::redaction('a]b'));
        self::assertSame(Tables::of('secret')['REDACTED_PREFIX'], Secret::REDACTED_PREFIX);
        foreach ([Secret::redaction('A'), Secret::redaction(''), Secret::REDACTED] as $shown) {
            self::assertStringStartsWith(Secret::REDACTED_PREFIX, $shown);
        }
    }

    public function testAStandInHoldsAValueThatIsNoCredentialAndShowsItsName(): void
    {
        $standIn = Secret::standIn('FORGE_TOKEN');
        self::assertSame(Tables::of('secret')['STAND_IN'], Secret::STAND_IN);
        self::assertTrue($standIn->sameAs(Secret::named('FORGE_TOKEN', Secret::STAND_IN)));
        self::assertSame(Secret::STAND_IN, $standIn->expose());
        self::assertSame('[REDACTED:FORGE_TOKEN]', (string) $standIn);
    }

    public function testASecretExpiresAtItsInstantAndFromThenOn(): void
    {
        $until = new DateTimeImmutable('2026-12-14T13:00:00Z');
        $minted = Secret::named('TOKEN', self::VALUE)->withExpires($until);
        self::assertSame('2026-12-14T13:00:00.000000+00:00', $minted->expires?->format('Y-m-d\TH:i:s.uP'));
        self::assertFalse($minted->expiredAt($until->modify('-1 microsecond')));
        self::assertTrue($minted->expiredAt($until));
        self::assertTrue($minted->expiredAt(new DateTime('2026-12-14T14:00:00+01:00')));
        self::assertTrue($minted->expiredAt($until->modify('+1 second')));
        self::assertSame(
            ['TOKEN', self::VALUE, '[REDACTED:TOKEN]', '"[REDACTED:TOKEN]"'],
            [$minted->name, $minted->expose(), (string) $minted, json_encode($minted)],
        );
        $unlimited = Secret::named('TOKEN', self::VALUE);
        self::assertNull($unlimited->expires);
        self::assertFalse($unlimited->expiredAt(new DateTimeImmutable('9999-01-01T00:00:00Z')));
    }

    public function testSecretsAreTheSameByTheirExpiryToo(): void
    {
        $until = new DateTimeImmutable('2026-12-14T13:00:00Z');
        $minted = Secret::named('TOKEN', 'hunter2')->withExpires($until);
        $elsewhere = new DateTime('2026-12-14T14:00:00+01:00');
        self::assertTrue($minted->sameAs(Secret::named('TOKEN', 'hunter2')->withExpires($elsewhere)));
        self::assertFalse($minted->sameAs(Secret::named('TOKEN', 'hunter2')));
        self::assertFalse(Secret::named('TOKEN', 'hunter2')->sameAs($minted));
        $later = $until->modify('+1 second');
        self::assertFalse($minted->sameAs(Secret::named('TOKEN', 'hunter2')->withExpires($later)));
    }

    public function testASecretInATextKeepsItsExpiry(): void
    {
        $minted = Secret::named('TOKEN', self::VALUE)->withExpires(new DateTimeImmutable('2026-12-14T13:00:00Z'));
        $held = SecretText::of('Bearer ')->andSecret($minted)->secrets()[0];
        self::assertInstanceOf(Secret::class, $held);
        self::assertTrue($held->sameAs($minted));
    }

    public function testWhatIsNoDateIsNoInstant(): void
    {
        foreach ([
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): mixed => Secret::of(self::VALUE)->withExpires(null),
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): mixed => Secret::of(self::VALUE)->expiredAt('tomorrow'),
        ] as $refused) {
            try {
                $refused();
                self::fail('it was taken');
            } catch (TypeError $thrown) {
                self::assertSame('a DateTimeInterface was expected', $thrown->getMessage());
            }
        }
    }

    public function testATextKeepsItsSecretsApartFromItsPlainPieces(): void
    {
        $secret = Secret::of(self::VALUE);
        $text = SecretText::of('redis://cache:')->andSecret($secret)->and('@cache');
        self::assertSame('redis://cache:[REDACTED]@cache', $text->redacted());
        self::assertSame('redis://cache:[REDACTED]@cache', (string) $text);
        self::assertSame('"redis://cache:[REDACTED]@cache"', json_encode($text, JSON_UNESCAPED_SLASHES));
        self::assertSame('redis://cache:' . self::VALUE . '@cache', $text->expose());
        self::assertTrue($text->holdsSecret());
        $segments = $text->segments();
        self::assertCount(3, $segments);
        self::assertSame('redis://cache:', $segments[0]);
        self::assertInstanceOf(Secret::class, $segments[1]);
        self::assertTrue($segments[1]->sameAs($secret));
        self::assertSame('@cache', $segments[2]);
        $secrets = $text->secrets();
        self::assertCount(1, $secrets);
        self::assertTrue($secrets[0]->sameAs($secret));
        self::assertSame('Bot [REDACTED:A][REDACTED]', SecretText::of('Bot ')
            ->andSecret(Secret::named('A', 'x'))->andSecret(Secret::of('y'))->redacted());
    }

    public function testATextIsMadeOfItsPiecesOrOfOne(): void
    {
        $secret = Secret::named('A', self::VALUE);
        $text = new SecretText(['Bot ', $secret, '!']);
        self::assertSame('Bot [REDACTED:A]!', $text->redacted());
        self::assertSame('Bot ' . self::VALUE . '!', $text->expose());
        self::assertSame($text->expose(), SecretText::of($text)->expose());
        self::assertSame('[REDACTED:A]', SecretText::of($secret)->redacted());
        self::assertSame(['plain'], SecretText::of('plain')->segments());
        self::assertFalse(SecretText::of('plain')->holdsSecret());
        foreach ([SecretText::empty(), new SecretText(), new SecretText([])] as $empty) {
            self::assertSame([], $empty->segments());
            self::assertSame([], $empty->secrets());
            self::assertSame('', $empty->expose());
            self::assertFalse($empty->holdsSecret());
        }
    }

    public function testAddingToATextLeavesTheTextItWasMadeFrom(): void
    {
        $empty = SecretText::empty();
        $empty->and('plain');
        $empty->andSecret(Secret::of(self::VALUE));
        self::assertSame([], $empty->segments());
    }

    public function testATextIsRedactedWithWhatStandsInForEachSecret(): void
    {
        $text = SecretText::of('a ')->andSecret(Secret::named('A', 'x'))->and(' b ')->andSecret(Secret::of('y'));
        $asked = [];
        $redacted = $text->redactedWith(static function (Secret $secret) use (&$asked): string {
            $asked[] = $secret->expose();

            return '<' . ($secret->name ?? '?') . '>';
        });
        self::assertSame('a <A> b <?>', $redacted);
        self::assertSame(['x', 'y'], $asked);
    }

    public function testKnownSecretsAreTakenOutOfAText(): void
    {
        $taken = SecretText::withoutSecrets(
            'user hunter2 said hunter22 and hunter2',
            [Secret::named('SHORT', 'hunter2'), Secret::named('LONG', 'hunter22'), Secret::of('')],
            static fn(Secret $secret): string => $secret->redacted(),
        );
        self::assertSame('user [REDACTED:SHORT] said [REDACTED:LONG] and [REDACTED:SHORT]', $taken);
        self::assertSame('nothing', SecretText::withoutSecrets('nothing', [], static fn(): string => 'x'));
    }

    /** @return iterable<string, array{Closure(): mixed, class-string<Throwable>, string}> */
    public static function refused(): iterable
    {
        $text = SecretText::of('a ')->andSecret(Secret::of('x'))->and(' ')->andSecret(Secret::of('y'));
        yield 'a piece that is no text' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): mixed => new SecretText(['a', 7]),
            TypeError::class,
            'a piece of a text is a string or a Secret',
        ];
        yield 'a piece that is not UTF-8' => [
            static fn(): mixed => new SecretText(["\xFF"]),
            ValueError::class,
            'a text is UTF-8',
        ];
        yield 'a secret that is not UTF-8' => [
            static fn(): mixed => SecretText::empty()->andSecret(Secret::of("\xFF")),
            ValueError::class,
            'a secret in a text is UTF-8',
        ];
        yield 'a plain text that is not UTF-8' => [
            static fn(): mixed => SecretText::empty()->and("\xFF"),
            ValueError::class,
            'a text is UTF-8',
        ];
        yield 'a value of no piece' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): mixed => SecretText::of(new stdClass()),
            TypeError::class,
            'a piece of a text is a string or a Secret',
        ];
        yield 'a stand-in that is no callable' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): mixed => $text->redactedWith('no such function'),
            TypeError::class,
            'what stands in for a secret is a callable',
        ];
        yield 'a stand-in that answers no text' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): mixed => $text->redactedWith(static fn(): int => 7),
            TypeError::class,
            'what stands in for a secret is a string',
        ];
        yield 'a stand-in that throws' => [
            static fn(): mixed => $text->redactedWith(static fn(): never => throw new RuntimeException('away')),
            RuntimeException::class,
            'away',
        ];
        yield 'a known secret that is no Secret' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): mixed => SecretText::withoutSecrets('a', ['a'], static fn(): string => 'x'),
            TypeError::class,
            'a secret is a Secret',
        ];
        yield 'a text that is not UTF-8' => [
            static fn(): mixed => SecretText::withoutSecrets("\xFF", [], static fn(): string => 'x'),
            ValueError::class,
            'a text is UTF-8',
        ];
        yield 'a known secret that is not UTF-8' => [
            static fn(): mixed => SecretText::withoutSecrets('a', [Secret::of("\xFF")], static fn(): string => 'x'),
            ValueError::class,
            'a secret in a text is UTF-8',
        ];
        yield 'a stand-in of a known secret that throws' => [
            static fn(): mixed => SecretText::withoutSecrets(
                'a b',
                [Secret::of('a'), Secret::of('b')],
                static fn(): never => throw new RuntimeException('away'),
            ),
            RuntimeException::class,
            'away',
        ];
        $standard = Withholder::standard();
        yield 'a count below zero' => [
            static fn(): mixed => $standard->excerpt('token: a', -1),
            ValueError::class,
            'the most characters kept is a count from 0, not -1',
        ];
        yield 'a voucher that is no callable' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): mixed => $standard->withheldBy('token: a', 'no such function'),
            TypeError::class,
            'what vouches for a name is a callable',
        ];
        yield 'a voucher that answers no bool' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): mixed => $standard->withheldBy('token: a', static fn(): int => 1),
            TypeError::class,
            'what vouches for a name answers a bool',
        ];
        yield 'a voucher that throws' => [
            static fn(): mixed => $standard->withheldBy(
                'token: a',
                static fn(): never => throw new RuntimeException('away'),
            ),
            RuntimeException::class,
            'away',
        ];
    }

    /**
     * @param Closure(): mixed $refused
     * @param class-string<Throwable> $class
     */
    #[DataProvider('refused')]
    public function testWhatIsNotTakenIsRefused(Closure $refused, string $class, string $message): void
    {
        try {
            $refused();
            self::fail('it was not refused');
        } catch (Throwable $thrown) {
            self::assertSame($class, $thrown::class);
            self::assertSame($message, $thrown->getMessage());
        }
    }

    public function testACallableThatFailedIsAskedNoMore(): void
    {
        $asked = 0;
        try {
            SecretText::of('a ')->andSecret(Secret::of('x'))->andSecret(Secret::of('y'))->redactedWith(
                static function () use (&$asked): never {
                    $asked++;
                    throw new RuntimeException('away');
                },
            );
            self::fail('it was not refused');
        } catch (RuntimeException $thrown) {
            self::assertSame('away', $thrown->getMessage());
        }
        self::assertSame(1, $asked);
    }

    public function testTheWithholderShowsItsMarker(): void
    {
        self::assertSame('[REDACTED]', Withholder::standard()->marker);
        // Read as PHP holds it, which the stub's declaration says nothing of.
        self::assertSame('[REDACTED]', constant(Withholder::class . '::REDACTED'));
        $worded = Withholder::marking('(set, not shown)');
        self::assertNotNull($worded);
        self::assertSame('(set, not shown)', $worded->marker);
        self::assertSame('token: (set, not shown)', $worded->withheld('token: abc123'));
        self::assertSame('Session: (set, not shown)', $worded->excerpt('Session: a b', 10));
        self::assertNull(Withholder::marking(''));
        self::assertNull(Withholder::marking(" \t"));
    }

    public function testTheWithholderAnswersTheCratesRules(): void
    {
        $standard = Withholder::standard();
        self::assertSame('token: [REDACTED]', $standard->withheld('token: abc123'));
        self::assertSame("a\ntoken: [REDACTED]", $standard->withheldText("a\r\ntoken: abc123\n"));
        self::assertSame('https://host/x?[REDACTED]', $standard->withoutQuery('https://host/x?key=1'));
        self::assertSame('https://[REDACTED]@host/', $standard->withoutCredentials('https://ana:x@host/'));
        self::assertSame('/tokens/[REDACTED]?[REDACTED]', $standard->pathWithoutCredentials('/tokens/x?a'));
        self::assertSame('Session: [REDACTED]', $standard->excerpt('Session: a b', 10));
        self::assertSame('é€', $standard->excerpt('é€😀', 2));
        self::assertSame('abc', $standard->excerpt('abc', PHP_INT_MAX));
        self::assertTrue(Withholder::isSecret('API_KEY'));
        self::assertFalse(Withholder::isSecret('HOST'));
        self::assertSame('apikey', Withholder::plainName('API-_ KEY'));
        self::assertSame(['https', 'ana:x', '@host/'], Withholder::login('https://ana:x@host/'));
        self::assertNull(Withholder::login('https://host/'));
        self::assertSame(1, preg_match('/' . Withholder::JWT . '/', ' eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ4In0.c2ln'));
    }

    public function testAStrictWithholderWithholdsWhatOnlyMayBeACredential(): void
    {
        $standard = Withholder::standard();
        $strict = $standard->strict();
        self::assertSame([false, true, true], [$standard->isStrict, $strict->isStrict, $strict->strict()->isStrict]);
        self::assertSame('/rsskey/x', $standard->pathWithoutCredentials('/rsskey/x'));
        self::assertSame('/rsskey/[REDACTED]', $strict->pathWithoutCredentials('/rsskey/x'));
        $worded = Withholder::marking('(set, not shown)')?->strict();
        self::assertSame('at (set, not shown)', $worded?->withheld('at a1a1a1a1a1a1a1a1a1a1'));
    }

    public function testTheWithholderReadsWhatIsNotUtf8AsItsReplacement(): void
    {
        self::assertSame("note: caf\u{FFFD}", Withholder::standard()->withheld("note: caf\xE9"));
        self::assertSame('token: [REDACTED]', Withholder::standard()->withheld("token: abc\xE9"));
    }

    public function testTheWithholderAsksWhichNamesKeepTheirValues(): void
    {
        $standard = Withholder::standard();
        $asked = [];
        $kept = $standard->withheldBy('mode: fast', static function (string $name) use (&$asked): bool {
            $asked[] = $name;

            return true;
        });
        self::assertSame('mode: fast', $kept);
        self::assertSame(['mode'], $asked);
        self::assertSame('mode: [REDACTED]', $standard->withheldBy('mode: fast', static fn(): bool => false));
    }

    public function testOnlyTheWithholderMakesOne(): void
    {
        $this->expectException(Exception::class);
        $this->expectExceptionMessage('You cannot instantiate this class from PHP.');
        new ReflectionClass(Withholder::class)->newInstance();
    }

    public function testAClassOfTheApplicationsIsShownAsTheSecretItHolds(): void
    {
        $key = new class (Secret::named('SIGNING_KEY', self::VALUE)) implements HoldsSecret {
            public function __construct(private readonly Secret $secret)
            {
            }

            public function name(): ?string
            {
                return $this->secret->name;
            }

            public function redacted(): string
            {
                return $this->secret->redacted();
            }

            public function __toString(): string
            {
                return $this->redacted();
            }

            public function jsonSerialize(): string
            {
                return $this->redacted();
            }
        };
        self::assertSame('SIGNING_KEY', $key->name());
        self::assertSame('"[REDACTED:SIGNING_KEY]"', json_encode($key));
        self::assertStringNotContainsString(self::VALUE, print_r($key, true) . var_export($key, true));
        $interface = new ReflectionClass(HoldsSecret::class);
        self::assertTrue($interface->isInterface());
        self::assertSame(['Stringable', 'JsonSerializable'], $interface->getInterfaceNames());
        self::assertSame(['name', 'redacted'], array_values(array_map(
            static fn(ReflectionMethod $method): string => $method->name,
            array_filter(
                $interface->getMethods(),
                static fn(ReflectionMethod $method): bool => $method->class === HoldsSecret::class,
            ),
        )));
    }

    public function testNoneIsWrittenTo(): void
    {
        $secret = Secret::of(self::VALUE);
        try {
            // @phpstan-ignore assign.propertyProtectedSet (written on purpose, to be refused)
            $secret->name = 'other';
            self::fail('it was written');
        } catch (Exception $refused) {
            self::assertSame('No setter available for this property.', $refused->getMessage());
        }
        try {
            // @phpstan-ignore property.notFound (written on purpose, to be refused)
            $secret->value = self::VALUE;
            self::fail('it was written');
        } catch (Throwable $refused) {
            self::assertSame(Error::class, $refused::class);
            self::assertStringContainsString('Cannot create dynamic property', $refused->getMessage());
        }
    }
}
