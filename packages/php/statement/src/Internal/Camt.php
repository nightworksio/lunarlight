<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Lunarlight\Bytes\Utf8;
use Lunarlight\Statement\Unreadable;
use SensitiveParameter;

/**
 * Reading the ISO 20022 cash management messages: CAMT.053, the statement of a day, CAMT.052,
 * the report during it, and CAMT.054, the notification of single bookings.
 *
 * The three differ in what they are for and hardly in how they are written: each holds a group
 * header and then statements (`Stmt`), reports (`Rpt`) or notifications (`Ntfctn`) of an
 * account, with its balances and its entries. One reader takes all three and every version of
 * them, and answers one statement per `Stmt`, `Rpt` or `Ntfctn`.
 *
 * The document is read as a stream, and only one element of it at a time is held as a tree: an
 * entry, a balance or the account, each of which is small and bounded by the ceilings. The text
 * has to be UTF-8, which is what banks write.
 *
 * @internal
 */
final class Camt
{
    /** The element each kind of message is in, under `Document`. */
    private const array MESSAGES = ['BkToCstmrStmt', 'BkToCstmrAcctRpt', 'BkToCstmrDbtCdtNtfctn'];

    /** The element that holds one account's statement, report or notification. */
    private const array STATEMENTS = ['Stmt', 'Rpt', 'Ntfctn'];

    /**
     * The codes of a balance that opens a statement: the opening booked balance, and the closing
     * balance of the statement before.
     */
    private const array OPENING = ['OPBD', 'PRCD'];

    /** The code of the closing booked balance. */
    private const string CLOSING = 'CLBD';

    private ?string $message = null;

    private int $entries = 0;

    /** @var list<Open> */
    private array $done = [];

    private function __construct(
        private readonly Ceilings $ceilings,
        #[SensitiveParameter]
        private readonly string $text,
        private readonly Xml $source,
    ) {}

