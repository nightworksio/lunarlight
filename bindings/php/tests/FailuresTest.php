<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Error;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\MessageFormat\PluralForms;
use Lunarlight\MessageFormat\Unevaluable;
use Lunarlight\OpenId\Refused as TokenRefused;
use Lunarlight\OpenId\Rules as TokenRules;
use Lunarlight\OpenId\Timing;
use Lunarlight\Redact\InvalidRule;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Rules;
use Lunarlight\Redact\TooMany;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Stopped;
use Lunarlight\Tests\Support\Tables;
use Lunarlight\Tests\Support\Vector;
use Lunarlight\Webhook\Jwks;
use Lunarlight\Webhook\OpenId;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Scheme;
use Lunarlight\Webhook\Seen;
use Lunarlight\Webhook\Signer;
use Lunarlight\Webhook\Verifier;
use PHPUnit\Framework\TestCase;
use Psr\Clock\ClockInterface;
use ReturnTypeWillChange;
use RuntimeException;
use stdClass;
use TypeError;
use ValueError;

/**
 * What the extension cannot do, it says: nothing that failed is answered as nothing, as
 * zero or as the first second of 1970, which are right answers to other questions.
 */
final class FailuresTest extends TestCase
{
    private const string NO_CLOCK = 'a Lunarlight\\Clock\\Clock or a Psr\\Clock\\ClockInterface was expected';

    public function testALineHasNoLengthBelowZero(): void
    {
        $redactor = new Redactor(new Rules('[X]'));
        $none = $redactor->stream(0);
        self::assertSame("[X]\n\n[X]", $none->push("a\n\nb") . $none->finish(), 'none is the fewest');
        foreach ([-1, PHP_INT_MIN] as $longest) {
            try {
                $redactor->stream($longest);
                self::fail("{$longest} bytes is a length");
            } catch (ValueError $refused) {
                self::assertSame(
                    "a stream reads lines of 0 bytes or more whole, and {$longest} is fewer",
                    $refused->getMessage(),
                    'as the package words it',
                );
            }
        }
    }

    /** Read lossily it would be looked for as another value, and stay in every line. */
    public function testAKnownValueThatIsNoTextIsNotLookedForAsAnother(): void
    {
        foreach ([
            [["\xFF secret"], 'a known value'],
            [["\xFF" => 'secret'], 'the name of a known value'],
            [["\xFF" => ['secret']], 'the name of a known value'],
        ] as [$known, $what]) {
            try {
                new Redactor(new Rules(known: $known));
                self::fail("{$what} was taken");
            } catch (TypeError $refused) {
                self::assertSame(
                    "{$what} is not UTF-8, which the engine's rules cannot look for",
                    $refused->getMessage(),
                );
            }
        }
    }

    public function testADateThatDoesNotSayItsInstantIsNotReadAsAnother(): void
    {
        $verifier = new Verifier('stripe', 'whsec_' . 'n0t-a-real-one');
        $unreadable = new class ('2026-01-01T00:00:00Z') extends DateTimeImmutable {
            public function format(string $format): string
            {
                return $format === 'u' ? 'soon' : parent::format($format);
            }
        };
        $clock = new Stopped($unreadable);
        try {
            $verifier->verify([], '', null, $clock);
            self::fail('the date was read');
        } catch (Refused $refused) {
            self::fail("the date was read, and the delivery refused as {$refused->reason->value}");
            // @phpstan-ignore catch.neverThrown (an Error, which no @throws names)
        } catch (Error $failed) {
            self::assertSame("the date cannot be read: format('u') answered no microseconds", $failed->getMessage());
        }
        // @phpstan-ignore deadCode.unreachable (reached by the Error above, which no @throws names)
        $timeless = new class ('2026-01-01T00:00:00Z') extends DateTimeImmutable {
            #[ReturnTypeWillChange]
            public function getTimestamp(): mixed
            {
                return 'soon';
            }
        };
        $clock = new Stopped($timeless);
        try {
            $verifier->verify([], '', null, $clock);
            self::fail('the date was read');
        } catch (Error $failed) {
            self::assertSame('the date cannot be read: getTimestamp() answered no whole number', $failed->getMessage());
        }
        $clock = Stopped::at('2026-01-01T00:00:00.5Z');
        try {
            $verifier->verify([], '', null, $clock);
            self::fail('nothing was signed');
        } catch (Refused $refused) {
            self::assertSame('missing', $refused->reason->value, 'a date that says it is read');
        }
    }

