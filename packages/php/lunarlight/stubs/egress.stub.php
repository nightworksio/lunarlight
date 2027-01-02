<?php

// The classes ext-lunarlight registers for `egress`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\Egress\`. A plain value is a `readonly` property, which the
// extension serves by a getter. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Egress {
    use InvalidArgumentException;
    use Lunarlight\Ip\Address;
    use Lunarlight\Ip\Range;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use Lunarlight\Secret\Misdirected;
    use Lunarlight\Secret\Secret;
    use Lunarlight\Secret\SecretText;
    use Lunarlight\Socket\Dial;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /** Where a connection may lead. */
    enum Outward: string
    {
        /**
         * Out on the internet only: a host that stands for any internal address is refused. Each
         * name is looked up once, and the connection is held to the addresses that were judged.
         */
        case Only = 'only';

        /**
         * Out on the internet as far as the URL itself says: a name that leads inward is not caught.
         * For a host that looks names up itself, which this one does not.
         */
        case NamesUnchecked = 'names_unchecked';

        /**
         * Anywhere, the network this process is on included. A URL anybody else may choose must not
         * be opened under it.
         */
        case InternalAllowed = 'internal_allowed';
    }

    /** Why a host is not one to reach. */
    enum InwardKind: string
    {
        /** What names it names no host, or one with an empty label. */
        case Nameless = 'nameless';

        /** What names it names a user, whose credential belongs in a header. */
        case Addressed = 'addressed';

        /** Its name could not be looked up, which may pass. */
        case Unresolved = 'unresolved';

        /** Its name stands for no address, or for none it is held to. */
        case Nowhere = 'nowhere';

        /** It stands for an address that is not out on the internet. */
        case Internal = 'internal';

        /** It is a special-use name, which leads nowhere on the internet. */
        case SpecialUse = 'special_use';

        /** It is a name of one label the policy does not name. */
        case OneLabel = 'one_label';

        /** It is not one the policy lists. */
        case Unlisted = 'unlisted';

        /** A secret would be sent there in the clear. */
        case Cleartext = 'cleartext';

        /** It stands for one of this host's own addresses. */
        case Own = 'own';

        /** A secret that would be sent there is bound to other hosts, or may not go in the clear. */
        case Misdirected = 'misdirected';
    }

    /** What is wrong with a proxy's URL. */
    enum ProxyFault: string
    {
        /** The URL cannot be read. */
        case Unreadable = 'unreadable';

        /** The URL is not an `http` or an `https` one. */
        case Scheme = 'scheme';

        /**
         * The URL carries a user and is an `http` one, so who asks would be sent in the clear, and
         * the policy does not send it so.
         */
        case InTheClear = 'in_the_clear';

        /** The user or the password cannot be written as HTTP Basic. */
        case User = 'user';
    }

    /**
     * An entry of a list of hosts that is not a host: where it stands, what is wrong with it and the
     * byte it is at, and never what it says, which may be a whole URL with a credential in it. Only
     * the extension makes one.
     */
    final class NotAHost extends InvalidArgumentException implements Explain, Refusal
    {
        /** Where the entry stands in the list, the first being 1. */
        public readonly int $place;

        /** The byte of the entry the fault is at, the first being 0. */
        public readonly int $at;

        /**
         * What is wrong with the entry, in `snake_case`: a host name's fault, `address`, `unreached`, or
         * `labels` where a list of hosts of one label names one with more.
         */
        public readonly string $reason;

        private function __construct()
        {
        }

        /** The kind of the refusal, `not_a_host`, the same in every language. */
        public function kind(): string
        {
        }

        /** This refusal, explained as the problem `code`. */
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

    /**
     * A list of pins that cannot be read: what is wrong and the line it is on, and never what the
     * list says, as a line that is no pin may be a key pasted there. Only the extension makes one.
     */
    final class NotAPinList extends InvalidArgumentException implements Explain, Refusal
    {
        /** What is wrong, in `snake_case`: `too_large`, `not_a_pin`, `duplicate`, `too_many` or `empty`. */
        public readonly string $reason;

        /**
         * The line of the list the fault is on, the first being 1, or `null` where the whole list is
         * refused for its length. It is not `line`, which is the exception's own.
         */
        public readonly ?int $listLine;

        private function __construct()
        {
        }

        /** The kind of the refusal: what is wrong, as `fault` says it. */
        public function kind(): string
        {
        }

        /** This refusal, explained as the problem `code`. */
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

    /**
     * A proxy's URL no connection goes through: what is wrong, and never what the URL says, which
     * may carry a password. Only the extension makes one.
     */
    final class NotAProxy extends InvalidArgumentException implements Explain, Refusal
    {
        /** What is wrong with the URL. */
        public readonly ProxyFault $reason;

        private function __construct()
        {
        }

        /** What is wrong with the URL. */
        public function reason(): ProxyFault
        {
        }

        /** The kind of the refusal, `not_a_proxy`, the same in every language; `reason` says what is wrong. */
        public function kind(): string
        {
        }

        /** This refusal, explained as the problem `code`. */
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

    /**
     * A dial the policy does not let be made: why, and never the address its host stands for. What a
     * lookup threw is the throwable before it. Only the extension makes one.
     */
    final class Inward extends RuntimeException implements Explain, Refusal
    {
        /** Why the dial is not made. */
        public readonly InwardKind $reason;

        private function __construct()
        {
        }

        /**
         * The bound secret the dial would have taken where it may not go, and the host, or `null`
         * for every other reason.
         */
        public function misdirected(): ?Misdirected
        {
        }

        /** Why the dial is not made. */
        public function reason(): InwardKind
        {
        }

        /** The kind of the refusal: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /** This refusal, explained as the problem `code`. */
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

    /**
     * A proxy as a policy reaches it: where it is, whether over TLS, and who asks, a
     * `Proxy-Authorization` value of HTTP Basic that a dump never shows. Only the extension makes
     * one.
     */
    final class ProxyAt
    {
        /** Its host, an IPv6 address without its brackets. */
        public readonly string $host;

        /** Its port: the URL's, or 443 for `https` and 80 for `http`. */
        public readonly int $port;

        /** Whether it is reached over TLS: whether its URL is an `https` one. */
        public readonly bool $secured;

        private function __construct()
        {
        }

        /** Who asks, as a `Proxy-Authorization` value of HTTP Basic, or `null` where the URL carries no user. */
        public function authorization(): ?SecretText
        {
        }

        /**
         * What a dump shows: where it is, whether over TLS, and whether who asks is told, never its
         * value.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * What every connection an application makes is held to: where it may lead, how long it may
     * take to open and to go quiet, the proxy it goes through, the authorities and pins its TLS
     * trusts, and the identity it shows. Each setting answers a new policy. A proxy's URL and an
     * identity's key are secrets, which a dump never shows.
     */
    final class Policy
    {
        /** Where a connection may lead. */
        public readonly Outward $outward;

        /**
         * How long a connection may take to open, in milliseconds: its lookup, its proxy, TLS and a
         * handshake together.
         */
        public readonly int $connect;

        /** How long a connection may go with nothing coming back, in milliseconds. */
        public readonly int $idle;

        /**
         * The certificates pinned, each as 64 lower-case hexadecimal digits of its key, or `null`
         * where the authorities are trusted.
         *
         * @var list<string>|null
         */
        public readonly ?array $pins;

        /**
         * The standard policy: the internet alone, directly, on the word of the public authorities.
         * A URL anybody else may choose is opened under it, and an internal address is refused.
         */
        public function __construct()
        {
        }

        /** The same policy, letting a connection lead where `outward` says. */
        public function outward(Outward $outward): self
        {
        }

        /**
         * The same policy, letting a connection lead to `hosts` alone, each a host name or an
         * address. It narrows where a connection may lead and never widens it.
         *
         * @param list<string> $hosts
         *
         * @throws TypeError where an entry is no text
         * @throws NotAHost where an entry is no host on its own
         */
        public function only(array $hosts): self
        {
        }

        /**
         * The same policy, letting a connection lead to the hosts of one label `hosts` names, such
         * as `db` or `localhost`, wherever they are, this machine and its network included. Every
         * other host of one label is refused before it is looked up, but where the policy allows
         * internal addresses.
         *
         * @param list<string> $hosts
         *
         * @throws TypeError where an entry is no text
         * @throws NotAHost where an entry is no host of one label
         */
        public function oneLabel(array $hosts): self
        {
        }

        /**
         * The ranges a policy that keeps connections out of internal addresses refuses, in the order
         * of their addresses, for a firewall's rules or a list an application shows. An IPv6 address
         * that carries an IPv4 one is judged by the IPv4 one, which no range says.
         *
         * @return list<Range>
         */
        public static function internalRanges(): array
        {
        }

        /**
         * The same policy, refusing a connection to any of `addresses`, this host's own.
         *
         * @param list<Address> $addresses
         *
         * @throws TypeError where an entry is no address
         */
        public function own(array $addresses): self
        {
        }

        /** The same policy, looking a special-use name up as any other name is, and judging it by where it leads. */
        public function specialUseLookedUp(): self
        {
        }

        /**
         * The same policy, letting a connection take `milliseconds` to open.
         *
         * @throws ValueError where it is not above 0
         */
        public function connect(int $milliseconds): self
        {
        }

        /**
         * The same policy, letting a connection go `milliseconds` with nothing coming back.
         *
         * @throws ValueError where it is not above 0
         */
        public function idle(int $milliseconds): self
        {
        }

        /**
         * The same policy, reaching every host through the proxy at `url`, an `http` or `https` one
         * that may carry a user and a password, reached as `proxyAt()` says.
         *
         * @throws TypeError where `url` is neither a text, a `Secret` nor a `SecretText`
         */
        public function proxy(#[SensitiveParameter] string|Secret|SecretText $url): self
        {
        }

        /** The same policy, reaching every host through the proxy the environment names, as a client reads it. */
        public function proxyFromEnvironment(): self
        {
        }

        /**
         * The same policy, telling a proxy at an `http` URL who asks, in the clear: whoever reads the
         * network on the way to the proxy reads it.
         */
        public function proxyCredentialsInTheClear(): self
        {
        }

        /**
         * The same policy, trusting the certificate authorities in `pem` beside the public ones.
         * `origin` says where they were read from, as a refusal of them names it.
         */
        public function roots(string $origin, string $pem): self
        {
        }

        /**
         * The same policy, accepting the certificates `list` pins in place of any an authority
         * signed: one pin on each line, with `#` comments.
         *
         * @throws NotAPinList where the list cannot be read
         */
        public function pins(string $list): self
        {
        }

        /** The same policy, showing the certificates `chain`, in PEM, with their key, to a service that asks. */
        public function identity(string $chain, #[SensitiveParameter] Secret $key): self
        {
        }

        /**
         * `dial`, as this policy lets it be made, for the application's own client to make: held to
         * the `addresses` its host was judged by, which the client connects to and looks nothing up
         * again. Where the policy allows internal addresses or leaves names unchecked, it is held to
         * what it was held to, or to none.
         *
         * A name is looked up once, by `lookup`, which is handed it and answers its addresses or
         * `false`; by PHP's `gethostbynamel()`, which finds IPv4 addresses alone, where none is
         * given. It waits as long as `lookup` does, whatever `connect` says.
         *
         * @param (callable(string): (list<string>|false))|null $lookup
         *
         * @throws Inward where this policy does not let it be made
         * @throws TypeError where `lookup` is no callable, or answers anything else
         */
        public function dialing(Dial $dial, ?callable $lookup = null): Dial
        {
        }

        /**
         * The proxy at `url`, as this policy reaches it: where it is, whether over TLS, and who asks.
         *
         * @throws TypeError where `url` is neither a text, a `Secret` nor a `SecretText`
         * @throws NotAProxy where this policy reaches no proxy there
         */
        public function proxyAt(#[SensitiveParameter] string|Secret|SecretText $url): ProxyAt
        {
        }

        /**
         * What a dump shows: where a connection may lead and how long it may take, the proxy with
         * its URL withheld, the hosts and addresses listed, the authorities' origin, the pins and
         * whether an identity is shown.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }
}
