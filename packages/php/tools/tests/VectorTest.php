<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

use Closure;
use Lunarlight\Tools\Files;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use PHPUnit\Framework\TestCase;
use RuntimeException;

final class VectorTest extends TestCase
{
    public function testEveryVectorOfAComponentIsFoundAndRead(): void
    {
        $paths = Vector::paths('redact');
        $directory = Files::repository('vectors/redact');
        self::assertSame(["{$directory}/text/jwt.json"], $paths['text/jwt'] ?? null);
        self::assertArrayNotHasKey('README', $paths);
        $sorted = $paths;
        ksort($sorted);
        self::assertSame(array_keys($sorted), array_keys($paths));
        self::assertRefused('holds no vector', static fn(): array => Vector::paths('../packages/php/redact/src'));
    }

    public function testAVectorTheCrateAloneAnswersIsPassedOver(): void
    {
        $paths = array_keys(Vector::paths('messageformat'));
        $marked = Files::repository('vectors/messageformat/placeholder/' . Vector::CRATE_ONLY);

        self::assertFileExists($marked);
        self::assertNotSame([], $paths);
        $placeholders = array_filter($paths, static fn(string $case): bool => str_starts_with($case, 'placeholder/'));

        self::assertSame([], $placeholders);
    }

    /** A marked directory passes over what is below it alone, not a sibling whose name begins with its own. */
    public function testOnlyWhatIsBelowAMarkedDirectoryIsPassedOver(): void
    {
        $directory = sys_get_temp_dir() . '/vectors-' . bin2hex(random_bytes(8));
        $files = ['kind/a.json', 'kind/' . Vector::CRATE_ONLY, 'kindred/b.json', 'other.json'];
        mkdir("{$directory}/kind", recursive: true);
        mkdir("{$directory}/kindred");
        foreach ($files as $file) {
            file_put_contents("{$directory}/{$file}", '{}');
        }
        try {
            // A component is a path below the repository's vectors, so the directory is reached from there.
            $vectors = (string) realpath(Files::repository('vectors'));
            $up = str_repeat('../', substr_count($vectors, '/'));

            self::assertSame(['kindred/b', 'other'], array_keys(Vector::paths($up . ltrim($directory, '/'))));
        } finally {
            foreach ($files as $file) {
                unlink("{$directory}/{$file}");
            }
            rmdir("{$directory}/kind");
            rmdir("{$directory}/kindred");
            rmdir($directory);
        }
    }

    public function testAVectorIsReadWithoutItsSeamsWhereItsComponentHasThem(): void
    {
        foreach (Vector::SEAMED as $component) {
            $vector = self::vector(
                '{"component": "' . $component . '", "input": {"a<>b": "c<>d"}, "expect": {"ok": "<>"}}',
            );
            self::assertSame('cd', $vector->input->text('ab'));
            self::assertSame('{"ok":""}', json_encode($vector->expect));
        }
        $vector = self::vector('{"component": "statement", "input": {"a<>b": "c<>d"}, "expect": {"ok": "<>"}}');
        self::assertSame('c<>d', $vector->input->text('a<>b'));
        self::assertSame('{"ok":"<>"}', json_encode($vector->expect));
        $vector = self::vector('{"input": {"a<>b": "c<>d", "big": 12345678901234567890}, "expect": {"ok": 1}}');
        self::assertSame('c<>d', $vector->input->text('a<>b'));
        self::assertSame('12345678901234567890', $vector->input->text('big'));
        self::assertSame('{"ok":1}', json_encode($vector->expect));
        self::assertRefused('is not an object', static fn(): Vector => self::vector('[]'));
    }

    public function testAU0000IsReadWhereverItIsEvenAsAKey(): void
    {
        $vector = self::vector('{"input": {"a": "\\u0000b\\\\u0000\\\\\\u0000",'
            . ' "b": ["\\u0000\\u0000"], "c": "\\u0000", "d": [["\\u0000", {"e": "\\u0000"}]]},'
            . ' "expect": {"ok": {"\\u0000k": "\\u0000"}}}');
        self::assertSame("\0b\\u0000\\\0", $vector->input->text('a'));
        self::assertSame(["\0\0"], $vector->input->texts('b'));
        self::assertSame("\0", $vector->input->maybe('c'));
        $pair = $vector->input->list('d')[0] ?? null;
        self::assertIsArray($pair);
        self::assertSame("\0", $pair[0]);
        self::assertSame("\0", Input::of('d', $pair[1])->text('e'));
        self::assertSame(Vector::json($vector->expect), Vector::json(['ok' => ["\0k" => "\0"]]));
        self::assertNotSame(Vector::json($vector->expect), Vector::json(['ok' => ['k' => "\0"]]));
        self::assertRefused(
            'stands for U+0000',
            static fn(): Vector => self::vector('{"input": {"a": "\\udBFF\\udffd"}}'),
        );
        self::assertRefused(
            'stands for U+0000',
            static fn(): Vector => self::vector("{\"input\": {\"a\": \"\u{10FFFD}\"}}"),
        );
    }