    /** An instant handed over as a value is a date, and nothing else is. */
    public function testAnInstantHandedOverIsADate(): void
    {
        $signer = new Signer('stripe', 'whsec_' . 'n0t-a-real-one');
        try {
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            $signer->sign('', '2026-01-01T00:00:00Z');
            self::fail('a text was read as a date');
            // @phpstan-ignore catch.neverThrown (a TypeError, which no @throws names)
        } catch (TypeError $refused) {
            self::assertSame('a DateTimeInterface was expected', $refused->getMessage());
        }
    }

    public function testWhatAClockThrowsReachesTheCallerAsItIs(): void
    {
        foreach (self::verifiers() as $asked => $verify) {
            try {
                $verify(self::stopped());
                self::fail("{$asked} read the time of a clock that threw");
            } catch (RuntimeException $thrown) {
                self::assertSame('the clock has stopped', $thrown->getMessage(), $asked);
                self::assertNull($thrown->getPrevious(), $asked);
            }
        }
    }

    public function testWhatIsNoClockOrADateBeyondTheEnginesYearsIsRefused(): void
    {
        $noClock = self::NO_CLOCK;
        $beyond = 'the date is outside the years the engine reads';
        foreach (self::verifiers() as $asked => $verify) {
            foreach ([
                ['2026-01-01T00:00:00Z', $noClock],
                [new DateTimeImmutable('2026-01-01T00:00:00Z'), $noClock],
                [new stdClass(), $noClock],
                [new Stopped(new DateTimeImmutable('@0')->setDate(10_000, 1, 1)), $beyond],
                [new Stopped(new DateTimeImmutable('@0')->setDate(-10_000, 1, 1)), $beyond],
            ] as [$clock, $message]) {
                try {
                    $verify($clock);
                    self::fail("{$asked} read the time");
                } catch (TypeError $refused) {
                    self::assertSame($message, $refused->getMessage(), $asked);
                }
            }
        }
    }

    /**
     * A check of a delivery and of the token it carries, each by the name of its class, told the time by what
     * it is handed.
     *
     * @return array<string, Closure(mixed): object>
     */
    private static function verifiers(): array
    {
        $verifier = new Verifier('stripe', 'whsec_' . 'n0t-a-real-one');
        $keys = Jwks::read('{"keys":[]}');
        $google = OpenId::google('https://hooks.example', 'pusher@example.iam.gserviceaccount.com');

        return [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'Verifier' => static fn(mixed $clock): object => $verifier->verify([], '', null, $clock),
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'OpenId' => static fn(mixed $clock): object => $google->verify([], $keys, $clock),
        ];
    }

    /**
     * The engine refuses known values it cannot look for at once, which takes more of them than
     * a test holds in memory. So what is held here is what the extension calls for it: the
     * package's own factory, by its name, with the engine's kind and wording.
     */
    public function testKnownValuesThatAreTooManyAreRefusedByThePackagesOwnException(): void
    {
        $callable = [InvalidRule::class, 'known'];
        self::assertIsCallable($callable);
        $refused = $callable();
        // @phpstan-ignore staticMethod.alreadyNarrowedType (the extension is held to what the stub declares)
        self::assertInstanceOf(InvalidRule::class, $refused);
        self::assertSame('known', $refused->reason);
        self::assertSame('the known values are too many or too long to be looked for at once', $refused->getMessage());
    }

    public function testAValueOfMoreValuesThanAreReadIsRefused(): void
    {
        $redactor = new Redactor(new Rules('[X]'));
        $most = array_fill(0, 999_999, 1);
        self::assertAnswered($most, $redactor->value($most), 'the list and each of its items is as many as are read');
        $held = array_fill(0, 999_998, 1);
        self::assertAnswered(
            ['password' => '[X]', 'kept' => $held],
            $redactor->value(['password' => [1, 2, 3], 'kept' => $held]),
            'what a key removes is not read',
        );
        foreach ([[...$most, 1], ['kept' => $held, 'one' => 1], ['kept' => $held, 'one' => '[X]']] as $more) {
            try {
                $redactor->value($more);
                self::fail('one more than are read was read');
            } catch (TooMany $refused) {
                self::assertSame(
                    'the value holds more than 1000000 values, which is more than is read',
                    $refused->getMessage(),
                );
            }
        }
        self::assertAnswered(
            ['kept' => $held, 'password' => '[X]', 'token' => '[X]'],
            $redactor->value(['kept' => $held, 'password' => '[X]', 'token' => 'abc']),
            'what a key removes is not read, the marker no more than another',
        );
    }

