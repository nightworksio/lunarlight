import CLunarlight
import Lunarlight

// A key is read under a name a configuration gives, and sent to a URL the
// same configuration gives. A change that keeps the name and writes another
// URL sends the real key to whoever answers there. So the code that reads a
// secret says where it may go, and the secret carries that with it.
//
// A host is matched exactly, without wildcards. The engine reads each, since
// an A-label is read with IDNA's tables, so every language takes and refuses
// the same entries.

/// An entry of the hosts a secret is bound to that is no host on its own.
/// Neither it nor its message says the entry, which may be a URL that
/// carries a credential.
public struct HostRefusal: Refusal, Equatable {
    /// What is wrong with an entry.
    public enum Reason: String, Sendable, CaseIterable {
        /// It is empty, or only the root's dot.
        case empty
        /// It is longer than a name is.
        case tooLong = "too_long"
        /// It has a label that is empty.
        case emptyLabel = "empty_label"
        /// It has a label longer than a label is.
        case labelTooLong = "label_too_long"
        /// It holds a character no host name does, such as a `:` or a `*`.
        case character
        /// It has a label that begins or ends with a hyphen.
        case hyphen
        /// It is bracketed or ends in a number, as an address does, and is
        /// not written as one is.
        case address
        /// It has an A-label that writes no name a client reaches.
        case unreached
    }

    public let kind: String
    public let message: String
    /// Where the entry stands in the list, the first being 1.
    public let place: Int
    /// What is wrong with it.
    public let reason: Reason
    /// The byte of the entry the fault is at.
    public let offset: Int
    public let said: JSON?

    /// The refusal `error` is, `nil` where it is another failure.
    init?(_ error: any Error) {
        guard let said = error as? EngineError, said.kind == "not_a_host",
            let reason = said.detail["reason"]?.asText.flatMap(Reason.init(rawValue:)),
            let place = said.detail["place"]?.asInt, let offset = said.detail["at"]?.asInt
        else { return nil }
        self.kind = said.kind
        self.message = said.message
        self.place = place
        self.reason = reason
        self.offset = offset
        self.said = said.said
    }
}

/// The only hosts a secret may be sent to, and whether it may go to them
/// over plain `http`. One of no hosts lets it go nowhere: a list that came
/// out empty is a mistake, and is not read as no list.
public struct Bound: Sendable, Hashable, CustomStringConvertible {
    /// Every host, in the form it is matched in: the names, then the
    /// addresses, an IPv6 address in brackets.
    public let hosts: [String]

    /// Whether the secret may go over plain `http`.
    public let takesPlain: Bool

    /// The engine's function that binds a secret so, which the core does not
    /// name (``Credential/Binding``).
    private let binds: Binds

    private init(_ hosts: [String], _ takesPlain: Bool, _ binds: @escaping Binds) {
        self.hosts = hosts
        self.takesPlain = takesPlain
        self.binds = binds
    }

    /// The hosts `hosts`, each a host name or an address, over `https`.
    ///
    /// - Throws: ``HostRefusal`` for an entry that is no host on its own: one
    ///   that is empty, or carries a scheme, a port, a path, a user or a `*`.
    public init(_ hosts: [String]) throws {
        let written = JSON.texts(hosts).bytes
        let read: JSON
        do {
            read = try engine.json { frame in
                lunarlight_secret_hosts(written, written.count, &frame.buffer, &frame.failure)
            }
        } catch {
            if let refusal = HostRefusal(error) { throw refusal }
            throw error
        }
        guard let listed = read.asTexts else {
            throw EngineError.broken("the engine answered hosts that are no texts")
        }
        self.init(listed, false, lunarlight_secret_bound_to)
    }

    /// The same hosts, over plain `http` as well: for a service on a network
    /// that is trusted, or a stand-in on this machine in a test.
    public func overPlain() -> Bound { Bound(hosts, true, binds) }

    /// What both let through: a binding is narrowed and never widened.
    public func narrowed(to other: Bound) -> Bound {
        Bound(hosts.filter { other.hosts.contains($0) }, takesPlain && other.takesPlain, binds)
    }

    /// How a secret bound so crosses into the engine.
    package var binding: Credential.Binding { Credential.Binding(hosts: hosts, takesPlain: takesPlain, by: binds) }

    public static func == (one: Bound, other: Bound) -> Bool {
        one.hosts == other.hosts && one.takesPlain == other.takesPlain
    }

    public func hash(into hasher: inout Hasher) {
        hasher.combine(hosts)
        hasher.combine(takesPlain)
    }

    /// Whether a secret bound so may be sent to `host`, as
    /// ``Secret/check(host:secure:)`` holds one. Where the engine cannot be
    /// asked it may not.
    public func admits(host: String?, secure: Bool) -> Bool {
        (try? CarriedSecret(name: nil, bound: self).check(host: host, secure: secure)) != nil
    }

    /// The hosts, which are no secret.
    public var description: String {
        let said = hosts.isEmpty ? "bound to no host" : "bound to \(hosts.joined(separator: ", "))"
        return takesPlain ? "\(said), over plain http too" : said
    }
}

/// A request that would send a bound secret to a host it is not bound to, or
/// in the clear, and so is not sent. It holds no value.
public struct Misdirected: Refusal, Equatable {
    /// Why the secret is not sent.
    public enum Reason: String, Sendable, CaseIterable {
        /// The URL has no host that every reader of it finds.
        case hostless
        /// The host is not one the secret is bound to.
        case unlisted
        /// The host is one it is bound to, reached over plain `http`.
        case plain
    }

