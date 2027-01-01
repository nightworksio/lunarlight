<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use Closure;
use Lunarlight\Codegen\File;
use Lunarlight\Codegen\Generator;
use Lunarlight\Codegen\Indent;
use Lunarlight\Codegen\Language;
use Lunarlight\Codegen\Model;
use Lunarlight\Codegen\Place;
use Lunarlight\Named\Casing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use stdClass;
use Throwable;
use TypeError;
use ValueError;

/**
 * What the classes of `Lunarlight\Codegen\` refuse before the crate is asked: a value that is none of a
 * parameter's, documents that are no schema, and a call of too few or too many arguments.
 */
final class CodegenRefusedTest extends TestCase
{
    /** A document whose own type is an object, which every language writes a file of its own for. */
    private const string OBJECT = '{"type": "object", "properties": {"a": {"type": "string"}}, "required": ["a"]}';

    /** @return array<string, array{Closure(): mixed, class-string<Throwable>, string}> */
    public static function misgiven(): array
    {
        $generator = new Generator(Language::Php);

        return [
            'documents that are no schema' => [
                static fn(): array => $generator->files(['pet.json' => '{"type": 7}']),
                ValueError::class,
                'the documents are not a schema: ',
            ],
            'documents that are not JSON' => [
                static fn(): array => $generator->files(['pet.json' => '{']),
                ValueError::class,
                'the documents are not a schema: the text ends before the value does,'
                    . ' in "pet.json" on line 1 at byte 1',
            ],
            'no document' => [
                static fn(): array => $generator->files([]),
                ValueError::class,
                'the documents are not a schema: ',
            ],
            'an entry no document is' => [
                static fn(): array => $generator->files(['' => '{}'], 'other.json'),
                ValueError::class,
                'the documents are not a schema: ',
            ],
            'a text that is no string' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): array => $generator->files(['' => 7]),
                TypeError::class,
                "a document's text is a string",
            ],
            'a text that is not UTF-8' => [
                static fn(): array => $generator->files(['' => "\xFF"]),
                ValueError::class,
                "a document's text is not UTF-8",
            ],
            'a model of documents that are no schema' => [
                static fn(): Model => new Model(['pet.json' => '{"type": 7}']),
                ValueError::class,
                'the documents are not a schema: ',
            ],
            'a model of a text that is no string' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): Model => new Model(['' => 7]),
                TypeError::class,
                "a document's text is a string",
            ],
            'a model asked of no language' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): array => new Model(['' => self::OBJECT])->names('rust'),
                TypeError::class,
                'language',
            ],
            'a grammar that is no callable' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): array => $generator->kept(['' => '{}'], new stdClass()),
                TypeError::class,
                'a grammar is a callable that is handed a File',
            ],
            'a grammar that answers neither' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): array => $generator->kept(['' => self::OBJECT], static fn(): int => 7),
                TypeError::class,
                'a grammar answers null or a string',
            ],
            'a place that is none' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): array => Language::Rust->reserved('type'),
                TypeError::class,
                'place',
            ],
            'a casing that is none' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): ?string => Language::Rust->identifier('a', 'snake', Place::Type),
                TypeError::class,
                'casing',
            ],
            'a style that is none' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): string => Language::Rust->literal('a', new stdClass()),
                TypeError::class,
                'style',
            ],
        ];
    }

    /**
     * @param Closure(): mixed $call
     * @param class-string<Throwable> $class
     */
    #[DataProvider('misgiven')]
    public function testWhatIsNoValueOfAParameterIsRefused(Closure $call, string $class, string $message): void
    {
        $this->expectException($class);
        $this->expectExceptionMessage($message);
        $call();
    }

    /** @return array<string, array{Closure(): mixed}> */
    public static function miscounted(): array
    {
        return [
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            'a casing of nothing' => [static fn(): string => Casing::Snake->of()],
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            'the words of nothing' => [static fn(): array => Casing::words()],
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            'an indent asked of more' => [static fn(): Indent => Language::Php->indent(4)],
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            'the words reserved nowhere' => [static fn(): array => Language::Rust->reserved()],
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            'a word reserved nowhere' => [static fn(): bool => Language::Rust->isReserved('type')],
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            'a word kept clear of nowhere' => [static fn(): string => Language::Rust->unreserved('type')],
            'a name in no place' => [
                // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
                static fn(): ?string => Language::Rust->identifier('user id', Casing::Snake),
            ],
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            'a literal of nothing' => [static fn(): string => Language::Rust->literal()],
        ];
    }

    /** @param Closure(): mixed $call */
    #[DataProvider('miscounted')]
    public function testACallOfTooFewOrTooManyArgumentsIsRefusedAsPhpRefusesIt(Closure $call): void
    {
        $refused = self::thrown($call);

        self::assertSame(ArgumentCountError::class, $refused::class);
    }

    /** @param Closure(): mixed $call */
    private static function thrown(Closure $call): Throwable
    {
        try {
            $call();
        } catch (Throwable $thrown) {
            return $thrown;
        }

        throw new RuntimeException('it was not refused');
    }
}
