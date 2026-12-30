<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use Closure;
use Error;
use Lunarlight\Ident\Country;
use Lunarlight\Ident\Dialling;
use Lunarlight\Ident\Gtin;
use Lunarlight\Ident\Iban;
use Lunarlight\Ident\IdentError;
use Lunarlight\Ident\Kvk;
use Lunarlight\Ident\Phone;
use Lunarlight\Ident\Postcode;
use Lunarlight\Ident\Reading;
use Lunarlight\Ident\Reason;
use Lunarlight\Ident\Restricted;
use Lunarlight\Ident\Scheme;
use Lunarlight\Ident\Sums;
use Lunarlight\Ident\Vat;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Problem\Problem;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\TestCase;
use ReflectionMethod;
use RuntimeException;

/**
 * What each of the extension's ident classes answers, held to the value: the crate's tables, each
 * identifier as it is read and written, a plan of dialling as it is made, the sums, and a refusal
 * with its words and its problem, each with a value no default holds, so that a method that
 * answered anything else would be told apart.
 */
final class IdentAnswersTest extends TestCase
{
    public function testTheBoundsAreTheCratesOwn(): void
    {
        $tables = Tables::of('ident');

        self::assertSame(
            [
                $tables['MOST_BYTES'] ?? null,
                $tables['LEAST_PHONE_DIGITS'] ?? null,
                $tables['MOST_PHONE_DIGITS'] ?? null,
                $tables['MOST_PREFIX_DIGITS'] ?? null,
                $tables['TRUNK'] ?? null,
                $tables['EXIT'] ?? null,
                $tables['TRUNK_DIGIT'] ?? null,
            ],
            [
                Reading::MOST_BYTES,
                Phone::LEAST_DIGITS,
                Phone::MOST_DIGITS,
                Dialling::MOST_PREFIX_DIGITS,
                Dialling::TRUNK,
                Dialling::EXIT,
                Phone::TRUNK_DIGIT,
            ],
        );
    }

    public function testWhatIsReadPastAndWhatIsNeverGivenOutAreTheCratesOwn(): void
    {
        $tables = Tables::of('ident');

        self::assertSame($tables['SPACES'] ?? null, Reading::spaces());
        self::assertSame($tables['SEPARATORS'] ?? null, Reading::separators());
        self::assertSame($tables['PHONE_SEPARATORS'] ?? null, Phone::separators());
        self::assertSame($tables['POSTCODE_UNISSUED'] ?? null, Postcode::unissued());
        self::assertSame($tables['GTIN_LENGTHS'] ?? null, Gtin::lengths());
        self::assertSame(
            $tables['IBAN_LENGTHS'] ?? null,
            array_map(null, array_keys(Iban::lengths()), array_values(Iban::lengths())),
        );
    }

    public function testEachCaseIsNamedAndSaysWhatTheCrateSays(): void
    {
        $tables = Tables::of('ident');

        self::assertSame(
            $tables['KINDS'] ?? null,
            array_map(static fn(Reason $reason): array => [$reason->value, $reason->says()], Reason::cases()),
        );
        self::assertSame(
            $tables['SCHEMES'] ?? null,
            array_map(
                static fn(Scheme $scheme): array => [$scheme->value, $scheme->called(), $scheme->says()],
                Scheme::cases(),
            ),
        );
        self::assertSame(
            $tables['COUNTRIES'] ?? null,
            array_map(static fn(Country $country): array => [$country->value, $country->iso()], Country::cases()),
        );
        self::assertSame(
            $tables['RESTRICTED'] ?? null,
            array_map(static fn(Restricted $restricted): string => $restricted->value, Restricted::cases()),
        );
    }

    public function testAGtinIsHeldAtItsLengthAndWrittenAtFourteen(): void
    {
        $gtin = Gtin::read('0 12345 67890 5');

        self::assertSame(['012345678905', '00012345678905', null], [
            $gtin->text,
            $gtin->fourteen(),
            $gtin->restricted(),
        ]);
        self::assertSame('012345678905', (string) $gtin);
        self::assertSame(Restricted::Region, Gtin::read('2001234567893')->restricted());
        self::assertSame(Restricted::Company, Gtin::read('0412345678903')->restricted());
    }

