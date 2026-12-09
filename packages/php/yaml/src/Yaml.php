<?php

declare(strict_types=1);

namespace Lunarlight\Yaml;

use Lunarlight\Yaml\Internal\Reading;
use SensitiveParameter;

/**
 * YAML a stranger wrote, read within bounds into the values the core schema of YAML 1.2 says it
 * holds, as the Rust crate `lunarlight-yaml` reads it: the same values, at the same bytes, and the
 * same refusals by the same names.
 *
 * The syntax is read by a scanner and a parser written after those of `saphyr-parser`, which the
 * Rust crate reads with, so that a text that is not YAML is refused at the same byte. A text is
 * UTF-8: one that is not is refused as {@see Reason::Syntax} at the first byte that is no part of
 * a character.
 */
final class Yaml
{
    /**
     * The one document `text` holds.
     *
     * @throws YamlError {@see Reason::TooLarge} for a text longer than `options` allow, before
     *                   anything is read; {@see Reason::Syntax} for a text that is not YAML,
     *                   {@see Reason::Empty} for one that holds no document and
     *                   {@see Reason::Documents} at the second document of one that holds more;
     *                   `tag`, `merge_key`, `key`, `duplicate_key`, `alias` and `overflow` at the
     *                   first value or key it does not take; `too_many`, `too_long` and `too_deep`
     *                   at the first value that passes a bound, each alias counted as the value it
     *                   names
     */
    public static function read(#[SensitiveParameter] string $text, Options $options = new Options()): Document
    {
        $reading = new Reading($text, $options);

        return $reading->documents(true)[0] ?? throw $reading->error(Reason::Empty, $reading->length());
    }

    /**
     * Every document `text` holds, in order: none for a text that is empty, or comments alone. The
     * bounds are those of the text, not of each document: the values of all of them together are
     * counted against the limits.
     *
     * @return list<Document>
     *
     * @throws YamlError as {@see Yaml::read()} does, but for `empty` and `documents`, which a stream
     *                   is never refused with
     */
    public static function readAll(#[SensitiveParameter] string $text, Options $options = new Options()): array
    {
        return new Reading($text, $options)->documents(false);
    }
}
