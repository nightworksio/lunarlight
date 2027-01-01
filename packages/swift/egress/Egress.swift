import CLunarlight
import Lunarlight
import LunarlightSecret

/// A connection the policy does not let be made.
///
/// It is shown by its message, as what a resolver threw may quote more than is
/// to be logged.
public struct EgressRefusal: Refusal, Redacting {
    /// Why, by the name every language shares.
    public let kind: String
    public let message: String
    /// What the resolver threw, where a name could not be looked up.
    public let cause: (any Error)?
    /// The secret that may not go where the connection leads, where it is
    /// refused as `misdirected`.
    public let misdirected: Misdirected?
    public let said: JSON?

    init(
        kind: String, message: String, cause: (any Error)? = nil, misdirected: Misdirected? = nil,
        said: JSON? = nil
    ) {
        self.kind = kind
        self.message = message
        self.cause = cause
        self.misdirected = misdirected
        self.said = said
    }
}

/// Where a connection may be made, and by what.
public struct EgressPolicy: Sendable, Hashable {
    /// Where a connection may lead.
    public enum Outward: String, Sendable, CaseIterable {
        /// Nowhere internal: a host that stands for any internal address is
        /// refused. The one for a place anybody else may choose.
        case only
        /// Judged by what the host is written as alone, for a client that
        /// looks names up itself: a name that leads inward is not caught.
        case namesUnchecked = "names_unchecked"
        /// Inward too, for a program that calls its own services. A place
        /// anybody else may choose must not be judged by it.
        case internalAllowed = "internal_allowed"
    }

    /// Whether a special-use name, such as `printer.local`, is looked up.
    public enum SpecialUse: String, Sendable, CaseIterable {
        /// It is refused as it is written, before anyone is asked.
        case refused
        /// It is looked up as any other name is, and judged by what it
        /// stands for.
        case lookedUp = "looked_up"
    }

    /// The hosts a connection may lead to. It is no list that may be `nil`,
    /// as one a configuration has lost would then let it lead anywhere.
    public enum Hosts: Sendable, Hashable, ExpressibleByArrayLiteral {
        case any
        /// These and no other: none, where there are none.
        case only([String])

        public init(arrayLiteral hosts: String...) { self = .only(hosts) }
    }

    public var outward: Outward
    public var hosts: Hosts
    public var specialUse: SpecialUse
    /// The hosts of one label, such as `db`, a connection may lead to
    /// wherever they are: each other one is refused unasked.
    public var oneLabel: [String]
    /// This host's own addresses, which no connection leads back to.
    public var own: [String]

    public init(
        outward: Outward = .only, hosts: Hosts = .any, specialUse: SpecialUse = .refused,
        oneLabel: [String] = [], own: [String] = []
    ) {
        self.outward = outward
        self.hosts = hosts
        self.specialUse = specialUse
        self.oneLabel = oneLabel
        self.own = own
    }

    fileprivate var written: JSON {
        var members: [JSON.Member] = [
            JSON.Member("outward", .text(outward.rawValue)), JSON.Member("special_use", .text(specialUse.rawValue)),
            JSON.Member("one_label", .texts(oneLabel)), JSON.Member("own", .texts(own)),
        ]
        if case .only(let hosts) = hosts { members.append(JSON.Member("hosts", .texts(hosts))) }
        return .object(members)
    }
}

/// Answers every address a host stands for, none where it stands for
/// nothing. What it throws refuses the connection as `unresolved`.
public typealias Resolver = @Sendable (_ host: String) async throws -> [String]

/// A judge of where a connection may be made.
///
/// A connection it passes is made to the addresses it names and to nothing
/// else: a client that looks the name up again may be told another.
public struct Egress: Sendable {
    /// A connection to be made. It is shown by its host and its port.
    public struct Dial: Sendable, Equatable, Redacting {
        public var host: String
        public var port: UInt16
        public var isTLS: Bool
        /// The addresses the connection is held to already, if it is.
        public var held: [String]?
        /// The secrets its protocol writes once it is open, such as a
        /// password: a connection that would take one where it is not bound to
        /// is refused.
        public var writes: [Secret]
        /// Whether a connection that opens plain writes them in the clear. One
        /// that does not writes them once it is secured, as with `STARTTLS`.
        public var allowsCleartext: Bool