    public function testAnIbanIsHeldElectronicallyAndPrintedInFours(): void
    {
        $iban = Iban::read('nl91 abna 0417 1643 00');

        self::assertSame(
            ['NL91ABNA0417164300', 'NL', 'ABNA0417164300', 'NL91 ABNA 0417 1643 00', 'NL91ABNA0417164300'],
            [$iban->text, $iban->country, $iban->bban, $iban->printed(), (string) $iban],
        );
        self::assertSame(18, Iban::lengths()['NL'] ?? null);
    }

    public function testAKvkNumberAndAPostcodeAreWrittenAsTheyAreGiven(): void
    {
        self::assertSame(['01234567', '01234567'], [Kvk::read('0123 4567')->text, (string) Kvk::read('01234567')]);
        $postcode = Postcode::read('2601dc');
        self::assertSame(['2601 DC', '2601', 'DC', '2601 DC'], [
            $postcode->text,
            $postcode->digits,
            $postcode->letters,
            (string) $postcode,
        ]);
    }

    public function testAVatNumberIsReadWithItsPrefixOrInItsCountry(): void
    {
        $vat = Vat::read('nl 0000.99998.B57');
        self::assertSame(['NL000099998B57', Country::Netherlands, '000099998B57', 'NL000099998B57'], [
            $vat->text,
            $vat->country,
            $vat->number,
            (string) $vat,
        ]);
        $greek = Vat::readIn(Country::Greece, 'GR094259216');
        self::assertSame(['EL094259216', 'GR'], [$greek->text, $greek->country->iso()]);
        self::assertSame(
            [Country::Greece, null, Country::Greece, null, Country::NorthernIreland],
            [
                Vat::countryOfPrefix('el'),
                Vat::countryOfPrefix('GR'),
                Vat::countryOfIso('gr'),
                Vat::countryOfIso('GB'),
                Vat::countryOfPrefix('XI'),
            ],
        );
    }

    public function testAPlanOfDiallingIsHeldAsItWasMade(): void
    {
        $plan = self::plan(1)->withTrunk('') ?? throw new RuntimeException('a plan');
        $plan = $plan->withExit('011') ?? throw new RuntimeException('a plan');

        self::assertSame([1, '', '011'], [$plan->code, $plan->trunk, $plan->exit]);
        self::assertSame([31, '0', '00'], [self::plan(31)->code, self::plan(31)->trunk, self::plan(31)->exit]);
        self::assertSame([null, null, null, null], [
            Dialling::of(0),
            Dialling::of(1000),
            self::plan(31)->withTrunk('00000'),
            self::plan(31)->withExit(''),
        ]);
    }

    public function testAPhoneNumberIsReadWhereItIsWrittenAndDialledFromAnywhere(): void
    {
        $phone = Phone::readIn('06-12345678', self::plan(31));

        self::assertSame(['+31612345678', '31612345678', '+31612345678'], [
            $phone->text,
            $phone->digits,
            (string) $phone,
        ]);
        self::assertSame('0612345678', $phone->dialledFrom(self::plan(31)));
        self::assertSame('0031612345678', $phone->dialledFrom(self::plan(32)));
        self::assertSame('+31612345678', Phone::read('+31 (0)6 1234 5678')->text);
    }

    public function testTheSumsAnswerTheSumAlone(): void
    {
        self::assertSame([true, false, true], [
            Sums::elevenTest('111222333'),
            Sums::elevenTest('111222334'),
            Sums::elevenTest('000000000'),
        ]);
        self::assertSame([1, null], [Sums::mod97And10('ABNA0417164300NL91'), Sums::mod97And10('abc')]);
        self::assertSame([true, false, false], [
            Sums::realDate(2024, 2, 29),
            Sums::realDate(2023, 2, 29),
            Sums::realDate(-1, 1, 1),
        ]);
    }

