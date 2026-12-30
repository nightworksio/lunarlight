<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use Closure;
use Error;
use Exception;
use InvalidArgumentException;
use JsonSerializable;
use Lunarlight\Redact\Checked;
use Lunarlight\Redact\Checksum;
use Lunarlight\Redact\Gate;
use Lunarlight\Redact\InvalidRule;
use Lunarlight\Redact\Keys;
use Lunarlight\Redact\Leak;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Rules;
use Lunarlight\Redact\Shape;
use Lunarlight\Redact\TooMany;
use OverflowException;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionMethod;
use RuntimeException;
use Stringable;
use Throwable;
use TypeError;
use ValueError;

/**
 * `TooMany`, `InvalidRule`, `Leak`, `Checked` and `Checksum` of `Lunarlight\Redact\`, which the
 * extension declares: each refusal says what the engine says of it, whether the engine or a
 * caller makes it, and only a gate makes a `Checked`.
 */
final class RedactRefusalsTest extends TestCase
{
    public function testARefusalOfTooManyOrOfALeakSaysWhatTheEngineSays(): void
    {
        $tooMany = new TooMany();
        // @phpstan-ignore staticMethod.alreadyNarrowedType (the extension is held to what the stub declares)
        self::assertInstanceOf(OverflowException::class, $tooMany);
        // @phpstan-ignore staticMethod.alreadyNarrowedType (the extension is held to what the stub declares)
        self::assertSame('too_many', TooMany::KIND);
        self::assertMatchesRegularExpression(
            '/^the value holds more than \d+ values, which is more than is read$/',
            $tooMany->getMessage(),
        );
        $leak = new Leak();
        // @phpstan-ignore staticMethod.alreadyNarrowedType (the extension is held to what the stub declares)
        self::assertInstanceOf(RuntimeException::class, $leak);
        // @phpstan-ignore staticMethod.alreadyNarrowedType (the extension is held to what the stub declares)
        self::assertSame('leak', Leak::KIND);
        self::assertSame('the text holds a known secret', $leak->getMessage());
        foreach ([TooMany::class, Leak::class, InvalidRule::class, Checked::class] as $class) {
            self::assertTrue((new ReflectionClass($class))->isFinal(), $class);
        }
    }

    public function testARuleThatCannotBeMadeIsRefusedAsTheFactoriesMakeIt(): void
    {
        foreach ([
            'marker' => [static fn(): Redactor => new Redactor(new Rules("\n")), InvalidRule::marker("\n")],
            'marker_key' => [
                static fn(): Redactor => new Redactor(new Rules()->withMarkerKey(str_repeat("\xFF", 31))),
                InvalidRule::markerKey(),
            ],
            'pattern' => [static fn(): Shape => new Shape('broken', '(', null, null), null],
        ] as $kind => [$refused, $made]) {
            try {
                $refused();
                self::fail("{$kind} was taken");
            } catch (InvalidRule $error) {
                // @phpstan-ignore staticMethod.alreadyNarrowedType (the extension is held to what the stub declares)
                self::assertInstanceOf(InvalidArgumentException::class, $error);
                self::assertSame($kind, $error->reason);
                if ($made !== null) {
                    self::assertSame($made->getMessage(), $error->getMessage());
                    self::assertSame($kind, $made->reason);
                }
            }
        }
        self::assertSame(
            '"\n" cannot stand in place of a credential; use one line of text, 3 bytes or more, that does not end'
                . ' the way it or another marker begins, such as [REDACTED]',
            InvalidRule::marker("\n")->getMessage(),
        );
        self::assertSame('the pattern of the shape x cannot be read: y', InvalidRule::pattern('x', 'y')->getMessage());
        self::assertSame('marker_key', InvalidRule::markerKey()->reason);
        self::assertSame(
            'the key markers are drawn with is shorter than 32 bytes',
            InvalidRule::markerKey()->getMessage(),
        );
        self::assertSame('known', InvalidRule::known()->reason);
        self::assertSame(
            'the known values are too many or too long to be looked for at once',
            InvalidRule::known()->getMessage(),
        );
    }