    /**
     * That `answer` is `expected`, a value of a million values, compared whole and at once. A
     * failed `assertSame` writes both sides out and compares them line by line, which for a
     * million values takes minutes: a wrong answer would hold the suite past any bound rather
     * than fail it.
     */
    private static function assertAnswered(mixed $expected, mixed $answer, string $message): void
    {
        self::assertTrue($answer === $expected, $message);
    }

    public function testTheRulesOfATokenAreNotMadeOfWhatIsNoRule(): void
    {
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $rules = static fn(array $with = []): TokenRules => new TokenRules(...[
            'issuers' => ['https://issuer.example'],
            'audiences' => ['us'],
            'party' => null,
            'nonce' => null,
            'algorithms' => ['EdDSA'],
            'within' => ['leeway' => 60, 'maxAge' => null, 'lifetime' => null],
            'claims' => [],
            ...$with,
        ]);
        $rules();
        $rules(['within' => ['fewestRsaBits' => PHP_INT_MAX, 'profile' => 'jwt']]);
        $rules(['within' => ['fewestRsaBits' => null, 'profile' => null]]);
        $refused = [
            [['issuers' => []], ValueError::class, 'an ID token is held to one issuer and one audience at least'],
            [['audiences' => []], ValueError::class, 'an ID token is held to one issuer and one audience at least'],
            [
                ['algorithms' => ['EdDSA', 'none']],
                ValueError::class,
                'a token is signed with RS256, RS384, RS512, PS256, PS384, PS512, ES256, ES384 or EdDSA',
            ],
            [['within' => ['leeway' => -1]], ValueError::class, 'a duration is a number of seconds, from zero'],
            [['within' => ['maxAge' => -1]], ValueError::class, 'a duration is a number of seconds, from zero'],
            [
                ['within' => ['lifetime' => PHP_INT_MIN]],
                ValueError::class,
                'a duration is a number of seconds, from zero',
            ],
            [['within' => ['leeway' => 'soon']], TypeError::class, 'a duration is a whole number of seconds'],
            [
                ['within' => ['fewestRsaBits' => -1]],
                ValueError::class,
                'a number of bits is a whole number, from zero',
            ],
            [['within' => ['fewestRsaBits' => 2.5]], TypeError::class, 'a number of bits is a whole number'],
            [['within' => ['profile' => 'saml']], ValueError::class, 'a token is held to the profile id_token or jwt'],
            [['within' => ['profile' => 1]], TypeError::class, 'a profile is a text'],
            [['claims' => ['repository' => 1]], TypeError::class, 'a claim is held to a pattern that is a text'],
        ];
        foreach ($refused as [$with, $class, $message]) {
            try {
                $rules($with);
                self::fail("it was made, though {$message}");
            } catch (ValueError|TypeError $thrown) {
                self::assertSame($class, $thrown::class);
                self::assertSame($message, $thrown->getMessage());
            }
        }
    }

    public function testATokenThatIsNoTextIsMalformedInTheEnginesWords(): void
    {
        $rules = new TokenRules(['https://issuer.example'], ['us'], null, null, ['EdDSA'], [], []);
        $refusals = Tables::of('openid')['REFUSALS'] ?? null;
        self::assertIsArray($refusals);
        $said = array_column($refusals, 1, 0)['malformed'] ?? null;
        self::assertIsString($said);
        foreach ([
            'check' => static fn(): object => $rules->check("\xFF.\xFF.\xFF", '{"keys":[]}'),
            'screen' => static fn(): object => $rules->screen("\xFF.\xFF.\xFF"),
        ] as $asked => $read) {
            try {
                $read();
                self::fail("{$asked} read it");
            } catch (TokenRefused $refused) {
                self::assertSame('malformed', $refused->reason->value, $asked);
                self::assertSame('id_token', $refused->what, $asked);
                self::assertSame(strtr($said, ['{what}' => 'id_token']), $refused->getMessage(), $asked);
            }
        }
    }

