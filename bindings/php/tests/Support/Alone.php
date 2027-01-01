<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use PHPUnit\Framework\Assert;

/**
 * A PHP of its own, with the extension and nothing else loaded, for what a test cannot run in the
 * PHP that runs it: what ends a request, or is written to standard error.
 */
final class Alone
{
    /** The variable `vectors.sh` names the library the suite loads in. */
    private const string LIBRARY = 'LUNARLIGHT_PHP_LIBRARY';

    /** The code PHP exits with where a fatal error ended the script. */
    public const int FATAL = 255;

    /**
     * What it writes to its output and to standard error as it runs `$code`, which ends with
     * `$exit`: as a run that succeeded, unless it is told otherwise.
     *
     * @return array{string, string}
     */
    public static function ran(string $code, int $exit = 0): array
    {
        $php = proc_open(
            [PHP_BINARY, ...self::settings(), '-r', $code],
            [1 => ['pipe', 'w'], 2 => ['pipe', 'w']],
            $pipes,
        );
        Assert::assertIsResource($php);
        $answered = stream_get_contents($pipes[1]);
        $written = stream_get_contents($pipes[2]);
        fclose($pipes[1]);
        fclose($pipes[2]);
        Assert::assertSame($exit, proc_close($php));
        Assert::assertIsString($answered);
        Assert::assertIsString($written);

        return [$answered, $written];
    }

    /**
     * What tells a PHP to load the extension and read no settings of the machine's.
     *
     * @return list<string>
     */
    public static function settings(): array
    {
        $library = getenv(self::LIBRARY);
        Assert::assertIsString($library, self::LIBRARY . ' names no library');

        return ['-n', '-d', "extension={$library}"];
    }
}
