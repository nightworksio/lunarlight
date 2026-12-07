<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat;

use Lunarlight\Locale\Tag;
use Lunarlight\Locale\TagError;
use SensitiveParameter;
use ValueError;

/**
 * The locale a message is written for, as a language tag.
 *
 * @internal
 */
final class Language
{
    /**
     * The tag `text` writes.
     *
     * @throws ValueError where it is no language tag
     */
    public static function tag(#[SensitiveParameter] string $text): Tag
    {
        try {
            return Tag::parse($text);
        } catch (TagError $error) {
            throw new ValueError($error->getMessage(), previous: $error);
        }
    }
}
