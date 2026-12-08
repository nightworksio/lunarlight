<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use SensitiveParameter;

/**
 * A record of a movement of a CODA statement, with what the records after it add.
 *
 * @internal
 */
final class CodaMovement
{
    /** The structured communications that are the Belgian payment reference. */
    private const array PAYMENT_REFERENCE = ['101', '102'];

    /** The structured communication that is the creditor reference of ISO 11649. */
    private const string CREDITOR_REFERENCE = '100';

    public string $information = '';

    /** How many records after it are parts of it. */
    public int $details = 0;

    /**
     * @param string $numbers its sequence number and its detail number, which the records after
     *                        it repeat
     * @param string $kind the first digit of its transaction code, which says what kind of part
     *                     it is
     */
    public function __construct(
        public readonly Entry $entry,
        #[SensitiveParameter]
        public readonly string $numbers,
        public readonly string $kind,
        public readonly bool $structured,
        #[SensitiveParameter]
        public string $communication,
    ) {}

    /** Its entry, with what the records after it said. */
    public function booked(): Entry
    {
        $entry = $this->entry;
        $communication = Text::trimEnd($this->communication);
        if ($this->structured) {
            [$kind, $rest] = Text::splitAtBytes($communication, 3) ?? [$communication, ''];
            $twelve = implode('', \array_slice(Text::characters($rest), 0, 12));
            if (\in_array($kind, self::PAYMENT_REFERENCE, true) && \strlen($twelve) === 12 && Text::digits($twelve)) {
                $entry->remittance = '+++' . substr($twelve, 0, 3) . '/' . substr($twelve, 3, 4) . '/'
                    . substr($twelve, 7) . '+++';
            }
            if ($kind === self::CREDITOR_REFERENCE && str_starts_with($rest, 'RF')) {
                $entry->remittance = Text::stated($rest);
            }
            $entry->note('structured_type', $kind);
            $entry->note('structured_communication', $rest);
        } else {
            $entry->remittance = Text::stated(Text::collapse($communication));
        }
        $entry->note('information', Text::collapse($this->information));
        if ($this->details > 0) {
            $entry->note('details', (string) $this->details);
        }

        return $entry;
    }
}
