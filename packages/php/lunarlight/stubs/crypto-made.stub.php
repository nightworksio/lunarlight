<?php

// The classes ext-lunarlight registers for `crypto`, under `Lunarlight\Crypto\`, as PHP declares
// them, for an analysis and for an editor: a certificate made and signed by its own key, or by an
// authority the caller holds. The stubs of `crypto` are a file for each part of it,
// `crypto-<part>.stub.php`. A plain value is a `readonly` property, which the extension serves by a
// getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Crypto {
    use InvalidArgumentException;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /** A name a certificate is made out to: a host's name in DNS, or an address. */
    final class Named
    {
        private function __construct()
        {
        }

        /**
         * The host's name `name`: labels of letters, digits and hyphens joined by dots, the first of
         * them `*` alone where another follows. A name in another script is written as its A-labels.
         *
         * @throws MadeError of `name` where it is not one
         */
        public static function dns(string $name): self
        {
        }

        /**
         * The address whose bytes are `octets`, as `inet_pton()` writes them.
         *
         * @throws ValueError where they are neither 4 nor 16 bytes
         */
        public static function address(string $octets): self
        {
        }
    }

    /**
     * A certificate to be made, signed by its own key, written byte by byte as every language writes
     * it. Each method answers a certificate asked anew.
     */
    final class SelfSigned
    {
        /** The first second a certificate's date is written for. */
        public const int FIRST_SECOND = -62167219200;

        /** The last second a certificate's date is written for, which RFC 5280 gives one with no end. */
        public const int LAST_SECOND = 253402300799;

        /** The most characters of a common name. */
        public const int MOST_COMMON_NAME = 64;

        private function __construct()
        {
        }

        /**
         * A certificate made out to `names`, in their order, for a server, holding from the Unix
         * epoch to {@see SelfSigned::LAST_SECOND}.
         *
         * @param list<Named> $names
         *
         * @throws MadeError of `no_name` where there is none
         * @throws TypeError where one of them is no Named
         */
        public static function of(array $names): self
        {
        }

        /** @throws MadeError of `common_name` where it is empty, too long or holds a control character */
        public function withCommonName(string $name): self
        {
        }

        /**
         * The same certificate, holding from the second `notBefore` to the second `notAfter`, both
         * included, in seconds since the Unix epoch.
         *
         * @throws MadeError of `dates`
         */
        public function holding(int $notBefore, int $notAfter): self
        {
        }

        /**
         * The same certificate, its key for `purposes`, and for no purpose named where there is none.
         *
         * @param list<Purpose> $purposes
         *
         * @throws TypeError where one of them is no Purpose
         */
        public function forPurposes(array $purposes): self
        {
        }

        /** The same certificate, signed under `algorithm`, which must fit the key. */
        public function signedUnder(Algorithm $algorithm): self
        {
        }

        /**
         * The certificate, signed by `key`, which it is made for.
         *
         * @throws MadeError of `algorithm` where the algorithm does not fit the key
         * @throws CryptoError where the key is refused
         * @throws X509Error of `too_large` where it would be larger than a certificate is read from
         */
        public function sign(#[SensitiveParameter] PrivateKey $key): Certificate
        {
        }
    }

    /**
     * A network an authority may vouch for the addresses of: an address, and how many of its first
     * bits every address in it starts with.
     */
    final class Network
    {
        private function __construct()
        {
        }

        /**
         * The network of the addresses whose first `bits` bits are those of `octets`, four bytes of
         * IPv4 or sixteen of IPv6 as `inet_pton()` writes them, or that address alone where `bits`
         * is left out.
         *
         * @throws MadeError of `network` for more bits than the address has, or one set past them
         * @throws ValueError where the bytes are neither
         */
        public static function of(string $octets, ?int $bits = null): self
        {
        }
    }

    /**
     * An authority of the caller's own, to be made, signed by its own key: for an
     * {@see Authority} to issue under. It may vouch for the hosts and the networks it permits
     * alone, each kind it is given none of excluded whole, and has no authority below it unless
     * `withPathLength()` says so, each marked critical. OpenSSL holds a chain to both.
     */
    final class SelfSignedAuthority
    {
        private function __construct()
        {
        }

        /**
         * An authority of the common name `name` that may vouch for the hosts of `hosts` and those
         * below them, and for the addresses in `networks`, and for no other host or address, holding
         * from the Unix epoch to {@see SelfSigned::LAST_SECOND}.
         *
         * @param list<string> $hosts
         * @param list<Network> $networks
         *
         * @throws MadeError of `common_name`, of `name` where one of them is no host's name, a
         *                   wildcard among them, and of `unreadable_constraints` where there is
         *                   neither a host nor a network
         * @throws TypeError where a host is no string or a network no Network
         */
        public static function permitting(string $name, array $hosts, ?array $networks = null): self
        {
        }

        /**
         * An authority of the common name `name` that may vouch for any name and address there is:
         * whoever holds its key is every host there is to whoever trusts it.
         *
         * @throws MadeError of `common_name`
         */
        public static function ofAnyName(string $name): self
        {
        }

        /**
         * The same authority, with at most `longest` authorities between it and a key's certificate.
         *
         * @throws ValueError where that is below 0 or past 4294967295
         */
        public function withPathLength(int $longest): self
        {
        }

        /**
         * The same authority, holding from the second `notBefore` to the second `notAfter`, both
         * included, in seconds since the Unix epoch.
         *
         * @throws MadeError of `dates`
         */
        public function holding(int $notBefore, int $notAfter): self
        {
        }

        /**
         * The same authority, with the keys below it for `purposes` alone, and for no purpose named
         * where there is none, which is how it is made. A root's own certificate is to name none
         * (Baseline Requirements, section 7.1.2.1.2), and {@see Check} reads none.
         *
         * @param list<Purpose> $purposes
         *
         * @throws TypeError where one of them is no Purpose
         */
        public function forPurposes(array $purposes): self
        {
        }

        /** The same authority, signed under `algorithm`, which must fit the key. */
        public function signedUnder(Algorithm $algorithm): self
        {
        }

        /**
         * The authority's certificate, signed by `key`, which it is made for.
         *
         * @throws MadeError of `algorithm` where the algorithm does not fit the key
         * @throws CryptoError where the key is refused
         */
        public function sign(#[SensitiveParameter] PrivateKey $key): Certificate
        {
        }
    }

    /**
     * An authority the caller holds, its certificate and its private key, which issues the
     * certificates of the keys below it. It holds the key, so a dump shows its redaction, it has no
     * string, and it cannot be serialised.
     */
    final class Authority
    {
        private function __construct()
        {
        }

        /** @throws MadeError of `not_an_authority` or `unreadable_constraints` */
        public static function of(Certificate $certificate, #[SensitiveParameter] PrivateKey $key): self
        {
        }

        /**
         * The certificate `asked` asks for, for whoever holds the private half of `key`, issued by
         * this authority and signed with its key.
         *
         * @throws MadeError of `algorithm`, `unpaired` or `outside_constraints`
         * @throws CryptoError where the authority's key is refused
         * @throws X509Error of `too_large` where it would be larger than a certificate is read from
         */
        public function issue(SelfSigned $asked, PublicKey $key): Certificate
        {
        }

        /**
         * What a dump shows of it: the name of its key and the key's redaction.
         *
         * @return array{name: ?string, key: string}
         */
        public function __debugInfo(): array
        {
        }
    }

    /** Why a certificate is not made, in the order they are asked. */
    enum MadeReason: string
    {
        /** It is made out to no name and no address. */
        case NoName = 'no_name';

        /** A name is not one a certificate is made out to in DNS. */
        case Name = 'name';

        /** A network is of more bits than its address has, or has a bit set past them. */
        case Network = 'network';

        /** The common name is empty, too long, or holds a control character. */
        case CommonName = 'common_name';

        /** A date is outside the years a certificate is written for, or the first is after the last. */
        case Dates = 'dates';

        /** The algorithm is not one a certificate is signed under here, or does not fit the key. */
        case Algorithm = 'algorithm';

        /** Its issuer is no authority, may not sign certificates, or has an empty subject. */
        case NotAnAuthority = 'not_an_authority';

        /** The authority's name constraints cannot be read. */
        case UnreadableConstraints = 'unreadable_constraints';

        /** The authority's key is not the one its certificate is for. */
        case Unpaired = 'unpaired';

        /** It would bear a name its authority may not vouch for. */
        case OutsideConstraints = 'outside_constraints';
    }

    /**
     * A certificate that is not made: why. A certificate that would not be read is an
     * {@see X509Error}, and a key the signer refuses a {@see CryptoError}. Only the extension makes
     * one. Where the extension carries `problem`, it explains itself as the problem its caller sees.
     */
    final class MadeError extends InvalidArgumentException implements Explain, Refusal
    {
        /** Why the certificate is not made. */
        public readonly MadeReason $reason;

        private function __construct()
        {
        }

        public function reason(): MadeReason
        {
        }

        /** Why, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /** This refusal, explained as the problem `code`, with its message as the detail. */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }
}
