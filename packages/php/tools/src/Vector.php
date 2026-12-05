<?php

declare(strict_types=1);

namespace Lunarlight\Tools;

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
     * The path of every vector of `component`, by its case. The whole directory
     * is read, so a vector cannot be passed over for not being listed.
     *
     * @return array<string, array{string}>
     */
    public static function paths(string $component): array
    {
        $directory = Files::repository("vectors/{$component}");
        $paths = [];
        $files = new RecursiveIteratorIterator(
            new RecursiveDirectoryIterator($directory, FilesystemIterator::SKIP_DOTS),
        );
        foreach ($files as $file) {
            if ($file instanceof SplFileInfo && $file->getExtension() === 'json') {
                $path = $file->getPathname();
                $paths[substr($path, \strlen($directory) + 1, -\strlen('.json'))] = [$path];
            }
        }
        if ($paths === []) {
            throw new RuntimeException("{$directory} holds no vector");
        }
        ksort($paths);

        return $paths;
    }

    /**
     * The vector in `path`. A `<>` in it is a seam, which keeps a secret scanner
     * from reading an invented credential as a real one, and is taken out.
     */
    public static function read(string $path): self
    {
        $vector = json_decode(
            str_replace('<>', '', Files::read($path)),
            flags: JSON_THROW_ON_ERROR | JSON_BIGINT_AS_STRING,
        );
        $vector = Input::of($path, $vector);

        return new self($vector->object('input'), $vector->any('expect'));
    }

    /** `value` as JSON that is the same text wherever the value is the same. */
    public static function json(mixed $value): string
    {
        return json_encode(
            self::sorted(json_decode(
                json_encode($value, JSON_THROW_ON_ERROR | JSON_PRESERVE_ZERO_FRACTION),
                flags: JSON_THROW_ON_ERROR,
            )),
            JSON_THROW_ON_ERROR | JSON_PRESERVE_ZERO_FRACTION | JSON_PRETTY_PRINT
                | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE,
        );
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