    public function testTheSameValueIsTheSameText(): void
    {
        self::assertSame(
            Vector::json((object) ['b' => [1.0, ['y' => 1, 'x' => "\u{E9}/"]], 'a' => (object) []]),
            Vector::json((object) ['a' => (object) [], 'b' => [1.0, ['x' => "\u{E9}/", 'y' => 1]]]),
        );
        self::assertNotSame(Vector::json([]), Vector::json((object) []));
        self::assertNotSame(Vector::json(1.0), Vector::json(1));
        self::assertStringContainsString("\u{E9}/\"\n", Vector::json(["\u{E9}/"]));
    }

    public function testAnInputIsReadByTypeAndSaysWhatWasLeft(): void
    {
        $input = self::vector('{"input": {
            "text": "a", "number": 1, "texts": ["a"], "none": null, "object": {"in": 1},
            "objects": [{"a": 1, "b": 1}], "left": 1
        }}')->input;
        self::assertSame(['a', 'a', null], [$input->text('text'), $input->maybe('text'), $input->maybe('absent')]);
        self::assertSame([1, 1], [$input->number('number'), $input->any('number')]);
        self::assertSame([['a'], []], [$input->texts('texts'), $input->texts('absent')]);
        self::assertSame([], $input->objects('absent'));
        self::assertSame([true, false], [$input->has('none'), $input->has('absent')]);
        self::assertNull($input->any('none'));
        self::assertSame([], $input->object('absent')->unread());
        $input->object('object');
        self::assertSame(1, $input->objects('objects')[0]->number('a'));
        $unread = preg_replace('/^.*?\.input/', '', $input->unread());
        self::assertSame(['.left', '.object.in', '.objects.b'], $unread);

        foreach ([
            'a text' => static fn(): string => $input->text('absent'),
            'a text ' => static fn(): ?string => $input->maybe('number'),
            'a number' => static fn(): int => $input->number('text'),
            'a list' => static fn(): array => $input->list('text'),
            'a list of texts' => static fn(): array => $input->texts('objects'),
            'an object' => static fn(): Input => $input->object('text'),
        ] as $wanted => $read) {
            self::assertRefused('is not ' . trim($wanted), $read);
        }
    }

    public function testTheKindOfAVectorIsTheFirstDirectoryOfItsCase(): void
    {
        $redact = Files::repository('vectors/redact');
        self::assertSame('keys', Vector::kindOf('redact', "{$redact}/keys/sets/a.json"));
        self::assertSame('keys', Vector::kindOf('redact', "{$redact}/keys/a.json"));
        self::assertSame('a.json', Vector::kindOf('redact', "{$redact}/a.json"));
        self::assertSame('', Vector::kindOf('redact', Files::repository('vectors/redaction/keys/a.json')));
        self::assertSame('', Vector::kindOf('redact', '/elsewhere/keys/a.json'));
    }

    public function testAFileThatIsNotThereIsAnError(): void
    {
        self::assertRefused('cannot be read', static fn(): string => Files::read(__DIR__));
        self::assertRefused('there is no', static fn(): array => Files::matching(__DIR__ . '/*.nothing'));
    }

    private static function vector(string $json): Vector
    {
        $path = tempnam(sys_get_temp_dir(), 'vector');
        self::assertIsString($path);
        try {
            file_put_contents($path, $json);

            return Vector::read($path);
        } finally {
            unlink($path);
        }
    }

    /** @param Closure(): mixed $read */
    private static function assertRefused(string $said, Closure $read): void
    {
        try {
            $read();
        } catch (RuntimeException $refused) {
            self::assertStringContainsString($said, $refused->getMessage());

            return;
        }
        self::fail("it is not refused: {$said}");
    }
}
