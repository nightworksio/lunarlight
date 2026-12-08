<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Tests;

use Lunarlight\Cassette\Internal\PathTemplate;
use Lunarlight\Cassette\Matching;
use Lunarlight\Cassette\NotATemplate;
use Lunarlight\Tools\Vector;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * A template is read and matched as `vectors/http/template/` says, which is where the rule of
 * one is written down for every language.
 */
final class PathTemplateTest extends TestCase
{
    /** @return array<string, array{string}> */
    public static function vectors(): array
    {
        return array_filter(
            Vector::paths('http'),
            static fn(string $case): bool => preg_match('~^template/(check|match)/~', $case) === 1,
            ARRAY_FILTER_USE_KEY,
        );
    }

    #[DataProvider('vectors')]
    public function testATemplateIsCheckedAndMatchedAsTheVectorSays(string $path): void
    {
        $vector = Vector::read($path);
        $text = $vector->input->text('template');
        $paths = $vector->input->texts('paths');
        try {
            $template = PathTemplate::of($text);
            $answer = ['ok' => $vector->input->has('paths') ? array_map(
                static fn(string $path): ?object
                    => ($values = $template->matches($path)) === null ? null : (object) $values,
                $paths,
            ) : ['parameters' => $template->parameters()]];
        } catch (NotATemplate $refused) {
            $answer = ['error' => $refused->kind];
        }
        self::assertSame(Vector::json($vector->expect), Vector::json($answer));
        self::assertSame([], $vector->input->unread());
    }

    /** A parameter takes one character at the least, the first of them, and so before any other. */
    public function testAParameterLeftNothingTakesNoPath(): void
    {
        self::assertNull(PathTemplate::of('/{x}-{y}')->matches('/'));
        self::assertNull(PathTemplate::of('/{x}-{y}-{z}')->matches('/a-'));
        self::assertNull(PathTemplate::of('/{x}-{y}-{z}')->matches('/a-b'));
        self::assertSame(['x' => 'a', 'y' => 'b', 'z' => 'c'], PathTemplate::of('/{x}-{y}-{z}')->matches('/a-b-c'));
    }

    public function testThereAreVectorsOfBothKinds(): void
    {
        $cases = implode(' ', array_keys(self::vectors()));
        self::assertStringContainsString('template/check/', $cases);
        self::assertStringContainsString('template/match/', $cases);
    }

    public function testWhatIsNoTemplateIsRefusedWhereTheRulesAreMade(): void
    {
        $kinds = [
            '/a/{id' => 'unclosed', '/a/id}' => 'unopened', 'a' => 'relative', '/{a}{b}' => 'adjacent',
            '/{a}/x{a}' => 'repeated', '/{a}-{a}' => 'repeated', '/{{a}}' => 'nested', '/{1}' => 'name',
            '/{}' => 'name', "/{a\n}" => 'name', '/a b' => 'character', '/%2e' => 'character', "/\u{E9}" => 'character',
            '//a' => 'empty_segment', '/a/./b' => 'dot_segment', '/..' => 'dot_segment',
            '/' . str_repeat('a', PathTemplate::MOST_BYTES) => 'too_long',
        ];
        foreach ($kinds as $template => $kind) {
            try {
                new Matching()->path($template);
                self::fail("{$template} is a template");
            } catch (NotATemplate $refused) {
                self::assertSame($kind, $refused->kind, $template);
            }
        }
        self::assertSame([], PathTemplate::of('/' . str_repeat('a', PathTemplate::MOST_BYTES - 1))->parameters());
        try {
            new Matching()->path('/a b');
            self::fail('it is a template');
        } catch (NotATemplate $refused) {
            self::assertSame(
                'a path template holds, outside its parameters, only what a path segment holds as it is:'
                    . ' no whitespace, `?`, `#`, `%`, backslash or control character',
                $refused->getMessage(),
            );
        }
    }

    public function testAParameterTakesACharacterOrMoreAndAsLittleAsTheRestAllows(): void
    {
        $template = PathTemplate::of('/v1/{name}:cancel/{a}-{b}/');
        self::assertSame(['name' => 'x', 'a' => 'x', 'b' => 'y-z'], $template->matches('/v1/x:cancel/x-y-z/'));
        self::assertSame(['name' => ':', 'a' => '-', 'b' => '--'], $template->matches('/v1/::cancel/----/'));
        $none = [
            '/v1/:cancel/x-y/', '/v1/x:cancel/-y/', '/v1/x:cancel/x-/', '/v1/x:cancel/x-y', '/v1/x:cancel/x-y/z',
            'v1/x:cancel/x-y/', '/v1/x:cancel/x-y/?', '/v1/x:cancel/x-y/#', '/v2/x:cancel/x-y/', '/v1/x:cance/x-y/',
            '/v1/x:cancel/xy/', '',
        ];
        foreach ($none as $path) {
            self::assertNull($template->matches($path), $path);
        }
        $whole = PathTemplate::of('/notes/{id}');
        foreach (['.', '..', '%2e', '%2E', '.%2e', '%2E.', '%2e%2E', ''] as $dot) {
            self::assertNull($whole->matches("/notes/{$dot}"), $dot);
        }
        self::assertSame(['id' => '...'], $whole->matches('/notes/...'));
        self::assertSame(['id' => '%2f'], $whole->matches('/notes/%2f'));
        self::assertSame([], PathTemplate::of('/')->matches('/'));
        self::assertSame(['name', 'a', 'b'], $template->parameters());
    }

    public function testAValueIsAsThePathWritesItWhateverItsBytes(): void
    {
        $template = PathTemplate::of('/{a}:{b}');
        self::assertSame(['a' => 'é', 'b' => 'x'], $template->matches('/é:x'));
        self::assertSame(['a' => "\xFF", 'b' => 'x'], $template->matches("/\xFF:x"));
        self::assertSame(['a' => ':', 'b' => ':x'], $template->matches('/:::x'));
    }
}
