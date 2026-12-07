<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

use Lunarlight\Mail\Internal\Characters;
use SensitiveParameter;
use Stringable;

/**
 * An address, `local@domain`, as it is written in a header and in an envelope: a dot-atom local
 * part (RFC 5322 §3.4.1), never the quoted form RFC 5321 §4.1.2 says to avoid, and an ASCII
 * domain of host-name labels.
 *
 * It holds no space, control character, comma, quote or angle bracket, so it can be written
 * whole wherever an address stands, and no text read as one can add a field or a recipient.
 */
final readonly class Address implements Stringable
{
    /** The most bytes of a local part (RFC 5321 §4.5.3.1.1). */
    public const int MOST_LOCAL = 64;

    /** The most bytes of a domain's label (RFC 1035 §2.3.4). */
    public const int MOST_LABEL = 63;

    /** The most bytes of an address: a path of at most 256 bytes less its angle brackets (RFC 5321 §4.5.3.1.3). */
    public const int MOST_ADDRESS = 254;

    private function __construct(
        /** The part before the `@`. */
        #[SensitiveParameter]
        public string $local,
        /** The part after the `@`. */
        #[SensitiveParameter]
        public string $domain,
    ) {}

    /**
     * The address `text` writes, in ASCII alone.
     *
     * @throws MailError why `text` is not such an address: {@see Kind::Empty}, {@see Kind::TooLong},
     *                   {@see Kind::Unaddressed}, {@see Kind::BadLocal} or {@see Kind::BadDomain}. No error
     *                   repeats the text.
     */
    public static function parse(#[SensitiveParameter] string $text): self
    {
        return self::parsedAs(Characters::text($text), false);
    }

    /**
     * The address `text` writes, as one is written with SMTPUTF8 (RFC 6531): its local part may
     * hold characters beyond ASCII, none of them a control, a space or one that hides or
     * reorders text; its domain is ASCII still, an international one in its `xn--` form.
     *
     * @throws MailError as {@see self::parse()}
     */
    public static function parseUtf8(#[SensitiveParameter] string $text): self
    {
        return self::parsedAs(Characters::text($text), true);
    }

    /** @internal `text`, which is UTF-8, read as an address, beyond ASCII where `utf8` says so. */
    public static function parsedAs(#[SensitiveParameter] string $text, bool $utf8): self
    {
        if ($text === '') {
            throw new MailError(Kind::Empty);
        }
        if (\strlen($text) > self::MOST_ADDRESS) {
            throw new MailError(Kind::TooLong);
        }
        $at = strrpos($text, '@');
        if ($at === false) {
            throw new MailError(Kind::Unaddressed);
        }
        $local = substr($text, 0, $at);
        $domain = substr($text, $at + 1);
        if (!Characters::dotAtom($local, $utf8) || \strlen($local) > self::MOST_LOCAL) {
            throw new MailError(Kind::BadLocal);
        }
        if (!Characters::hostName($domain)) {
            throw new MailError(Kind::BadDomain);
        }

        return new self($local, $domain);
    }

    /** Whether it is ASCII alone, as every address is without SMTPUTF8. */
    public function isAscii(): bool
    {
        return preg_match('/^[\x00-\x7F]*$/D', $this->local) === 1;
    }

    /** Whether `other` names the same mailbox: the local part as written, the domain in any case (RFC 5321 §2.4). */
    public function same(self $other): bool
    {
        return $this->local === $other->local && strcasecmp($this->domain, $other->domain) === 0;
    }

    public function __toString(): string
    {
        return "{$this->local}@{$this->domain}";
    }
}
