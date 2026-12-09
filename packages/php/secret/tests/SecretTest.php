<?php

declare(strict_types=1);

namespace Lunarlight\Secret\Tests;

use LogicException;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use stdClass;

/** Nothing here prints a value, by any route PHP has for showing one. */
final class SecretTest extends TestCase
{
    private const string VALUE = 'specimen-value-1234';

    public function testASecretShowsItsNameAndNeverItsValue(): void
    {
        $secret = Secret::named('API_TOKEN', self::VALUE);
        self::assertSame('API_TOKEN', $secret->name);
        self::assertSame(self::VALUE, $secret->expose());
        self::assertSame('[REDACTED:API_TOKEN]', $secret->redacted());
        self::assertSame('[REDACTED:API_TOKEN]', (string) $secret);
        self::assertSame('"[REDACTED:API_TOKEN]"', json_encode($secret));
        self::assertSame(['name' => 'API_TOKEN', 'value' => '[REDACTED:API_TOKEN]'], $secret->__debugInfo());
    }

    public function testASecretWithNoNameShowsTheMarkerAlone(): void
    {
        $secret = Secret::of(self::VALUE);
        self::assertNull($secret->name);
        self::assertSame(self::VALUE, $secret->expose());
        self::assertSame(Secret::REDACTED, $secret->redacted());
        self::assertSame('[REDACTED]', (string) $secret);
        self::assertSame('"[REDACTED]"', json_encode($secret));
        self::assertSame(['name' => null, 'value' => '[REDACTED]'], $secret->__debugInfo());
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

    public function testATextKeepsItsSecretsApartFromItsPlainPieces(): void
    {
        $secret = Secret::of(self::VALUE);
        $text = SecretText::of('redis://cache:')->thenSecret($secret)->then('@cache');
        self::assertSame('redis://cache:[REDACTED]@cache', $text->redacted());
        self::assertSame('redis://cache:[REDACTED]@cache', (string) $text);
        self::assertSame('"redis://cache:[REDACTED]@cache"', json_encode($text, JSON_UNESCAPED_SLASHES));
        self::assertSame(['text' => 'redis://cache:[REDACTED]@cache'], $text->__debugInfo());
        self::assertSame('redis://cache:' . self::VALUE . '@cache', $text->expose());
        self::assertSame(['redis://cache:', $secret, '@cache'], $text->segments());
        self::assertSame($text, SecretText::of($text));
        self::assertSame([$secret], SecretText::of($secret)->segments());
        self::assertSame(['plain'], SecretText::of('plain')->segments());
        self::assertSame([], SecretText::empty()->segments());
        self::assertSame('', SecretText::empty()->expose());
        self::assertSame('Bot [REDACTED:A][REDACTED]', SecretText::of('Bot ')
            ->thenSecret(Secret::named('A', 'x'))->thenSecret(Secret::of('y'))->redacted());
    }

    public function testAddingToATextLeavesTheTextItWasMadeFrom(): void
    {
        $empty = SecretText::empty();
        $empty->then('plain');
        $empty->thenSecret(Secret::of(self::VALUE));
        self::assertSame([], $empty->segments());
    }

    /** @return iterable<string, array{object}> */
    public static function holders(): iterable
    {
        $named = Secret::named('API_TOKEN', self::VALUE);
        $text = SecretText::of('redis://cache:')->thenSecret($named)->then('@cache');
        $object = new stdClass();
        $object->secret = Secret::of(self::VALUE);
        $object->text = $text;
        yield 'a secret with a name' => [$named];
        yield 'a secret with none' => [Secret::of(self::VALUE)];
        yield 'a text' => [$text];
        yield 'an object holding both' => [$object];
        yield 'a key made from a secret' => [new Key($named)];
    }

    /** Every route PHP has for showing an object, the ones that read past `__debugInfo` among them. */
    #[DataProvider('holders')]
    public function testNoDumpShowsTheValue(object $holder): void
    {
        ob_start();
        var_dump($holder);
        var_dump([$holder]);
        debug_zval_dump($holder);
        $dumped = (string) ob_get_clean();
        $dumped .= print_r($holder, true) . print_r([$holder], true)
            . var_export($holder, true) . var_export((array) $holder, true) . var_export([$holder], true)
            . var_export(get_object_vars($holder), true)
            . json_encode($holder) . json_encode([$holder]) . json_encode((array) $holder);
        self::assertStringNotContainsString(self::VALUE, $dumped);
        self::assertStringContainsString('REDACTED', $dumped);
    }

    #[DataProvider('holders')]
    public function testNothingThatHoldsOneIsSerialised(object $holder): void
    {
        $this->expectException(LogicException::class);
        serialize($holder);
    }

    /** @return iterable<string, array{class-string}> */
    public static function classes(): iterable
    {
        yield 'a secret' => [Secret::class];
        yield 'a text' => [SecretText::class];
        yield 'a key made from a secret' => [Key::class];
    }

    /** A serialised text could hold anything, so none is read back as one. */
    #[DataProvider('classes')]
    public function testNoneIsUnserialised(string $class): void
    {
        $this->expectException(LogicException::class);
        unserialize(\sprintf('O:%d:"%s":0:{}', \strlen($class), $class));
    }

    public function testAValueMadeFromASecretIsShownAsTheSecret(): void
    {
        $key = new Key(Secret::named('SIGNING_KEY', self::VALUE));
        self::assertSame('SIGNING_KEY', $key->name());
        self::assertSame(self::VALUE, $key->secret()->expose());
        self::assertSame('[REDACTED:SIGNING_KEY]', $key->redacted());
        self::assertSame('[REDACTED:SIGNING_KEY]', (string) $key);
        self::assertSame('"[REDACTED:SIGNING_KEY]"', json_encode($key));
        self::assertSame(['secret' => '[REDACTED:SIGNING_KEY]'], $key->__debugInfo());
        $unnamed = new Key(Secret::of(self::VALUE));
        self::assertNull($unnamed->name());
        self::assertSame('[REDACTED]', (string) $unnamed);
    }

    public function testAValueMadeFromASecretSaysWhyItIsNotSerialised(): void
    {
        $this->expectExceptionMessage(Key::class . ' is not serialised: expose its secret where it has to be sent');
        serialize(new Key(Secret::of(self::VALUE)));
    }

    public function testAValueMadeFromASecretSaysWhyItIsNotUnserialised(): void
    {
        $this->expectExceptionMessage(Key::class . ' is not unserialised: make it from its secret');
        unserialize(\sprintf('O:%d:"%s":0:{}', \strlen(Key::class), Key::class));
    }

    public function testATraceThroughASecretDoesNotShowIt(): void
    {
        $ignored = (string) ini_get('zend.exception_ignore_args');
        ini_set('zend.exception_ignore_args', '0');
        try {
            (static function (Secret $secret, SecretText $text): never {
                throw new RuntimeException("failed with {$secret} in {$text}");
            })(Secret::of(self::VALUE), SecretText::empty()->thenSecret(Secret::named('A', self::VALUE)));
        } catch (RuntimeException $thrown) {
            $arguments = $thrown->getTrace()[0]['args'] ?? null;
            self::assertIsArray($arguments, 'the trace holds the arguments');
            self::assertInstanceOf(Secret::class, $arguments[0] ?? null);
            $shown = (string) $thrown . $thrown->getTraceAsString() . print_r($arguments, true)
                . var_export($arguments, true) . json_encode($arguments);
            self::assertStringNotContainsString(self::VALUE, $shown);
            self::assertStringContainsString('failed with [REDACTED] in [REDACTED:A]', $shown);
        } finally {
            ini_set('zend.exception_ignore_args', $ignored);
        }
    }
}
