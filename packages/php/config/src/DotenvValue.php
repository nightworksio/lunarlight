<?php

declare(strict_types=1);

namespace Lunarlight\Config;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * What a setting of an environment file says, as Compose reads it.
 *
 * A reference the file holds is the operator's, and is kept as it is written: the expansion is
 * Compose's to do. {@see DotenvValue::$refers} says whether there is one. A setting is often a
 * credential, so its text is held where no dump shows it.
 */
final readonly class DotenvValue
{
    private SensitiveParameterValue $text;

    /** @internal */
    public function __construct(
        #[SensitiveParameter]
        string $text,
        /**
         * Whether Compose expands a reference in it: a `$` outside single quotes, not written `$$` or
         * `\$`, before `{`, a letter or `_`.
         */
        public bool $refers,
    ) {
        $this->text = new SensitiveParameterValue($text);
    }

    /** The value, its quotes and escapes read, `$$` read as one `$`, and every reference as written. */
    public function text(): string
    {
        /** @var string */
        return $this->text->getValue();
    }

    /** @return array{bytes: int, refers: bool} */
    public function __debugInfo(): array
    {
        return ['bytes' => \strlen($this->text()), 'refers' => $this->refers];
    }
}
