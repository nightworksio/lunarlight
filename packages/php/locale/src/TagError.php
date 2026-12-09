<?php

declare(strict_types=1);

namespace Lunarlight\Locale;

use InvalidArgumentException;
use Lunarlight\Bytes\Text;
use SensitiveParameter;

/**
 * Why a text is not a language tag, or not one that can be used.
 *
 * It may hold a part of the text, which can be anything: the message quotes it as Rust's `{:?}`
 * does, so that it reads the same in every language.
 */
final class TagError extends InvalidArgumentException
{
    /** @internal */
    public function __construct(
        public readonly Fault $fault,
        /**
         * The subtag it is about, which is empty where two hyphens meet, or null for a tag too long.
         * For {@see Fault::Unspellable} it is the part, as the side it was found on writes it,
         * and for {@see Fault::NoLikelySubtags} the language.
         */
        #[SensitiveParameter]
        public readonly ?string $subtag = null,
    ) {
        $quoted = Text::debugQuoted($subtag ?? '');
        parent::__construct(match ($fault) {
            Fault::TooLong => 'the language tag is longer than ' . Tag::MOST_BYTES . ' bytes',
            Fault::Malformed => "{$quoted} cannot be where it is in a language tag",
            Fault::Repeated => "{$quoted} is in the language tag twice",
            Fault::Unregistered => "{$quoted} is not in the registry of language subtags",
            Fault::Unspellable => "{$quoted} cannot be said both in a language tag and in that spelling",
            Fault::NoLikelySubtags => "no script or region is known to be likely for {$quoted}",
            Fault::NotUtf8 => 'the language tag is not UTF-8',
        });
    }
}
