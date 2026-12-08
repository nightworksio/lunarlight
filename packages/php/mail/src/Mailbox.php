<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

use Lunarlight\Bytes\Text;
use Lunarlight\Mail\Internal\Characters;
use SensitiveParameter;

/** A mailbox: an address and the display name it is shown by, if any. */
final readonly class Mailbox
{
    /** The most bytes of a display name. */
    public const int MOST_NAME = 256;

    private function __construct(
        /** The display name, where it has one. */
        public ?string $name,
        /** The address. */
        public Address $address,
    ) {}

    /**
     * `address` shown as `name`, where `name` is one that is written; a name of whitespace alone,
     * or none, shows none.
     *
     * @throws MailError {@see Kind::BadName} where `name` is longer than {@see self::MOST_NAME}
     *                   bytes or holds a character that would end a line, close a quoted string or stand for an
     *                   address
     */
    public static function of(?string $name, Address $address): self
    {
        if ($name === null) {
            return new self(null, $address);
        }
        $name = Text::trimmed(Characters::text($name));
        if ($name === '') {
            return new self(null, $address);
        }
        if (\strlen($name) > self::MOST_NAME
            || Characters::control($name)
            || preg_match('/[\x{2028}\x{2029}"\\\\<>]/u', $name) === 1) {
            throw new MailError(Kind::BadName);
        }

        return new self($name, $address);
    }

    /**
     * The mailbox `text` writes, `local@domain` or `Name <local@domain>`, the name in double
     * quotes or not, its address in ASCII alone.
     *
     * It reads one mailbox and no list, group or comment: a comma, a second address or text after
     * the angle brackets is refused, so no text read as one mailbox names two.
     *
     * @throws MailError why `text` is not such a mailbox: {@see Kind::Control}, {@see Kind::Empty},
     *                   {@see Kind::Unaddressed}, {@see Kind::BadName}, or why its address is none, as
     *                   {@see Address::parse()} says
     */
    public static function parse(#[SensitiveParameter] string $text): self
    {
        return self::parsedAs($text, false);
    }

    /**
     * The mailbox `text` writes, as {@see self::parse()} reads one, its address read as
     * {@see Address::parseUtf8()} reads one.
     *
     * @throws MailError as {@see self::parse()}
     */
    public static function parseUtf8(#[SensitiveParameter] string $text): self
    {
        return self::parsedAs($text, true);
    }

    private static function parsedAs(#[SensitiveParameter] string $text, bool $utf8): self
    {
        $text = Characters::text($text);
        if (Characters::control($text)) {
            throw new MailError(Kind::Control);
        }
        // A text of nothing but white space is read as the address it is not, which is empty.
        $text = Text::trimmed($text);
        if (!str_ends_with($text, '>')) {
            if (strpbrk($text, '<>') !== false || Characters::whitespace($text)) {
                throw new MailError(Kind::Unaddressed);
            }

            return self::of(null, Address::parsedAs($text, $utf8));
        }
        $angled = substr($text, 0, -1);
        $at = strrpos($angled, '<');
        if ($at === false) {
            throw new MailError(Kind::Unaddressed);
        }
        $address = Address::parsedAs(substr($angled, $at + 1), $utf8);
        $name = Text::trimmed(substr($angled, 0, $at));
        if (\strlen($name) >= 2 && str_starts_with($name, '"') && str_ends_with($name, '"')) {
            $name = substr($name, 1, -1);
        }

        return self::of($name, $address);
    }

    /**
     * The mailbox as a person writes it, which {@see self::parse()} reads back:
     * `Name <local@domain>`, or its address alone. A header writes it otherwise, quoted or
     * encoded as its name needs.
     */
    public function written(): string
    {
        return $this->name === null ? (string) $this->address : "{$this->name} <{$this->address}>";
    }
}
