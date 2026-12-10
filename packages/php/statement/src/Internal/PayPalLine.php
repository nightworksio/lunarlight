<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Lunarlight\Csv\Row;
use SensitiveParameter;

/**
 * A row of a PayPal export that is a payment or a conversion.
 *
 * @internal
 */
final readonly class PayPalLine
{
    public function __construct(
        public Row $row,
        public bool $conversion,
        #[SensitiveParameter]
        public ?string $id,
        #[SensitiveParameter]
        public ?string $reference,
    ) {}
}
