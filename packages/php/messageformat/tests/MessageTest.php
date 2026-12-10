<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Tests;

use Closure;
use Lunarlight\MessageFormat\Message;
use Lunarlight\MessageFormat\Unreadable;
use Lunarlight\Tools\Files;
use PHPUnit\Framework\TestCase;
use ValueError;

/** What the vectors do not ask of a message: the API around the answers, and its refusals. */
final class MessageTest extends TestCase
{
    public function testThePluralRulesAreTheRustCratesByteForByte(): void
    {
        self::assertSame(
            Files::read(Files::repository('crates/lunarlight-messageformat/data/locales.txt')),
            Files::read(\dirname(__DIR__) . '/data/locales.txt'),
        );
    }

    public function testAMessageKnowsItsSyntax(): void
    {
        self::assertSame('mf2', Message::parse('Hello {$name}')->syntax());
        self::assertSame('mf1', Message::parse('Hello {name}', 'mf1')->syntax());
    }

    public function testAnotherSyntaxIsRefused(): void
    {
        $refused = self::refused(static fn(): Message => Message::parse('Hello', 'mf3'));
        self::assertSame('mf3 is no syntax; it is mf1 or mf2', $refused->getMessage());
    }

    public function testATextThatIsNotUtf8IsRefused(): void
    {
        $refused = self::refused(static fn(): Message => Message::parse("Hello \xFF"));
        self::assertSame('the message is not UTF-8', $refused->getMessage());
    }

    public function testAnUnreadableMessageHasEveryError(): void
    {
        try {
            Message::parse('{$a :x} {{');
            self::fail('the message was read');
        } catch (Unreadable $unreadable) {
            self::assertNotSame('', $unreadable->getMessage());
            self::assertNotSame([], $unreadable->errors);
            foreach ($unreadable->errors as $error) {
                self::assertSame(['end', 'kind', 'start'], array_keys($error));
            }
        }
    }

    public function testAMessageTooLongIsUnreadable(): void
    {
        self::assertSame([], Message::parse(str_repeat('a', Message::MOST_BYTES))->arguments());
        try {
            Message::parse(str_repeat('a', Message::MOST_BYTES + 1));
            self::fail('the message was read');
        } catch (Unreadable $unreadable) {
            self::assertSame(
                [['end' => Message::MOST_BYTES + 1, 'kind' => 'too_long', 'start' => 0]],
                $unreadable->errors,
            );
        }
    }

    public function testTheArgumentsAreByNameInOrder(): void
    {
        $message = Message::parse('{$b :number} {$a} {$b}');
        self::assertSame([
            'a' => ['end' => 17, 'kinds' => [], 'start' => 13],
            'b' => ['end' => 12, 'kinds' => ['number'], 'start' => 0],
        ], $message->arguments());
    }

    public function testAMessageIsCheckedForALocale(): void
    {
        $message = Message::parse(".input {\$n :number}\n.match \$n\none {{one}}\n* {{other}}");
        self::assertSame([], $message->check('en'));
        $findings = $message->check('ar');
        self::assertNotSame([], $findings);
        foreach ($findings as $finding) {
            self::assertSame(['end', 'kind', 'meant', 'name', 'start'], array_keys($finding));
            self::assertSame('missing_category', $finding['kind']);
        }
        $slip = Message::parse(".input {\$n :number}\n.match \$n\nonw {{one}}\n* {{other}}")->check('en');
        self::assertSame(
            [['bad_variant_key', 'onw', 'one'], ['missing_category', 'one', null]],
            array_map(
                static fn(array $finding): array => [$finding['kind'], $finding['name'], $finding['meant']],
                $slip,
            ),
        );
        self::assertSame(
            '"" cannot be where it is in a language tag',
            self::refused(static fn(): array => $message->check(''))->getMessage(),
        );
    }

    public function testATranslationIsComparedToItsSource(): void
    {
        $source = Message::parse('Hello {$name}');
        $translation = Message::parse('Hallo {$naam}');
        self::assertSame([
            ['end' => 13, 'kind' => 'missing_argument', 'meant' => null, 'name' => 'name', 'start' => 6],
            ['end' => 13, 'kind' => 'unknown_argument', 'meant' => null, 'name' => 'naam', 'start' => 6],
        ], $translation->compare($source));
        self::assertSame([], $source->compare(Message::parse('Hello {name}', 'mf1')));
    }

    /** @param Closure(): mixed $call */
    private static function refused(Closure $call): ValueError
    {
        try {
            $call();
        } catch (ValueError $error) {
            return $error;
        }
        self::fail('nothing was refused');
    }
}
