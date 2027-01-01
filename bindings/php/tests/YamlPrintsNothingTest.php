<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Yaml;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;

/**
 * Nothing a class of `Lunarlight\Yaml\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class YamlPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Yaml\` the extension registers objects of, each made holding a
     * credential wherever it can hold one, with the text it holds that nothing may show; or `null`
     * for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        return [
            // What a document holds is behind a method, and a refusal never quotes the text
            Yaml\YamlError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Yaml\Yaml::read('[' . self::SECRET)),
                self::SHOWN,
            ],
            Yaml\Limits::class => [static fn(): object => new Yaml\Limits(), self::SHOWN],
            Yaml\Options::class => [static fn(): object => new Yaml\Options(), self::SHOWN],
            Yaml\Yaml::class => [null, self::SHOWN],
            Yaml\Edit::class => [static fn(): object => Yaml\Edit::read('a: ' . self::SECRET), self::SHOWN],
            Yaml\Tree::class => [
                static fn(): object => Yaml\Tree::mapping([[self::SECRET, Yaml\Tree::sequence([self::SECRET])]]),
                self::SHOWN,
            ],
            Yaml\Document::class => [static fn(): object => self::yaml(), self::SHOWN],
            Yaml\Node::class => [static fn(): object => self::yaml()->root(), self::SHOWN],
            Yaml\Mapping::class => [static fn(): object => self::yamlMapping(), self::SHOWN],
            Yaml\Sequence::class => [
                static fn(): object => self::yamlValue('[' . self::SECRET . ']'),
                self::SHOWN,
            ],
            Yaml\Key::class => [static fn(): object => self::yamlMapping()->members()[0][0], self::SHOWN],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string $held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, $held);
    }

    /** A document whose one key and its value are the credential. */
    private static function yaml(): Yaml\Document
    {
        return Yaml\Yaml::read(self::SECRET . ': ' . self::SECRET . "\n");
    }

    /** The mapping of {@see self::yaml()}. */
    private static function yamlMapping(): Yaml\Mapping
    {
        $mapping = self::yamlValue(self::SECRET . ': ' . self::SECRET . "\n");
        if (!$mapping instanceof Yaml\Mapping) {
            throw new RuntimeException('the document is a mapping');
        }

        return $mapping;
    }

    /** The collection `text` holds. */
    private static function yamlValue(string $text): object
    {
        $value = Yaml\Yaml::read($text)->root()->value();
        if (!\is_object($value)) {
            throw new RuntimeException('the document is a collection');
        }

        return $value;
    }
}
