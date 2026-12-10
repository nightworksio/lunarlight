<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Http\Internal\SpecialUse;
use SensitiveParameter;
use Stringable;

/**
 * A host name, such as `api.example`: labels of ASCII letters, digits and hyphens, parted by dots,
 * read as the Rust crate `lunarlight-http` reads one.
 *
 * It is the grammar of RFC 952 as RFC 1123 (section 2.1) relaxes it. Each label is 1 to
 * {@see HostName::MOST_LABEL_BYTES} bytes of letters, digits and hyphens, and neither begins nor
 * ends with a hyphen; the name is at most {@see HostName::MOST_BYTES}. One label is a name, as
 * `localhost` is.
 *
 * The last label is not a number: all digits, or `0x` and hexadecimal digits. A URL parser reads
 * any host whose last label is a number as an IPv4 address, so `10.1` and `api.0x7f` are refused
 * here rather than read as a name and reached as an address.
 *
 * A name in another script is written in its ASCII form, its IDNA A-labels, and taken as written:
 * nothing is mapped, decoded or normalised. One dot after the last label is the root; it is kept,
 * does not count towards the length, and is no part of comparing. The name is kept as written, and
 * its case is folded only to compare.
 *
 * A special-use name is one no resolver on the internet answers for anyone: `localhost`, a name of
 * the local network such as one under `local`, one set aside for tests and examples such as
 * `example`. {@see HostName::specialUseOf()} answers by IANA's registry of special-use domain
 * names and by `internal`, and {@see HostName::customaryOf()} by `lan` and `localdomain`, which
 * routers answer for their own network and no registry sets aside, so a caller asks for them by
 * name. Both read `data/special-use.txt`, the crate's file.
 */
final readonly class HostName implements Stringable
{
    /** The most bytes of a name, its root's dot left out (RFC 1035, section 2.3.4). */
    public const int MOST_BYTES = 253;

    /** The most bytes of one label (RFC 1035, section 2.3.4). */
    public const int MOST_LABEL_BYTES = 63;

    private function __construct(#[SensitiveParameter] private string $written) {}

    /**
     * `text`, where it is a host name.
     *
     * @throws HostNameError naming the first fault from the left and the byte it is at; a text
     *                       longer than any name is refused by its length before it is read
     */
    public static function of(#[SensitiveParameter] string $text): self
    {
        $name = self::unrooted($text);
        if (\strlen($name) > self::MOST_BYTES) {
            throw new HostNameError(HostNameFault::TooLong, self::MOST_BYTES);
        }
        if ($name === '') {
            throw new HostNameError(HostNameFault::Empty, 0);
        }
        $start = 0;
        $labels = explode('.', $name);
        foreach ($labels as $label) {
            $fault = self::labelFault($label);
            if ($fault !== null) {
                throw new HostNameError($fault[0], $start + $fault[1]);
            }
            $start += \strlen($label) + 1;
        }
        $last = $labels[\count($labels) - 1];
        if (self::numeric($last)) {
            throw new HostNameError(HostNameFault::Numeric, \strlen($name) - \strlen($last));
        }

        return new self($text);
    }

    /** Whether `text` is a host name. */
    public static function is(#[SensitiveParameter] string $text): bool
    {
        try {
            self::of($text);
        } catch (HostNameError) {
            return false;
        }

        return true;
    }

    /**
     * The special-use name `name` is or is under, by IANA's registry and `internal`, in lower case,
     * or null where it is neither.
     *
     * `name` is any text a host is written as, compared without regard to ASCII case and with any
     * dots after its last label left out: a name has one dot of the root at most, and a resolver
     * asked for `localhost..` may read it as `localhost`. A name is under a listed one where it
     * ends in a dot and that name. A host that is no host name, such as one with an underscore, is
     * answered all the same.
     */
    public static function specialUseOf(#[SensitiveParameter] string $name): ?string
    {
        return SpecialUse::listed($name, ['registry', 'private']);
    }

    /**
     * The customary name of a local network `name` is or is under, `lan` or `localdomain`, read as
     * {@see HostName::specialUseOf()} reads a name, or null where it is neither.
     */
    public static function customaryOf(#[SensitiveParameter] string $name): ?string
    {
        return SpecialUse::listed($name, ['customary']);
    }

    /** The special-use name this name is or is under: `example` for `api.example`. */
    public function specialUse(): ?string
    {
        return self::specialUseOf($this->written);
    }

    /** The customary name of a local network this name is or is under: `lan` for `printer.lan`. */
    public function customary(): ?string
    {
        return self::customaryOf($this->written);
    }

    /**
     * Whether `label`, the last of a host, is a number as a URL parser reads one.
     *
     * @internal
     */
    public static function numeric(#[SensitiveParameter] string $label): bool
    {
        return preg_match('/\A(?:[0-9]*|0[xX][0-9a-fA-F]*)\z/', $label) === 1;
    }

    /** The name as it was written, with its root's dot where it has one. */
    public function __toString(): string
    {
        return $this->written;
    }

    /** Whether the name is written with the dot of the root after its last label. */
    public function rooted(): bool
    {
        return str_ends_with($this->written, '.');
    }

    /**
     * The name's labels as written, from the first to the last, the root left out.
     *
     * @return non-empty-list<string>
     */
    public function labels(): array
    {
        return explode('.', self::unrooted($this->written));
    }

    /** The form the name is compared in: in lower case, without the root's dot. */
    public function folded(): string
    {
        return strtolower(self::unrooted($this->written));
    }

    /** Whether `other` names the same host: their folded forms are the same. */
    public function same(self $other): bool
    {
        return $this->folded() === $other->folded();
    }

    /** `text` without the one dot after its last label that stands for the root. */
    private static function unrooted(#[SensitiveParameter] string $text): string
    {
        return str_ends_with($text, '.') ? substr($text, 0, -1) : $text;
    }

    /**
     * The first fault of `label` and the byte of the label it is at, or null where it is a label.
     *
     * @return ?array{HostNameFault, int}
     */
    private static function labelFault(#[SensitiveParameter] string $label): ?array
    {
        if ($label === '') {
            return [HostNameFault::EmptyLabel, 0];
        }
        if ($label[0] === '-') {
            return [HostNameFault::Hyphen, 0];
        }
        $run = strspn($label, 'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-');
        if ($run < \strlen($label) && $run < self::MOST_LABEL_BYTES) {
            return [HostNameFault::Character, $run];
        }
        if (\strlen($label) > self::MOST_LABEL_BYTES) {
            return [HostNameFault::LabelTooLong, self::MOST_LABEL_BYTES];
        }
        if (str_ends_with($label, '-')) {
            return [HostNameFault::Hyphen, \strlen($label) - 1];
        }

        return null;
    }
}