    /**
     * Reads a CAMT.052, CAMT.053 or CAMT.054 document into its statements, in the order of the
     * file.
     *
     * It refuses with `not_text` when the bytes are not UTF-8, `not_this_format` when they are not
     * XML or the document is not one of the three messages, `dtd` and `entity` for a document type
     * and for a reference to anything one would declare, the error of a ceiling when the file
     * passes one, and otherwise the error of the element that could not be read, with its line.
     *
     * @return list<Open>
     */
    public static function read(#[SensitiveParameter] string $bytes, Ceilings $ceilings): array
    {
        $ceilings->admit($bytes);
        if (!Utf8::is($bytes)) {
            throw Refused::notText();
        }
        $text = Text::withoutBom($bytes);
        if (!str_starts_with(Text::trimStart($text), '<')) {
            throw Refused::notThisFormat();
        }
        $reading = new self($ceilings, $text, new Xml($text, $ceilings->depth));
        // How many of `Document` and its message element are open.
        $depth = 0;
        $found = false;
        for ($event = $reading->next(); $event !== Xml::EOF; $event = $reading->next()) {
            if ($event === Xml::END) {
                $depth = max($depth - 1, 0);

                continue;
            }
            if (!$event instanceof XmlElement) {
                continue;
            }
            $name = $event->local;
            if ($depth === 0 && $name === 'Document') {
                $depth = 1;
            } elseif ($depth === 1 && \in_array($name, self::MESSAGES, true)) {
                $depth = 2;
                $found = true;
            } elseif ($depth < 2) {
                throw Refused::notThisFormat();
            } elseif (\in_array($name, self::STATEMENTS, true)) {
                $reading->statement();
            } else {
                $header = $reading->tree($event);
                $reading->message ??= $header->stated('MsgId');
            }
        }
        if (!$found) {
            throw Refused::notThisFormat();
        }

        return $reading->done;
    }

    private function context(): CamtContext
    {
        return new CamtContext($this->text, $this->message);
    }

    /**
     * The account a statement is of: its IBAN, or the other identifier an account without one has.
     *
     * @return ?array{number: string, currency: ?string}
     */
    private function account(XmlElement $node): ?array
    {
        $number = $node->stated('Id', 'IBAN') ?? $node->stated('Id', 'Othr', 'Id');
        $written = $node->child('Ccy');
        $code = null;
        if ($written !== null) {
            $code = Money::currency(Text::trim($written->ownText()))
                ?? throw Refused::badCurrency($this->context()->line($written));
        }

        return $number === null ? null : ['number' => $number, 'currency' => $code];
    }

    /**
     * A `Bal` element: its code and the balance it states.
     *
     * @return array{?string, Balance}
     */
    private function balance(XmlElement $node): array
    {
        $context = $this->context();
        $line = $context->line($node);
        $amount = $node->child('Amt') ?? throw Refused::malformed($line);
        $indicator = $node->child('CdtDbtInd') ?? throw Refused::badDirection($line);
        $money = $context->money($amount)->directed($context->debit($indicator));
        $date = $context->day($node->child('Dt')) ?? throw Refused::noDate($line);

        return [$node->stated('Tp', 'CdOrPrtry', 'Cd'), new Balance($money, $date)];
    }

    /**
     * The period a statement says it covers.
     *
     * @return ?array{from: string, to: string}
     */
    private function period(XmlElement $node): ?array
    {
        $line = $this->context()->line($node);
        $day = static function (string $name) use ($node, $line): ?string {
            $written = $node->stated($name);

            return $written === null ? null : Flaw::sure(Day::iso($written), $line);
        };
        $from = $day('FrDtTm');
        $to = $day('ToDtTm');

        return $from === null || $to === null ? null : ['from' => $from, 'to' => $to];
    }

    /** The next event of the document, refused in the words of this package. */
    private function next(): XmlElement|XmlText|string
    {
        try {
            return $this->source->read();
        } catch (XmlRefusal $refusal) {
            throw $this->refused($refusal);
        }
    }

    /** The rest of the element `node` opened, read into a tree, held to the field ceiling. */
    private function tree(XmlElement $node): XmlElement
    {
        try {
            $tree = $this->source->complete($node);
        } catch (XmlRefusal $refusal) {
            throw $this->refused($refusal);
        }
        $this->held($tree);

        return $tree;
    }

    /**
     * The refusal of a document, in the words of this package. A document with no element at all
     * is no message of any kind, which is what a file with only a declaration in it is.
     */
    private function refused(XmlRefusal $refusal): Unreadable
    {
        $line = Text::lineOf($this->text, $refusal->at);

        return match ($refusal->kind) {
            'doctype' => Refused::dtd($line),
            'entity' => Refused::entity($line),
            'too_deep' => Refused::tooDeep($this->ceilings->depth),
            'no_root' => Refused::notThisFormat(),
            default => Refused::malformed($line),
        };
    }

    /**
     * Refuses `element` when it, or an element within it, holds more text directly than the
     * field ceiling.
     *
     * The ceiling is on what one element of a tree holds. The elements that are read as a stream,
     * the document and a statement among them, hold little but the space between their children,
     * and a statement with thousands of entries holds a lot of that.
     */
    private function held(XmlElement $element): void
    {
        $walking = [$element];
        while (($next = array_pop($walking)) !== null) {
            $holds = 0;
            foreach ($next->content as $node) {
                if ($node instanceof XmlElement) {
                    $walking[] = $node;

                    continue;
                }
                $holds += \strlen($node->said);
                if ($holds > $this->ceilings->field) {
                    throw Refused::fieldTooLong(Text::lineOf($this->text, $node->start), $this->ceilings->field);
                }
            }
        }
    }

    /** Adds to the statement what one element directly inside it says. */
    private function state(Open $open, int &$notBooked, XmlElement $node): void
    {
        switch ($node->local) {
            case 'Id':
                $open->id = Text::stated($node->ownText());
                break;
                // The electronic sequence number is the one a bank counts without gaps. The legal
                // one is the number on paper.
            case 'ElctrncSeqNb':
                $open->sequence = Text::stated($node->ownText());
                break;
            case 'LglSeqNb':
                $open->sequence ??= Text::stated($node->ownText());
                break;
            case 'FrToDt':
                $open->period = $this->period($node);
                break;
            case 'Acct':
                $open->account = $this->account($node);
                break;
            case 'Bal':
                [$code, $balance] = $this->balance($node);
                if (\in_array($code ?? '', self::OPENING, true)) {
                    $open->opening ??= $balance;
                }
                if ($code === self::CLOSING) {
                    $open->closing ??= $balance;
                }
                break;
            case 'Ntry':
                ++$this->entries;
                $this->ceilings->admitEntries($this->entries);
                $booked = CamtEntry::read($node, $this->context());
                if ($booked === null) {
                    ++$notBooked;
                } else {
                    array_push($open->entries, ...$booked);
                }
                break;
                // A message carries more than a ledger needs, and a later version may add to it.
        }
    }

    /** Reads the statement whose element just opened, to where it closes. */
    private function statement(): void
    {
        $open = new Open();
        $notBooked = 0;
        // The document cannot end inside the statement, so an end is the statement closing.
        for ($event = $this->next(); $event !== Xml::END && $event !== Xml::EOF; $event = $this->next()) {
            if ($event instanceof XmlElement) {
                $this->state($open, $notBooked, $this->tree($event));
            }
        }
        if ($notBooked > 0) {
            $open->remarks[] = ['not_booked' => ['count' => $notBooked]];
        }
        $this->done[] = $open;
    }
}
