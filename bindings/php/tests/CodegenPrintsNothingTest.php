<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Codegen;
use Lunarlight\Named\Casing;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Codegen\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class CodegenPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Codegen\` the extension registers objects of, each made holding a
     * credential wherever it can hold one, with the text it holds that nothing may show; or `null`
     * for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        return [
            // What a writer wrote and what a file says are behind a method
            Codegen\Style::class => [static fn(): object => new Codegen\Style(), self::SHOWN],
            Codegen\Indent::class => [static fn(): object => Codegen\Indent::tab(), self::SHOWN],
            Codegen\Writer::class => [
                static fn(): object => new Codegen\Writer(Codegen\Language::Php)
                    ->doc(self::SECRET)
                    ->line('$key = ' . Codegen\Language::Php->literal(self::SECRET) . ';'),
                self::SHOWN,
            ],
            Codegen\Generator::class => [
                static fn(): object => new Codegen\Generator(Codegen\Language::Php),
                self::SHOWN,
            ],
            Codegen\Model::class => [
                static fn(): object => new Codegen\Model(self::schema(), secret: 'x-secret'),
                self::SHOWN,
            ],
            Codegen\Opened::class => [
                static fn(): object => new Codegen\Model(self::schema(), secret: 'x-secret')->opened(),
                self::SHOWN,
            ],
            Codegen\File::class => [
                static fn(): object => new Codegen\Generator(Codegen\Language::Php)
                    ->files(self::schema(), secret: 'x-secret')[0],
                self::SHOWN,
            ],
            Codegen\Collided::class => [
                static fn(): object => self::collided(),
                self::SHOWN,
            ],
            Codegen\Collision::class => [
                static fn(): object => self::collided()->collisions()[0],
                self::SHOWN,
            ],
            Codegen\Shown::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Codegen\Generator(Codegen\Language::Php)
                        ->shapes()
                        ->files(self::schema(), secret: 'x-secret'),
                ),
                self::SHOWN,
            ],
            Codegen\Unread::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Codegen\Generator(Codegen\Language::Php)
                        ->kept(self::schema(), static fn(): string => 'not read', secret: 'x-secret'),
                ),
                self::SHOWN,
            ],
            Codegen\Scope::class => [
                static fn(): object => new Codegen\Scope(Codegen\Language::Php, Codegen\Place::Type),
                self::SHOWN,
            ],
            Codegen\Named::class => [
                static fn(): object => new Codegen\Scope(Codegen\Language::Php, Codegen\Place::Type)
                    ->numbered('Pet', Casing::Pascal, 'pet'),
                self::SHOWN,
            ],
            Codegen\Unnamed::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Codegen\Scope(Codegen\Language::Php, Codegen\Place::Type)
                        ->numbered('', Casing::Pascal, 'list'),
                ),
                self::SHOWN,
            ],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string $held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, $held);
    }

    /**
     * A schema whose type is described by the credential, which the file written of it says.
     *
     * @return array<string, string>
     */
    private static function schema(): array
    {
        $schema = ['type' => 'object', 'description' => self::SECRET, 'properties' => ['a' => ['type' => 'string']]];
        $schema['properties']['a']['x-secret'] = true;

        return ['' => json_encode([...$schema, 'required' => ['a']], JSON_THROW_ON_ERROR)];
    }

    /** The refusal of a schema that describes itself by a credential, two of whose names are one in PHP. */
    private static function collided(): Codegen\Collided
    {
        $named = ['type' => 'object', 'description' => self::SECRET, 'properties' => ['a-b' => true, 'a_b' => true]];
        try {
            new Codegen\Generator(Codegen\Language::Php)->files(['' => json_encode($named, JSON_THROW_ON_ERROR)]);
        } catch (Codegen\Collided $collided) {
            return $collided;
        }
        self::fail('two names of one were written');
    }
}
