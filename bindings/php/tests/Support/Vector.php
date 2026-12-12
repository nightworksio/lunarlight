<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use FilesystemIterator;
use RecursiveDirectoryIterator;
use RecursiveIteratorIterator;
use RuntimeException;
use SplFileInfo;
use stdClass;

/** One of the shared vectors, as `vectors/README.md` defines them. */
final readonly class Vector
{
    private function __construct(
        public Input $input,
        public mixed $expect,
    ) {}

    /**
     * The kind of the vector of `component` at `path`, where the component's kinds are told by
     * directories: the first directory of its case. Nothing where the path is not below the
     * component's vectors.
     */
    public static function kindOf(string $component, string $path): string
    {
        $directory = Files::repository("vectors/{$component}") . '/';

        return str_starts_with($path, $directory) ? explode('/', substr($path, \strlen($directory)))[0] : '';
    }

    /**
     * The file that marks a directory of vectors the crate alone answers, which says why: a
     * binding or a twin passes over every vector below it.
     */
    public const string CRATE_ONLY = 'CRATE-ONLY.md';

    /**
     * The path of every vector of `component` a twin answers, by its case. The whole directory
     * is read, so a vector cannot be passed over for not being listed, but for those below a
     * directory marked {@see self::CRATE_ONLY}.
     *
     * @return array<string, array{string}>
     */
    public static function paths(string $component): array
    {
        $directory = Files::repository("vectors/{$component}");
        $paths = [];
        $crateOnly = [];
        // Its flags are a RecursiveDirectoryIterator's own, so it hands each file as an SplFileInfo.
        /** @var iterable<SplFileInfo> $files */
        $files = new RecursiveIteratorIterator(
            new RecursiveDirectoryIterator($directory, FilesystemIterator::SKIP_DOTS),
        );
        foreach ($files as $file) {
            $path = $file->getPathname();
            if ($file->getFilename() === self::CRATE_ONLY) {
                $crateOnly[] = \dirname($path) . '/';
            } elseif ($file->getExtension() === 'json') {
                $paths[substr($path, \strlen($directory) + 1, -\strlen('.json'))] = [$path];
            }
        }
        foreach ($paths as $case => [$path]) {
            foreach ($crateOnly as $below) {
                if (str_starts_with($path, $below)) {
                    unset($paths[$case]);
                }
            }
        }
        if ($paths === []) {
            throw new RuntimeException("{$directory} holds no vector");
        }
        ksort($paths);

        return $paths;
    }

    /**
     * What stands for U+0000 while a vector is read. PHP cannot name a property of an object
     * with a text that begins with U+0000, and a vector may have one as a key. It is the last
     * character for private use, which no vector holds of its own: a noncharacter would not
     * do, because the vectors of a reader hold those to see that they are refused.
     */
    public const string NUL = "\u{10FFFD}";

    /** An escaped U+0000, and the backslashes before it that are not its own. */
    private const string ESCAPED_NUL = '/(?<!\\\\)((?:\\\\\\\\)*)\\\\u0000/';

    /**
     * The components whose vectors have a seam, `<>`, in a text that may hold a credential's
     * shape, as `vectors/README.md` names them. In every other component a `<>` is what it is.
     */
    public const array SEAMED = ['forge', 'oauth', 'redact', 'webhook'];

    /**
     * The vector in `path`. Where its component is one of {@see Vector::SEAMED}, a `<>` in it
     * is a seam, which keeps a secret scanner from reading an invented credential as a real one,
     * and is taken out. Each U+0000 in it is {@see Vector::NUL}, which {@see Input} reads back.
     */
    public static function read(string $path): self
    {
        $text = Files::read($path);
        if (self::seamed($text)) {
            $text = str_replace('<>', '', $text);
        }
        if (str_contains($text, self::NUL) || stripos($text, '\\udbff\\udffd') !== false) {
            throw new RuntimeException("{$path} holds what stands for U+0000");
        }
        $vector = json_decode(self::withoutNul($text), flags: JSON_THROW_ON_ERROR | JSON_BIGINT_AS_STRING);
        $vector = Input::of($path, $vector);

        return new self($vector->object('input'), $vector->any('expect'));
    }

    /**
     * Whether the vector `text` is of a component whose vectors have seams. It is read as an
     * array, which takes a key that begins with U+0000 as it is.
     */
    private static function seamed(string $text): bool
    {
        $vector = json_decode($text, true, flags: JSON_BIGINT_AS_STRING);

        return \is_array($vector) && \in_array($vector['component'] ?? null, self::SEAMED, true);
    }

    /**
     * `value` as JSON that is the same text wherever the value is the same, with
     * U+0000 written as {@see Vector::NUL}.
     */
    public static function json(mixed $value): string
    {
        return json_encode(
            self::sorted(json_decode(
                self::withoutNul(json_encode($value, JSON_THROW_ON_ERROR | JSON_PRESERVE_ZERO_FRACTION)),
                flags: JSON_THROW_ON_ERROR,
            )),
            JSON_THROW_ON_ERROR | JSON_PRESERVE_ZERO_FRACTION | JSON_PRETTY_PRINT
                | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE,
        );
    }

    /** JSON `text` with each U+0000 in it written as {@see Vector::NUL}. */
    private static function withoutNul(string $text): string
    {
        return (string) preg_replace(self::ESCAPED_NUL, '$1\\\\udbff\\\\udffd', $text);
    }

    private static function sorted(mixed $value): mixed
    {
        if ($value instanceof stdClass) {
            $fields = array_map(self::sorted(...), (array) $value);
            ksort($fields, SORT_STRING);

            return (object) $fields;
        }

        return \is_array($value) ? array_map(self::sorted(...), $value) : $value;
    }
}