        public init(
            host: String, port: UInt16, isTLS: Bool, held: [String]? = nil, writes: [Secret] = [],
            allowsCleartext: Bool = false
        ) {
            self.host = host
            self.port = port
            self.isTLS = isTLS
            self.held = held
            self.writes = writes
            self.allowsCleartext = allowsCleartext
        }

        public var description: String { "Dial(\(host):\(port))" }
    }

    /// A WebSocket's handshake to be sent.
    public struct Handshake: Sendable, Redacting {
        /// The URL, which may carry a credential, such as a `?token=`.
        public var url: SecretText
        public var headers: [SecretHeader]
        /// Whether it may be made in the clear.
        public var allowsCleartext: Bool
        /// The addresses the connection is held to already, if it is.
        public var held: [String]?

        public init(
            url: SecretText, headers: [SecretHeader] = [], allowsCleartext: Bool = false, held: [String]? = nil
        ) {
            self.url = url
            self.headers = headers
            self.allowsCleartext = allowsCleartext
            self.held = held
        }

        /// The URL, without the places it can carry a credential in, its query
        /// among them.
        public var description: String { "Handshake(\(url.withoutCredentials()))" }
    }

    /// A connection that may be made to a host.
    public struct PassedDial: Sendable, Hashable {
        /// The host as the connection is made to it, so every client reads
        /// the same one.
        public let host: String
        /// The addresses it may be made to, `nil` where the policy holds it
        /// to none.
        public let addresses: [String]?
    }

    /// A handshake that may be sent.
    public struct PassedHandshake: Sendable, Redacting {
        /// The URL as the handshake is sent to it, with each secret the one
        /// handed over had.
        public let url: SecretText
        /// The addresses it may be made to, `nil` where the policy holds it
        /// to none.
        public let addresses: [String]?

        /// The URL, without the places it can carry a credential in, its query
        /// among them.
        public var description: String { "PassedHandshake(\(url.withoutCredentials()))" }
    }

    private let handle: Handle

    /// The judge of `policy`.
    ///
    /// - Throws: ``EngineError`` of kind `request` for an address of its own
    ///   that is none.
    public init(_ policy: EgressPolicy = EgressPolicy()) throws {
        let given = policy.written.bytes
        self.handle = try engine.made(freedBy: lunarlight_egress_free) { frame in
            lunarlight_egress_new(given, given.count, &frame.handle, &frame.failure)
        }
    }

    /// The ranges a policy refuses as internal, each in CIDR notation, in the
    /// order of their addresses, for a firewall's rules or a list you show.
    /// An address is judged by ``dialing(_:resolve:)`` and not by this list,
    /// as an IPv6 address that carries an IPv4 one is judged by that one.
    public static func internalRanges() throws -> [String] {
        let read = try engine.json { frame in lunarlight_egress_ranges(&frame.buffer, &frame.failure) }
        return try read.needed(\.asTexts)
    }

    /// `dial`, as the policy lets it be made, with every name it looks up
    /// answered by `resolve`.
    ///
    /// - Throws: ``EgressRefusal`` where the policy does not let it, or where
    ///   it would take a secret it writes where that is not bound to.
    public func dialing(_ dial: Dial, resolve: Resolver) async throws -> PassedDial {
        try PassedDial(read: try await judged(resolve) { try judging(dial) })
    }

