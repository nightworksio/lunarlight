<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use Lunarlight\Yaml\Style;
use SensitiveParameter;

/**
 * A token and where it is, from its start to past its end.
 *
 * @internal
 */
final readonly class Token
{
    /**
     * @param string $text a scalar's text, the name of an anchor or an alias, or the handle of a
     *                     tag or of a `%TAG` directive
     * @param string $suffix the suffix of a tag, or the prefix of a `%TAG` directive
     */
    public function __construct(
        public TokenKind $kind,
        public Marker $start,
        public Marker $end,
        #[SensitiveParameter]
        public string $text = '',
        #[SensitiveParameter]
        public string $suffix = '',
        public Style $style = Style::Plain,
    ) {}
}
