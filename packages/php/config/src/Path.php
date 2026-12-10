<?php

declare(strict_types=1);

namespace Lunarlight\Config;

use Lunarlight\Yaml\Edit;
use Lunarlight\Yaml\Mapping;
use Lunarlight\Yaml\Node;
use Lunarlight\Yaml\Reason as YamlReason;
use Lunarlight\Yaml\Sequence;
use Lunarlight\Yaml\Yaml;
use Lunarlight\Yaml\YamlError;
use SensitiveParameter;

/**
 * A value at a dotted path, in whichever of the formats a file is in, as the Rust crate's `path`
 * reaches one.
 *
 * In YAML each step is a key of a mapping, or the index of an item of a sequence. In an INI file the
 * first step is the section and the rest is the key, joined by `/` as Qt names a group within a
 * group; a path of one step is a key in no section, which Qt writes under `[General]`. In a `.env`
 * file the one step is the key.
 */
final class Path
{
    /**
     * The steps of the dotted path `path`: parted at each `.`, where `\.` is a `.` within a step and
     * `\\` a `\`.
     *
     * @return list<string>
     *
     * @throws ConfigError `path` for an empty step, an empty path among them, and for a `\` before
     *                     anything but `.` and `\`
     */
    public static function dotted(#[SensitiveParameter] string $path): array
    {
        // Read a run at a time, as the crate reads it: a pattern that repeats a character or an
        // escape takes a frame of PCRE's stack for each, and refuses a path of some thousands.
        $steps = [];
        $step = '';
        $at = 0;
        while (true) {
            $run = strcspn($path, '.\\', $at);
            $step .= substr($path, $at, $run);
            $at += $run;
            $sign = $path[$at] ?? '';
            if ($sign === '\\') {
                $escaped = $path[$at + 1] ?? '';
                $step .= $escaped === '.' || $escaped === '\\' ? $escaped : throw new ConfigError(Reason::Path);
                $at += 2;
                continue;
            }
            $steps[] = $step !== '' ? $step : throw new ConfigError(Reason::Path);
            if ($sign === '') {
                return $steps;
            }
            $step = '';
            ++$at;
        }
    }

    /**
     * The value at `path` of `text`, a file in `format`, as text: a string as it reads; in YAML an
     * integer in decimal and a boolean as `true` or `false`; in an INI file a byte array that is
     * UTF-8 as its text. Null where the file holds no such value, or a null, a float, a sequence or
     * a mapping there, or in an INI file a list, a geometry, no value or a binary stream.
     *
     * @param list<string> $path
     *
     * @throws ConfigError `path` for a path with an empty step or a number of steps the format has no
     *                     place for; whatever the format's reader refuses the file for
     */
    public static function get(
        Format $format,
        #[SensitiveParameter]
        string $text,
        #[SensitiveParameter]
        array $path,
        Limits $limits = new Limits(),
    ): ?string {
        self::checked($path);
        if ($format === Format::Dotenv) {
            return Dotenv::read($text, $limits)->get(self::only($path))?->text();
        }
        if ($format === Format::Ini) {
            [$section, $key] = self::sectionAndKey($path);
            $value = Ini::read($text, $limits)->get($section, $key);
            $said = $value?->said();

            return match ($value?->kind) {
                'text' => $said,
                'bytes' => $said !== null && mb_check_encoding($said, 'UTF-8') ? $said : null,
                default => null,
            };
        }
        try {
            $root = Yaml::read($text, $limits->yamlOptions())->root();
        } catch (YamlError $error) {
            if ($error->reason === YamlReason::Empty) {
                return null;
            }
            throw ConfigError::yaml($error);
        }
        $value = self::at($root, $path)?->value();

        return match (true) {
            \is_string($value) => $value,
            \is_int($value) => (string) $value,
            \is_bool($value) => $value ? 'true' : 'false',
            default => null,
        };
    }

    /**
     * `text`, a file in `format`, with the value at `path` set to `value`, and every other byte as it
     * was. In YAML a value keeps its kind: where the value at the path is an integer or a boolean and
     * `value`, read plainly, is one too, it is written as one; anything else is written as text, and
     * the keys on the way a block mapping does not have are added.
     *
     * @param list<string> $path
     *
     * @throws ConfigError as {@see Path::get()}, and whatever the format's writer refuses the value for
     */
    public static function set(
        Format $format,
        #[SensitiveParameter]
        string $text,
        #[SensitiveParameter]
        array $path,
        #[SensitiveParameter]
        string $value,
        Limits $limits = new Limits(),
    ): string {
        self::checked($path);
        if ($format === Format::Dotenv) {
            $file = Dotenv::read($text, $limits);
            $file->set(self::only($path), $value);

            return $file->text();
        }
        if ($format === Format::Ini) {
            [$section, $key] = self::sectionAndKey($path);
            $file = Ini::read($text, $limits);
            $file->set($section, $key, $value);

            return $file->text();
        }
        try {
            return Edit::put($text, $path, self::kept($text, $path, $value, $limits), $limits->yamlOptions());
        } catch (YamlError $error) {
            throw ConfigError::yaml($error);
        }
    }

    /**
     * `value` as the scalar it is written as at `path` of the YAML `text`: an integer or a boolean
     * where the value there is one and `value`, read plainly, is one too, and text otherwise.
     *
     * @param list<string> $path
     */
    private static function kept(
        #[SensitiveParameter]
        string $text,
        #[SensitiveParameter]
        array $path,
        #[SensitiveParameter]
        string $value,
        Limits $limits,
    ): bool|int|string {
        try {
            $old = self::at(Yaml::read($text, $limits->yamlOptions())->root(), $path)?->value();
            $new = Yaml::read($value)->root()->value();
        } catch (YamlError) {
            return $value;
        }

        return (\is_int($old) && \is_int($new)) || (\is_bool($old) && \is_bool($new)) ? $new : $value;
    }

    /**
     * The value at `path` from `node`: a key of a mapping, or an index of a sequence in decimal
     * digits without a leading zero.
     *
     * @param list<string> $path
     */
    private static function at(Node $node, #[SensitiveParameter] array $path): ?Node
    {
        foreach ($path as $step) {
            $value = $node->value();
            if ($value instanceof Mapping) {
                $node = $value->get($step);
            } elseif ($value instanceof Sequence && preg_match('/^(?:0|[1-9][0-9]*)$/D', $step) === 1) {
                $node = $value->get((int) $step);
            } else {
                return null;
            }
            if ($node === null) {
                return null;
            }
        }

        return $node;
    }

    /**
     * @param list<string> $path
     *
     * @throws ConfigError
     */
    private static function checked(#[SensitiveParameter] array $path): void
    {
        if (\in_array('', $path, true)) {
            throw new ConfigError(Reason::Path);
        }
    }

    /**
     * @param list<string> $path
     *
     * @throws ConfigError
     */
    private static function only(#[SensitiveParameter] array $path): string
    {
        return \count($path) === 1 ? $path[0] : throw new ConfigError(Reason::Path);
    }

    /**
     * @param list<string> $path
     *
     * @return array{?string, string}
     *
     * @throws ConfigError
     */
    private static function sectionAndKey(#[SensitiveParameter] array $path): array
    {
        return match (\count($path)) {
            0 => throw new ConfigError(Reason::Path),
            1 => [null, $path[0]],
            default => [$path[0], implode('/', \array_slice($path, 1))],
        };
    }
}