    /// What judging `dial` comes to first.
    func judging(_ dial: Dial) throws -> Step {
        var members: [JSON.Member] = [
            JSON.Member("host", .text(dial.host)), JSON.Member("port", .whole(dial.port)),
            JSON.Member("tls", .bool(dial.isTLS)), JSON.Member("cleartext", .bool(dial.allowsCleartext)),
        ]
        if let held = dial.held { members.append(JSON.Member("held", .texts(held))) }
        let given = JSON.object(members).bytes
        let credentials = dial.writes.credentials
        return try engine.step(handle) { frame in
            let listed = try frame.lend(credentials)
            return lunarlight_egress_dialing(
                frame.lend(handle), given, given.count, listed.start, listed.count, &frame.buffer,
                &frame.task, &frame.failure)
        }
    }

    /// `handshake`, as the policy lets it be sent, with every name it looks
    /// up answered by `resolve`.
    ///
    /// - Throws: ``EgressRefusal`` where the policy does not let it, or where
    ///   it would take a secret it carries where that is not bound to.
    public func opening(_ handshake: Handshake, resolve: Resolver) async throws -> PassedHandshake {
        var secrets: [Secret] = []
        let headers = handshake.headers.map { $0.written(into: &secrets) }
        let url = handshake.url.pieces(into: &secrets)
        var members: [JSON.Member] = [
            JSON.Member("url", url), JSON.Member("headers", .list(headers)),
            JSON.Member("cleartext", .bool(handshake.allowsCleartext)),
        ]
        if let held = handshake.held { members.append(JSON.Member("held", .texts(held))) }
        let given = JSON.object(members).bytes
        let credentials = secrets.credentials
        let read = try await judged(resolve) {
            try engine.step(handle) { frame in
                let listed = try frame.lend(credentials)
                return lunarlight_egress_opening(
                    frame.lend(handle), given, given.count, listed.start, listed.count, &frame.buffer,
                    &frame.task, &frame.failure)
            }
        }
        return try PassedHandshake(read: read, secrets)
    }

    /// The URL the engine wrote, plain or in pieces, each secret by its place
    /// among `secrets`.
    fileprivate static func url(_ read: JSON, _ secrets: [Secret]) throws -> SecretText {
        if let plain = read.asText { return SecretText(plain) }
        return SecretText(
            try read.needed(\.items).map { piece -> SecretText.Segment in
                if let plain = piece["plain"]?.asText { return .plain(plain) }
                guard let place = piece["secret"]?.asInt, secrets.indices.contains(place) else {
                    throw EngineError.broken("the engine answered a URL with a secret it was not handed")
                }
                return .secret(secrets[place])
            })
    }

    /// What `start` comes to, with each name it asks about answered by
    /// `resolve`.
    private func judged(_ resolve: Resolver, _ start: () throws -> Step) async throws -> JSON {
        var failed: (any Error)?
        do {
            return try await start().answered { question in
                guard question["port"]?.asText == "resolver", question["call"]?.asText == "addresses",
                    let host = question["host"]?.asText
                else { throw EngineError.broken("the engine asked the resolver what it does not answer") }
                do {
                    return ["ok": .texts(try await resolve(host))]
                } catch is CancellationError {
                    throw CancellationError()
                } catch {
                    failed = error
                    return ["error": "unresolved"]
                }
            }
        } catch let said as EngineError where !said.isEveryones {
            throw EgressRefusal(
                kind: said.kind, message: said.message, cause: failed, misdirected: try Misdirected(said),
                said: said.said)
        }
    }
}

// Only null is a connection the policy holds to no address: a client that is
// told so dials whatever it finds.

extension Egress.PassedDial {
    /// The dial the engine passed.
    init(read: JSON) throws {
        self.init(host: try read.needed("host", \.asText), addresses: try read.nullable("addresses", \.asTexts))
    }
}

extension Egress.PassedHandshake {
    /// The handshake the engine passed, which was handed `secrets`.
    init(read: JSON, _ secrets: [Secret]) throws {
        self.init(
            url: try Egress.url(try read.member("url"), secrets),
            addresses: try read.nullable("addresses", \.asTexts))
    }
}
