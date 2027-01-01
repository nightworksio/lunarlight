<?php

// The classes ext-lunarlight registers for `crypto`, under `Lunarlight\Crypto\`, as PHP declares
// them, for an analysis and for an editor: X.509 certificates read within bounds, and a chain of
// them checked to roots the caller gives. The stubs of `crypto` are a file for each part of it,
// `crypto-<part>.stub.php`. A plain value is a `readonly` property, which the extension serves by a
// getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Crypto {
    use DateTimeInterface;
    use InvalidArgumentException;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;

    /**
     * How a certificate is read: leniently, as RFC 5280 asks of a reader, taking a negative serial
     * number and ECDSA named with a `NULL` parameter, which real authenticators write; or strictly,
     * refusing each for its own reason.
     */
    enum Reading: string
    {
        case Lenient = 'lenient';

        case Strict = 'strict';
    }

    /**
     * A certificate, read in DER's one spelling within bounds. Nothing in it is a secret: a dump
     * shows its subject, its issuer and its dates. It is made by {@see Certificate::read()} alone, and
     * cannot be serialised.
     */
    final class Certificate
    {
        /** The most bytes a certificate is read from. */
        public const int MOST_CERTIFICATE_BYTES = 16384;

        /** The most certificates a chain holds, a root at its end included. */
        public const int MOST_CHAIN = 10;

        /** The most extensions a certificate carries, and the most attributes a name holds. */
        public const int MOST_PARTS = 64;

        /** The most names a certificate is read to be made out to. */
        public const int MOST_NAMES = 1024;

        private function __construct()
        {
        }

        /**
         * The certificate `der` is, read as `reading` says, leniently where it is left out.
         *
         * @throws X509Error where it is not one certificate read here
         */
        public static function read(#[SensitiveParameter] string $der, ?Reading $reading = null): self
        {
        }

        /** The DER it was read from, which a party pins by its SHA-256. */
        public function der(): string
        {
        }

        /** Its version, 1 or 3. */
        public function version(): int
        {
        }

        /** The magnitude of its serial number, in its fewest bytes. */
        public function serial(): string
        {
        }

        /** Whether its serial number is negative, which a lenient reading takes. */
        public function negativeSerial(): bool
        {
        }

        public function issuer(): Name
        {
        }

        public function subject(): Name
        {
        }

        /** The first second it holds, in seconds since the Unix epoch. */
        public function notBefore(): int
        {
        }

        /** The last second it holds, in seconds since the Unix epoch. */
        public function notAfter(): int
        {
        }

        /**
         * Whether it holds at `now`, or at this moment where it is left out.
         *
         * @throws TypeError where `now` is no date
         */
        public function holdsAt(?DateTimeInterface $now = null): bool
        {
        }

        public function key(): PublicKey
        {
        }

        /** @return list<Extension> in the order it carries them */
        public function extensions(): array
        {
        }

        /** Its extension of the type `oid`, in dotted decimal. */
        public function extension(string $oid): ?Extension
        {
        }

        public function basicConstraints(): ?BasicConstraints
        {
        }

        /** Whether its key may sign certificates, by its key usage where it has one. */
        public function maySignCertificates(): bool
        {
        }

        /** Whether its key may sign revocation lists, by its key usage where it has one. */
        public function maySignLists(): bool
        {
        }

        /**
         * Where its issuer publishes its whole revocation list, for the caller to fetch.
         *
         * @return list<string> the URIs, in the order it names them
         */
        public function revocationPoints(): array
        {
        }

        /** @return list<string>|null the purposes its extended key usage names, in dotted decimal */
        public function purposes(): ?array
        {
        }

        /**
         * The names it is made out to beside its subject, each by its kind, in the order it writes
         * them. One that is not written as its kind is refuses them all.
         *
         * @return list<AlternativeName>
         *
         * @throws X509Error of `unreadable_name`, `malformed` or `too_large`
         */
        public function alternativeNames(): array
        {
        }

        /**
         * What names it lets the certificates below it bear, or null where it constrains none.
         *
         * @throws X509Error of `unreadable_constraints`
         */
        public function nameConstraints(): ?NameConstraints
        {
        }

        /**
         * The algorithm it is signed under with its issuer's `key`, or null where that is not one a
         * chain is checked under or does not fit the key.
         */
        public function signedWith(PublicKey $key): ?Algorithm
        {
        }

        /** Whether every extension it marks critical is one understood here. */
        public function understood(): bool
        {
        }

        /**
         * What a dump shows of it: its subject's and its issuer's attributes, each `[type, text]`, and
         * its dates.
         *
         * @return array{subject: list<array{string, ?string}>, issuer: list<array{string, ?string}>,
         *     not_before: int, not_after: int}
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * A name, an issuer's or a subject's: the bytes it is written as, which one name is matched to
     * another by, and the attributes it holds.
     */
    final class Name
    {
        private function __construct()
        {
        }

        public function der(): string
        {
        }

        /** @return list<Attribute> in the order it holds them */
        public function attributes(): array
        {
        }

        /** The text of its first attribute of the type `oid`, in dotted decimal, where it is text. */
        public function text(string $oid): ?string
        {
        }

        public function isEmpty(): bool
        {
        }

        /**
         * What a dump shows of it: its attributes, each `[type, text]`.
         *
         * @return array{attributes: list<array{string, ?string}>}
         */
        public function __debugInfo(): array
        {
        }
    }

    /** One attribute of a name: its type and its value. */
    final class Attribute
    {
        private function __construct()
        {
        }

        /** Its type, in dotted decimal. */
        public function oid(): string
        {
        }

        /** The tag its value is written under. */
        public function tag(): Tag
        {
        }

        /** The content of its value. */
        public function value(): string
        {
        }

        /** Its value as text, where it is a UTF8String, a PrintableString or an IA5String of UTF-8. */
        public function text(): ?string
        {
        }
    }

    /** One extension of a certificate: its type, whether it is critical, and the bytes of its value. */
    final class Extension
    {
        private function __construct()
        {
        }

        /** Its type, in dotted decimal. */
        public function oid(): string
        {
        }

        public function critical(): bool
        {
        }

        /** The content of its value's OCTET STRING. */
        public function value(): string
        {
        }
    }

    /** What a certificate's basic constraints say. */
    final class BasicConstraints
    {
        private function __construct()
        {
        }

        /** Whether the certificate is an authority's. */
        public function authority(): bool
        {
        }

        /** The most authorities it may sign below it, or null where it writes no bound. */
        public function longestPath(): ?int
        {
        }
    }

    /** The kinds of name a certificate is made out to: the nine of RFC 5280's `GeneralName`. */
    enum NameKind: string
    {
        /** A mailbox. */
        case Email = 'email';

        /** A host's name in DNS, as it is written. */
        case Dns = 'dns';

        case Uri = 'uri';

        /** An address of IPv4 or IPv6. */
        case Address = 'address';

        /** A name of attributes, as a subject is. */
        case Directory = 'directory';

        /** An object identifier. */
        case Registered = 'registered';

        /** A name of a type of its own. */
        case Other = 'other';

        /** An X.400 address. */
        case X400 = 'x400';

        /** A party of an EDI exchange. */
        case EdiParty = 'edi_party';
    }

    /**
     * A name a certificate is made out to: its kind, and what a name of that kind holds. A wildcard
     * and whatever else is no host's name are the caller's to judge.
     */
    final class AlternativeName
    {
        private function __construct()
        {
        }

        public function kind(): NameKind
        {
        }

        /** The text of a mailbox, a host's name, a URI or an object identifier in dotted decimal. */
        public function text(): ?string
        {
        }

        /**
         * The 4 or 16 bytes of an address, as `inet_ntop()` reads them; the DER of the value of a
         * name of another type; or the content of an X.400 address or an EDI party.
         */
        public function octets(): ?string
        {
        }

        /** The name of attributes it is. */
        public function name(): ?Name
        {
        }

        /** The type of a name of a type of its own, in dotted decimal. */
        public function oid(): ?string
        {
        }

        /**
         * What a dump shows of it: its kind and its text.
         *
         * @return array{kind: string, text: ?string}
         */
        public function __debugInfo(): array
        {
        }
    }

    /** What names an authority lets the certificates below it bear (RFC 5280, section 4.2.1.10). */
    final class NameConstraints
    {
        private function __construct()
        {
        }

        /**
         * Checks that `certificate` bears only names these let it: its subject, the mail addresses
         * in that, and its alternative names. A {@see Check} asks the same of a whole chain.
         *
         * @throws ChainError of `outside_constraints` or `uncompared_name`
         */
        public function permits(Certificate $certificate): void
        {
        }
    }

    /**
     * The certificates one authority takes back (RFC 5280, section 5), read in DER's one spelling
     * within bounds. It is made by {@see RevocationList::read()} alone, and says nothing until a
     * {@see Check} finds its signature its issuer's.
     */
    final class RevocationList
    {
        /** The most bytes a revocation list is read from. */
        public const int MOST_LIST_BYTES = 1048576;

        private function __construct()
        {
        }

        /**
         * The list `der` is, alone.
         *
         * @throws X509Error of `unreadable_list`
         */
        public static function read(#[SensitiveParameter] string $der): self
        {
        }

        /** The name of the authority that wrote it. */
        public function issuer(): Name
        {
        }

        /** The second it was written at, in seconds since the Unix epoch. */
        public function thisUpdate(): int
        {
        }

        /** The second the next one is written by, the last one it answers at. */
        public function nextUpdate(): int
        {
        }

        /**
         * Whether it answers at `now`, or at this moment where it is left out.
         *
         * @throws TypeError where `now` is no date
         */
        public function holdsAt(?DateTimeInterface $now = null): bool
        {
        }

        /**
         * Whether it holds nothing that changes what it says and is not read
         * here: one that does answers for nothing.
         */
        public function understood(): bool
        {
        }

        /** How many certificates it takes back. */
        public function count(): int
        {
        }

        /** Whether it names the serial number of `certificate`, whoever issued that. */
        public function names(Certificate $certificate): bool
        {
        }

        /**
         * What a dump shows of it: when it is good and how many certificates it takes back.
         *
         * @return array{this_update: int, next_update: int, revoked: int}
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * How a chain is checked: to which roots, at what moment, under which algorithms, whether the
     * key's own certificate and the root are held to their dates, and against which revocation
     * lists. The roots are trust anchors the caller chose, held to their dates unless the caller
     * sets them aside. A chain's signatures are checked with aws-lc, as a native process checks them.
     */
    final class Check
    {
        /**
         * A check to `roots` at `now`, or at this moment where it is left out, under
         * {@see Check::accepted()}, with every certificate held to its dates, the root that ends the
         * chain too.
         *
         * @param list<Certificate> $roots
         *
         * @throws TypeError where a root is no Certificate or `now` is no date
         */
        public function __construct(array $roots, ?DateTimeInterface $now = null)
        {
        }

        /**
         * The algorithms a chain is checked under unless it says otherwise: every one a certificate
         * is signed under, but RSA over SHA-1.
         *
         * @return list<Algorithm>
         */
        public static function accepted(): array
        {
        }

        /**
         * The same check under `accepted` alone: RSA over SHA-1 among them, for a chain an old
         * authenticator carries.
         *
         * @param list<Algorithm> $accepted
         *
         * @throws TypeError where one of them is no Algorithm
         */
        public function accepting(array $accepted): self
        {
        }

        /** The same check, with the dates of the key's own certificate set aside. */
        public function ignoringTheKeysDates(): self
        {
        }

        /** The same check, with the dates of the roots set aside, for a caller that holds them to its own. */
        public function ignoringTheRootsDates(): self
        {
        }

        /**
         * The same check, with the end of each certificate of the chain set aside, and the start of
         * none, for an issuer that says its certificates hold past theirs.
         */
        public function ignoringExpiry(): self
        {
        }

        /**
         * The same check, with each certificate of the chain but the root held to its issuer's list
         * among `lists`: one a list names is `revoked`, and one no list answers for is
         * `revocation_unknown`.
         *
         * @param list<RevocationList> $lists
         *
         * @throws TypeError where one of them is no RevocationList
         */
        public function against(array $lists): self
        {
        }

        /**
         * Checks that `chain`, the key's own certificate first, vouches for its key.
         *
         * @param list<Certificate> $chain
         *
         * @throws ChainError of the first rule it breaks
         * @throws TypeError where one of them is no Certificate
         */
        public function verify(array $chain): void
        {
        }
    }

    /** A purpose a certificate's key is for, which its extended key usage names. */
    enum Purpose: string
    {
        /** A server that presents it: `id-kp-serverAuth`. */
        case Server = 'server';

        /** A client that presents it: `id-kp-clientAuth`. */
        case Client = 'client';
    }

    /** Why a certificate is not read, by the name each has in every language. */
    enum X509Reason: string
    {
        /** It is longer than is read, or carries more extensions or attributes of a name. */
        case TooLarge = 'too_large';

        /** It is not one certificate in DER with nothing after it. */
        case Malformed = 'malformed';

        /** Its key is not one {@see PublicKey} reads. */
        case UnreadableKey = 'unreadable_key';

        /** Read strictly, its serial number is negative. */
        case NegativeSerial = 'negative_serial';

        /** Read strictly, it names ECDSA with a NULL parameter. */
        case NullParameters = 'null_parameters';

        /** Asked for its alternative names, one is not written as its kind is. */
        case UnreadableName = 'unreadable_name';

        /** Asked for its name constraints, they are not written as RFC 5280 writes them. */
        case UnreadableConstraints = 'unreadable_constraints';

        /** The bytes are not one certificate revocation list read here. */
        case UnreadableList = 'unreadable_list';
    }

    /**
     * A certificate that is not read: why. Only the extension makes one. Where the extension carries
     * `problem`, it explains itself as the problem its caller sees.
     */
    final class X509Error extends InvalidArgumentException implements Explain, Refusal
    {
        /** Why the certificate is not read. */
        public readonly X509Reason $reason;

        private function __construct()
        {
        }

        public function reason(): X509Reason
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

    /** Why a chain does not vouch for its key, in the order the rules are asked. */
    enum ChainReason: string
    {
        /** It holds no certificate. PHP reserves `Empty`, so the case is named for what it says. */
        case NoCertificate = 'empty';

        /** It holds more than {@see Certificate::MOST_CHAIN} certificates. */
        case TooLong = 'too_long';

        /** A certificate marks critical an extension that is not understood. */
        case CriticalExtension = 'critical_extension';

        /** A certificate does not hold at the moment of checking. */
        case OutOfDate = 'out_of_date';

        /** A certificate is not issued under the name of the next one. */
        case Unlinked = 'unlinked';

        /** A certificate that signed another is not an authority, or may not sign certificates. */
        case NotAnAuthority = 'not_an_authority';

        /** An authority signed below more authorities than its path allows. */
        case PathTooLong = 'path_too_long';

        /** A certificate is signed under an algorithm that is not accepted or does not fit. */
        case UnacceptedAlgorithm = 'unaccepted_algorithm';

        /** A certificate is signed under an algorithm that is not checked here. */
        case UnsupportedAlgorithm = 'unsupported_algorithm';

        /** A certificate's signature is not its issuer's. */
        case Unsigned = 'unsigned';

        /** The last certificate is signed by none of the roots. */
        case NoRoot = 'no_root';

        /** The root that signed the last certificate does not hold at the moment of checking. */
        case RootOutOfDate = 'root_out_of_date';

        /** The name constraints of an authority cannot be read. */
        case UnreadableConstraints = 'unreadable_constraints';

        /** A certificate bears a name that cannot be held to its authority's name constraints. */
        case UncomparedName = 'uncompared_name';

        /** A certificate bears a name its authority may not vouch for. */
        case OutsideConstraints = 'outside_constraints';

        /** A certificate is one its issuer's revocation list takes back. */
        case Revoked = 'revoked';

        /** No revocation list handed over answers for a certificate. */
        case RevocationUnknown = 'revocation_unknown';
    }

    /**
     * A chain that does not vouch for its key: why, by the first rule it breaks. Only the extension
     * makes one. Where the extension carries `problem`, it explains itself as the problem its caller
     * sees.
     */
    final class ChainError extends RuntimeException implements Explain, Refusal
    {
        /** Why the chain does not vouch for its key. */
        public readonly ChainReason $reason;

        private function __construct()
        {
        }

        public function reason(): ChainReason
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