    public function testOnlyAGateMakesACheckedText(): void
    {
        $gate = new Gate(['hunter2']);
        $checked = $gate->check('a text');
        // @phpstan-ignore staticMethod.alreadyNarrowedType (the extension is held to what the stub declares)
        self::assertInstanceOf(Checked::class, $checked);
        // @phpstan-ignore staticMethod.alreadyNarrowedType (the extension is held to what the stub declares)
        self::assertInstanceOf(Stringable::class, $checked);
        // @phpstan-ignore staticMethod.alreadyNarrowedType (the extension is held to what the stub declares)
        self::assertInstanceOf(JsonSerializable::class, $checked);
        self::assertSame('a text', $checked->text);
        self::assertSame('a text', (string) $checked);
        self::assertSame('"a text"', json_encode($checked));
        self::assertSame("\xff", $gate->check("\xff")->text, 'a text that is not UTF-8 is checked as bytes');
        try {
            $gate->check('the password is aHVudGVyMg==');
            self::fail('a secret in Base64 passed');
        } catch (Leak $leak) {
            self::assertStringNotContainsString('hunter2', (string) $leak);
        }
        $redactor = new Redactor(new Rules(keys: Keys::none(), shapes: []));
        self::assertSame('no secret', $gate->redacted($redactor, 'no secret')->text);
        $this->expectException(Leak::class);
        $gate->redacted($redactor, 'hunter2');
    }

    public function testAnObjectOnlyTheExtensionMakesIsNotMadeAgainByItsConstructor(): void
    {
        $seen = (new Redactor())->scan('password=hunter2');
        foreach ([InvalidRule::known(), (new Gate([]))->check('x'), ...$seen] as $made) {
            try {
                (new ReflectionMethod($made, '__construct'))->invoke($made);
                self::fail($made::class . ' was made again');
            } catch (Error $error) {
                self::assertSame(Error::class, $error::class);
                self::assertSame('the object is not made: only the extension makes one', $error->getMessage());
            }
        }
    }

    public function testAChecksumThereIsNoneOfIsAValueErrorInTheEnginesWords(): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('there is no checksum nope');
        new Shape('iban', '[A-Z]{2}[0-9]{2}', null, 'nope');
    }

    /** @return iterable<string, array{Closure(): mixed, class-string<Throwable>}> */
    public static function misused(): iterable
    {
        // @phpstan-ignore new.privateConstructor (made by a caller on purpose, to be refused)
        yield 'a refusal of rules made by a caller' => [static fn(): InvalidRule => new InvalidRule(), Error::class];
        // @phpstan-ignore new.privateConstructor (made by a caller on purpose, to be refused)
        yield 'a checked text made by a caller' => [static fn(): Checked => new Checked(), Error::class];
        // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
        yield 'too many of something' => [static fn(): TooMany => new TooMany(1), ArgumentCountError::class];
        // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
        yield 'a leak of something' => [static fn(): Leak => new Leak(1), ArgumentCountError::class];
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        yield 'a marker that is no text' => [static fn(): InvalidRule => InvalidRule::marker([]), TypeError::class];
        yield 'a checked text serialised' => [
            static fn(): string => serialize((new Gate([]))->check('x')),
            Exception::class,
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

    public function testEachChecksumIsNamedAsTheEngineNamesIt(): void
    {
        self::assertSame(['iban', 'bsn'], array_column(Checksum::cases(), 'value'));
        $shape = new Shape('iban', '[A-Z]{2}[0-9]{2}[A-Z0-9 ]+', null, Checksum::Iban->value);
        $redactor = new Redactor(new Rules(keys: Keys::none(), shapes: [$shape]));
        self::assertSame('pay [REDACTED] by Friday', $redactor->text('pay NL91ABNA0417164300 by Friday'));
        self::assertSame('pay NL91ABNA0417164301 by Friday', $redactor->text('pay NL91ABNA0417164301 by Friday'));
    }
}