    public let reason: Reason
    /// The name of the secret, where it has one.
    public let secret: String?
    /// The host, in the form it is matched in, where it can be read.
    public let host: String?

    public var kind: String { reason.rawValue }

    /// The refusal in the words of the crate's catalog, with the name of the
    /// secret where it has one.
    public var message: String {
        let said =
            switch reason {
            case .hostless: Messages.misdirectedHostless()
            case .unlisted: Messages.misdirectedUnlisted(host ?? "")
            case .plain: Messages.misdirectedPlain(host ?? "")
            }
        return secret.map { Messages.misdirectedNamed(said, $0) } ?? said
    }

    /// The refusal by the ids of the crate's catalog, as ``message`` says it:
    /// the host and the name of the secret are public, as neither is a
    /// credential.
    public var said: JSON? {
        let refused: JSON =
            switch reason {
            case .hostless: Misdirected.told("hostless", [])
            case .unlisted: Misdirected.told("unlisted", [JSON.Member("host", .text(host ?? ""))])
            case .plain: Misdirected.told("plain", [JSON.Member("host", .text(host ?? ""))])
            }
        guard let secret else { return refused }
        return Misdirected.told("named", [JSON.Member("refusal", refused), JSON.Member("name", .text(secret))])
    }

    /// The message of the catalog's group `misdirected` named `name`, given
    /// `arguments`.
    private static func told(_ name: String, _ arguments: [JSON.Member]) -> JSON {
        .object([JSON.Member("id", .text("secret.misdirected.\(name)")), JSON.Member("arguments", .object(arguments))])
    }
}

/// A bound secret by its name and its hosts alone, which something carries
/// in bytes of its own. It holds no value.
public struct CarriedSecret: Sendable, Hashable, CustomStringConvertible {
    /// The name of the secret, where it has one.
    public let name: String?
    /// The hosts it may be sent to.
    public let bound: Bound

    /// Holds the secret to its hosts, as ``Secret/check(host:secure:)``
    /// does. The host is read first, so a request over plain `http` to a
    /// host that is not listed is refused for the host.
    public func check(host: String?, secure: Bool) throws {
        guard let read = try CarriedSecret.read(host ?? "") else {
            throw Misdirected(reason: .hostless, secret: name, host: nil)
        }
        guard bound.hosts.contains(read) else {
            throw Misdirected(reason: .unlisted, secret: name, host: read)
        }
        guard secure || bound.takesPlain else {
            throw Misdirected(reason: .plain, secret: name, host: read)
        }
    }

    /// The host `text` names in the form it is matched in, `nil` where it
    /// names none.
    private static func read(_ text: String) throws -> String? {
        let given = Array(text.utf8)
        return try engine.optional { frame in
            lunarlight_secret_host(given, given.count, &frame.buffer, &frame.failure)
        }
    }

    public var description: String { "\(name.map(Secret.redaction(of:)) ?? Secret.redacted) \(bound)" }
}

// What the engine says of a secret. Whether it is bound, and to what, is read
// strictly: one whose binding is lost would go anywhere.

extension Bound {
    /// The hosts the engine wrote, each in the form it is matched in.
    package init(read: JSON) throws {
        self.init(
            try read.needed("hosts", \.asTexts), try read.needed("plain", \.asBool), lunarlight_secret_bound_to)
    }
}

extension Misdirected {
    /// The refusal `error` is, `nil` where it is another failure.
    package init?(_ error: EngineError) throws {
        guard error.kind == Misdirected.refused else { return nil }
        self.init(
            reason: try error.detail.needed("reason") { $0.asOne(of: Reason.self) },
            secret: try error.detail.nullable("secret", \.asText), host: try error.detail.nullable("host", \.asText))
    }

    /// The kind the engine refuses a connection by that would take a bound
    /// secret elsewhere.
    private static let refused = "misdirected"
}

extension Secret {
    /// The secret the engine handed over as `held`, with its name and bound to
    /// the hosts it was.
    package init(handedOver held: Handle) throws {
        let made = Secret(
            try engine.text(of: held, lunarlight_secret_expose),
            named: try engine.optional(of: held, lunarlight_secret_name))
        guard let written = try engine.optional(of: held, lunarlight_secret_bound) else {
            self = made
            return
        }
        guard let read = try? JSON(reading: Array(written.utf8)) else {
            throw EngineError.broken("the engine answered hosts that are not the JSON it writes")
        }
        self = made.bound(to: try Bound(read: read))
    }
}

extension Secret {
    /// The value of each secret of the list the library handed over as
    /// `held`, in its order: a credential the engine makes, such as what a
    /// redactor takes out of a text or a value's spellings, crosses as a
    /// handle, never as JSON, and is exposed here alone.
    package static func values(handedOver held: Handle) throws -> [String] {
        let count = try engine.count(of: held, lunarlight_secret_list_len)
        return try (0..<count).map { place in
            let one = try engine.made(held, freedBy: lunarlight_secret_free) { frame in
                lunarlight_secret_list_secret(frame.lend(held), place, &frame.handle, &frame.failure)
            }
            return try engine.text(of: one, lunarlight_secret_expose)
        }
    }
}