    public function testARefusalSaysWhichIdentifierAndWhatIsWrong(): void
    {
        $refused = self::refused(static fn(): mixed => Iban::read('NL91ABNA0417164301'));

        self::assertSame(
            [Scheme::Iban, Reason::Check, Reason::Check, 'check', 'not an IBAN: its check digits do not hold'],
            [$refused->scheme, $refused->reason, $refused->reason(), $refused->kind(), $refused->getMessage()],
        );
        self::assertSame(
            [
                'id' => 'ident.refused',
                'arguments' => [
                    'scheme' => ['id' => 'ident.scheme.iban', 'arguments' => []],
                    'fault' => ['id' => 'ident.kind.check', 'arguments' => []],
                ],
            ],
            $refused->said(),
        );
        self::assertSame(
            'not a phone number: it is not written in international form, and is no national number where it is read',
            self::refused(static fn(): mixed => Phone::readIn('612345678', self::plan(31)))->getMessage(),
        );
    }

    public function testARefusalExplainsItselfAsTheCrateDoes(): void
    {
        $code = Code::declare('ACME_E0013', 422, 'No account', 'Give another account.', 'https://acme.example/errors');
        $refusals = [
            [
                static fn(): mixed => Iban::read('NL91ABNA0417164301'),
                'The IBAN is not valid.',
                'Check it against where it is written: a character is most likely mistyped, or two are swapped.',
            ],
            [
                static fn(): mixed => Iban::read('ZZ91'),
                'The IBAN is not valid.',
                "Check the country's letters it starts with.",
            ],
            [
                static fn(): mixed => Phone::readIn('612345678', self::plan(31)),
                'The phone number is not valid.',
                "Write it in international form, with + and the country's calling code.",
            ],
            [
                static fn(): mixed => Postcode::read('26'),
                'The postcode is not valid.',
                'Give it as it is written where it comes from, its letters and digits and nothing else.',
            ],
        ];
        foreach ($refusals as [$read, $what, $todo]) {
            $refused = self::refused($read);
            $explained = self::explain($refused, $code);
            self::assertSame(
                ['ACME_E0013', $what, 'It was not taken, and nothing was done with it.', $todo, $refused->getMessage()],
                [$explained->code->code, $explained->what, $explained->means, $explained->todo, $explained->detail()],
            );
        }
    }

    public function testAMethodOfACaseTakesNoArguments(): void
    {
        foreach ([[Scheme::Iban, 'called'], [Country::Greece, 'iso']] as [$case, $name]) {
            try {
                // Called as reflection calls it, which hands the arguments on as any call does.
                new ReflectionMethod($case, $name)->invoke($case, 'GR');
                self::fail("{$name}() took what it was given");
            } catch (ArgumentCountError $refused) {
                self::assertSame(
                    $case::class . "::{$name}() expects exactly 0 arguments, 1 given",
                    $refused->getMessage(),
                );
            }
        }
        self::assertSame(['IBAN', 'GR'], [Scheme::Iban->called(), Country::Greece->iso()]);
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        $scope = self::class;
        foreach ([
            IdentError::class,
            Gtin::class,
            Iban::class,
            Kvk::class,
            Postcode::class,
            Vat::class,
            Dialling::class,
            Phone::class,
            Reading::class,
            Sums::class,
        ] as $class) {
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
        }
    }

    /** What making an object of `class` from outside the extension throws, by its message. */
    private static function made(string $class): string
    {
        try {
            new $class();
        } catch (Error $refused) {
            return $refused->getMessage();
        }
        self::fail("{$class} was made");
    }

    /** How the country of calling code `code` dials, by ITU-T's prefixes. */
    private static function plan(int $code): Dialling
    {
        return Dialling::of($code) ?? throw new RuntimeException("a plan of {$code}");
    }

    /** `error`, explained as the problem `code`, through the interface alone. */
    private static function explain(Explain $error, Code $code): Problem
    {
        return $error->explain($code);
    }

    /** @param Closure(): mixed $read */
    private static function refused(Closure $read): IdentError
    {
        try {
            $read();
        } catch (IdentError $refused) {
            return $refused;
        }
        self::fail('the identifier was read');
    }
}