    public function testAnIdTokenIsToldTheTimeByTheExtensionsClockOrOneOfPsr20AndByNothingElse(): void
    {
        // A token that holds for the first 100 seconds of 1970, and at no moment PHP's clock tells.
        $input = Vector::read(Files::repository('vectors/openid/check/at-1970-the-token-is-issued.json'))->input;
        $within = ['leeway' => $input->number('leeway')];
        [$issuers, $audiences] = [$input->texts('issuers'), $input->texts('audiences')];
        $rules = new TokenRules($issuers, $audiences, null, null, ['EdDSA'], $within, []);
        $token = $input->text('token');
        $keys = Vector::json($input->any('jwks'));
        $told = [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'check' => static fn(mixed $clock): object => $rules->check($token, $keys, $clock),
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'screen' => static fn(mixed $clock): object => $rules->screen($token, $clock),
        ];
        $stopped = self::stopped();
        foreach ($told as $asked => $tell) {
            self::assertIsObject($tell(Stopped::at($input->text('now'))), $asked);
            self::assertIsObject($tell(new StoppedClock(new DateTimeImmutable($input->text('now')))), $asked);
            foreach ([new DateTimeImmutable($input->text('now')), $input->text('now'), new stdClass()] as $clock) {
                try {
                    $tell($clock);
                    self::fail("{$asked} was told the time by what is no clock");
                } catch (TypeError $refused) {
                    self::assertSame(self::NO_CLOCK, $refused->getMessage(), $asked);
                }
            }
            try {
                $tell($stopped);
                self::fail("{$asked} was told the time by a clock that threw");
            } catch (RuntimeException $thrown) {
                self::assertSame('the clock has stopped', $thrown->getMessage(), $asked);
                self::assertNull($thrown->getPrevious(), $asked);
            }
            try {
                $tell(null);
                self::fail("{$asked} took the token at this moment");
            } catch (TokenRefused $refused) {
                self::assertSame(Timing::Expired, $refused->timing, $asked);
            }
        }
    }

    /** A clock of PSR-20 that throws where it is asked the time. */
    private static function stopped(): ClockInterface
    {
        return new class implements ClockInterface {
            public function now(): DateTimeImmutable
            {
                throw new RuntimeException('the clock has stopped');
            }
        };
    }

    /** A store's own error may quote what it connects with: the package says what of it is kept. */
    public function testWhatAStoreThrewIsWithheldByThePackage(): void
    {
        $verified = new Verifier(Scheme::body('X-Acme'), 'key')
            ->verify(['X-Acme' => hash_hmac('sha256', 'body', 'key')], 'body');
        $store = new class implements Seen {
            public function insert(string $id, DateTimeImmutable $until): bool
            {
                throw new RuntimeException('no route to redis://:hunter2@cache.internal');
            }

            public function release(string $id): void
            {
                throw new RuntimeException('no route to redis://:hunter2@cache.internal');
            }
        };
        try {
            $verified->once($store, new DateTimeImmutable());
            self::fail('it was kept');
        } catch (Refused $refused) {
            self::assertSame('unkept', $refused->reason->value);
            self::assertSame(
                'RuntimeException: no route to redis://[REDACTED]@cache.internal',
                $refused->getPrevious()?->getMessage(),
            );
            self::assertStringNotContainsString('hunter2', (string) $refused);
        }
        try {
            $verified->release($store);
            self::fail('it was forgotten');
        } catch (Refused $refused) {
            self::assertSame('unkept', $refused->reason->value);
            self::assertStringNotContainsString('hunter2', (string) $refused);
        }
    }

    /** A count is 64 bits without a sign, which no PHP integer holds, so it is decimal text. */
    public function testACountThatIsNoneIsNotReadAsAnother(): void
    {
        $forms = PluralForms::parse('nplurals=2; plural=n / (n - 2);');
        self::assertSame(
            '18446744073709551615',
            PluralForms::parse('nplurals=2; plural=n;')->evaluate('18446744073709551615'),
        );
        self::assertSame('0', $forms->evaluate('0'));
        self::assertSame(0, $forms->form('2'), 'gettext takes the first form where there is no value');
        foreach (['', '-1', '+1', ' 1', '1.5', '0x1', '18446744073709551616'] as $count) {
            foreach ([$forms->evaluate(...), $forms->form(...)] as $asked) {
                try {
                    $asked($count);
                    self::fail("{$count} was read as a count");
                } catch (ValueError $refused) {
                    self::assertStringContainsString('is no count', $refused->getMessage());
                }
            }
        }
        try {
            $forms->evaluate('2');
            self::fail('it has a value');
        } catch (Unevaluable $none) {
            self::assertSame('division_by_zero', $none->reason);
        }
        try {
            $forms->categories('not a tag');
            self::fail('it is a locale');
        } catch (ValueError) {
            self::addToAssertionCount(1);
        }
    }
}
