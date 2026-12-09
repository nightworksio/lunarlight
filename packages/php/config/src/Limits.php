<?php

declare(strict_types=1);

namespace Lunarlight\Config;

use InvalidArgumentException;
use Lunarlight\Yaml\Options as YamlOptions;

/**
 * How much of a `.env` or an INI file is read, and what a YAML file is read within.
 *
 * A file another program owns is a stranger's text, and a reader keeps a record for each of its
 * lines, so both its bytes and its lines are bounded, and each bound is checked before the work it
 * bounds is done. A file past either is refused whole, and so is an edit that would make one. By
 * default a mebibyte and a hundred thousand lines, and a YAML file within the yaml package's own
 * defaults, as in Rust.
 */
final readonly class Limits
{
    /** A mebibyte, the most bytes a file has by default. */
    public const int BYTES = 1024 * 1024;

    /** The most lines a file has by default. */
    public const int LINES = 100_000;

    /** @throws InvalidArgumentException where a bound is negative */
    public function __construct(
        public int $bytes = self::BYTES,
        public int $lines = self::LINES,
        public YamlOptions $yaml = new YamlOptions(),
    ) {
        if ($bytes < 0 || $lines < 0) {
            throw new InvalidArgumentException('limits are not negative');
        }
    }
}
