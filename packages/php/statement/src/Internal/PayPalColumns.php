<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Lunarlight\Csv\Row;
use SensitiveParameter;

/**
 * The cells of a row of a PayPal export by their headers, in the language of the file.
 *
 * @internal
 */
final readonly class PayPalColumns
{
    /** @param list<string> $headers */
    public function __construct(public PayPalLanguage $language, #[SensitiveParameter] public array $headers) {}

    public function told(Row $row, #[SensitiveParameter] string $header): ?string
    {
        $at = array_search($header, $this->headers, true);

        return $at === false ? null : Text::stated($row->cell($at));
    }

    /** The figure under `header`: nothing where the cell is blank, and `false` where it is no figure. */
    public function figure(Row $row, #[SensitiveParameter] string $header): Money|false|null
    {
        $written = $this->told($row, $header);
        if ($written === null) {
            return null;
        }
        $currency = Money::currency($this->told($row, $this->language->currency) ?? '');

        return $currency === null ? false : (Flaw::ok(Amount::grouped($written, $currency)) ?? false);
    }

    public function gross(Row $row): ?Money
    {
        $figure = $this->figure($row, $this->language->gross);

        return $figure === false ? null : $figure;
    }
}
