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
 *
 * `new Limits()` gives those, and each method that sets a bound answers new limits.
 */
final readonly class Limits
{
    /** A mebibyte, the most bytes a file has by default. */
    public const int BYTES = 1024 * 1024;

    /** The most lines a file has by default. */
    public const int LINES = 100_000;

    /** @throws InvalidArgumentException where a bound is negative */
    public function __construct(
        private int $bytes = self::BYTES,
        private int $lines = self::LINES,
        private YamlOptions $yaml = new YamlOptions(),
    ) {
        if ($bytes < 0 || $lines < 0) {
            throw new InvalidArgumentException('limits are not negative');
        }
    }

    /**
     * The same limits, reading at most `bytes` bytes of a file.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function bytes(int $bytes): self
    {
        return new self($bytes, $this->lines, $this->yaml);
    }

    /**
     * The same limits, reading at most `lines` lines of a file. A file that ends in a line end has
     * as many lines as line ends; one that does not has one more.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function lines(int $lines): self
    {
        return new self($this->bytes, $lines, $this->yaml);
    }

    /**
     * The same limits, reading a YAML file within `yaml` in place of the yaml package's defaults:
     * its own bounds, which count what its aliases expand to.
     */
    public function yaml(YamlOptions $yaml): self
    {
        return new self($this->bytes, $this->lines, $yaml);
    }

    /** The most bytes of a file that are read. */
    public function mostBytes(): int
    {
        return $this->bytes;
    }

    /** The most lines of a file that are read. */
    public function mostLines(): int
    {
        return $this->lines;
    }

    /** What a YAML file is read within. */
    public function yamlOptions(): YamlOptions
    {
        return $this->yaml;
    }
}
