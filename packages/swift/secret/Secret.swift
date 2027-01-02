import Foundation
import Lunarlight

/// A secret's value, with the name its configuration gives it where it has
/// one, when it stops being good where it is issued for a time, and the
/// hosts it may be sent to where it is bound to any.
///
/// Its description, its debug description and its mirror show the name and
/// never the value, so `print`, `dump`, a debugger's `po` and whatever holds
/// it in a property show `[REDACTED:NAME]`. It is not `Codable`. The value leaves
/// through ``expose()`` and nothing else, so every place it does is found by
/// that name.
public struct Secret: Sendable, Redacting {
    /// What is shown in place of a secret's value, in every language.
    public static let redacted = "[REDACTED]"

    /// What every redaction opens with, named or not: what a scan for a
    /// place a value was taken out looks for.
    public static let redactedPrefix = "[REDACTED"

    /// How a secret called `name` is shown, `[REDACTED:NAME]`, with the name
    /// as it is.
    public static func redaction(of name: String) -> String { "\(redactedPrefix):\(name)]" }

    /// The value of a stand-in: plain enough for every rule a credential is
    /// held to, and plainly none.
    public static let standInValue = "stand-in"

    /// What the configuration calls the secret, which is no secret.
    public let name: String?

    /// When it stops being good, where it was issued for a time.
    public private(set) var expires: Date?

    /// The hosts it may be sent to; `nil` lets it go anywhere.
    public private(set) var bound: Bound?

    /// The value, in a closure rather than a property: what walks a value's
    /// memory by its properties finds a function here.
    private let value: @Sendable () -> String

    /// The secret whose value is `value`. The name is shown wherever the
    /// value would be, so it is never a part of the secret itself.
    public init(_ value: String, named name: String? = nil) {
        self.name = name
        self.value = { value }
    }

    /// A stand-in for the secret `name`, for what writes a request it never
    /// sends, such as a dry run: shown as the real one is.
    public static func standIn(for name: String) -> Secret { Secret(standInValue, named: name) }

    /// The value, for the code that sends it and nothing else.
    public func expose() -> String { value() }

    /// `[REDACTED:NAME]`, or `[REDACTED]` where it has no name.
    public var description: String { name.map(Secret.redaction(of:)) ?? Secret.redacted }

    /// The same secret, good until `moment` and not from then on.
    public func expiring(at moment: Date) -> Secret {
        var made = self
        made.expires = moment
        return made
    }

    /// Whether it is no longer good at `now`: from the instant it expires
    /// on, that instant included.
    public func hasExpired(at now: Date) -> Bool { expires.map { now >= $0 } ?? false }

    /// Whether `presented`, such as a token that came with a request, is the
    /// value.
    ///
    /// Every byte presented is compared whatever the first difference, and
    /// no fewer or more where the lengths differ, so the time taken says
    /// nothing of the value. Whether it is still good is
    /// ``hasExpired(at:)``'s to say.
    public func matches(_ presented: some Sequence<UInt8>) -> Bool {
        // One byte more than the value has, so there is always one to
        // compare with.
        var held = Array(expose().utf8)
        held.append(0)
        defer { wipe(&held) }
        var apart = 0
        var count = 0
        for byte in presented {
            apart |= Int(byte ^ held[count % held.count])
            count += 1
        }
        return (apart | (count ^ (held.count - 1))) == 0
    }

    /// A secret whose value is `value`, made from this one: its encoding, or
    /// a signature made with it. It keeps this one's name and the hosts it is
    /// bound to, and not when it expires.
    public func derived(_ value: String) -> Secret {
        var made = Secret(value, named: name)
        made.bound = bound
        return made
    }

    /// The same secret, sent only where `bound` lets it go, and only where
    /// what it was bound to before does too: nothing widens a binding.
    public func bound(to bound: Bound) -> Secret {
        var made = self
        made.bound = self.bound.map { $0.narrowed(to: bound) } ?? bound
        return made
    }

    /// The same secret, sent only to `hosts`, each a host name or an
    /// address, over `https`: said by the code that reads the secret, so a
    /// URL changed in the configuration cannot take it elsewhere.
    ///
    /// - Throws: ``HostRefusal`` for an entry that is no host on its own.
    public func only(to hosts: String...) throws -> Secret { bound(to: try Bound(hosts)) }

    /// Holds the secret to where it is bound before it is sent to `host`,
    /// the host of a request's URL as it is written, `nil` where the URL has
    /// none, over `https` where `secure`. One bound to no hosts may go
    /// anywhere.
    ///
    /// - Throws: ``Misdirected``, or an ``EngineError`` where the engine
    ///   cannot read the host. The secret is sent in neither case.
    public func check(host: String?, secure: Bool) throws { try carried?.check(host: host, secure: secure) }

    /// Its name and its hosts without its value, where it is bound to any:
    /// what a request keeps of a secret it writes into bytes.
    public var carried: CarriedSecret? { bound.map { CarriedSecret(name: name, bound: $0) } }

    /// The secret as it crosses into the engine.
    package var credential: Credential {
        Credential(
            value: expose().utf8, name: name.map { Array($0.utf8) }, expires: expires.map(Instant.kept(until:)),
            binding: bound?.binding)
    }
}

extension Secret: Equatable {
    /// Whether both have the same name, value, expiry and hosts. The values
    /// are compared as ``matches(_:)`` compares them.
    public static func == (one: Secret, other: Secret) -> Bool {
        let same = one.matches(other.expose().utf8)
        return same && one.name == other.name && one.expires == other.expires && one.bound == other.bound
    }
}

extension [Secret] {
    /// The secrets as they cross into the engine.
    package var credentials: [Credential] { map(\.credential) }

    /// Adds `secret`, and answers how a request names it: by its place here.
    package mutating func place(_ secret: Secret) -> JSON {
        append(secret)
        return .whole(count - 1)
    }
}

/// A text that may carry secrets, such as a URL or a header's value, kept as
/// its pieces.
///
/// It is written as a string is, with each secret in its place:
///
/// ```swift
/// let url: SecretText = "https://api.example/v1?key=\(key)"
/// print(url)          // https://api.example/v1?key=[REDACTED:API_KEY]
/// send(url.expose())
/// ```
public struct SecretText: Sendable, Equatable, Redacting, ExpressibleByStringInterpolation {
    /// One piece of a text.
    public enum Segment: Sendable, Equatable, Redacting {
        case plain(String)
        case secret(Secret)

        /// The text, or the secret's redaction.
        public var description: String {
            switch self {
            case .plain(let text): return text
            case .secret(let secret): return secret.description
            }
        }
    }

    /// The pieces, in their order.
    public private(set) var segments: [Segment]

    public init(_ segments: [Segment] = []) { self.segments = segments }

    /// The text `text`, which holds no secret.
    public init(_ text: String) { self.init([.plain(text)]) }

    /// The text that is `secret`.
    public init(_ secret: Secret) { self.init([.secret(secret)]) }

    public init(stringLiteral text: String) { self.init(text) }

    public init(stringInterpolation: StringInterpolation) { self.init(stringInterpolation.segments) }

    /// What collects the pieces of a literal. It takes a text, a secret and
    /// another such text alone, so nothing else is written into one unseen.
    public struct StringInterpolation: StringInterpolationProtocol {
        fileprivate var segments: [Segment] = []

        public init(literalCapacity _: Int, interpolationCount _: Int) {
            // How long the literal is needs no room made ahead of its pieces.
        }

        public mutating func appendLiteral(_ literal: String) {
            if !literal.isEmpty { segments.append(.plain(literal)) }
        }

        public mutating func appendInterpolation(_ text: String) { segments.append(.plain(text)) }

        public mutating func appendInterpolation(_ secret: Secret) { segments.append(.secret(secret)) }

        public mutating func appendInterpolation(_ text: SecretText) { segments.append(contentsOf: text.segments) }
    }

    /// The text followed by `text`.
    public func appending(_ text: String) -> SecretText { SecretText(segments + [.plain(text)]) }

    /// The text followed by `secret`.
    public func appending(_ secret: Secret) -> SecretText { SecretText(segments + [.secret(secret)]) }

    /// The text with every secret's value, for the code that sends it and
    /// nothing else.
    public func expose() -> String {
        segments.map { segment in
            switch segment {
            case .plain(let text): return text
            case .secret(let secret): return secret.expose()
            }
        }.joined()
    }

    /// The text with every secret redacted.
    public var description: String { redacted { $0.description } }

    /// The text with what `standIn` answers for each secret in its place.
    public func redacted(with standIn: (Secret) -> String) -> String {
        segments.map { segment in
            switch segment {
            case .plain(let text): return text
            case .secret(let secret): return standIn(secret)
            }
        }.joined()
    }

    /// The text of a URL as a log or an error shows it: each secret as the bare
    /// ``Secret/redacted``, and then every place a URL can carry a credential
    /// in withheld, as ``Withholder/withoutCredentials(_:)`` withholds them.
    ///
    /// A piece is plain because the caller called it so, and a `?token=` in a
    /// setting is called so by mistake. So a type that holds a URL is shown by
    /// this, and ``description``, which writes every plain piece as it is, is
    /// for a text that is no URL. No secret is written by its name: one such
    /// as `API_TOKEN` in a path would read as announcing the segment after it.
    ///
    /// The text is read as a URL whatever it looks like, so one without its
    /// scheme, a path alone or one written wrongly loses the same places.
    ///
    /// ```swift
    /// let url: SecretText = "https://api.example/hooks/\(hook)?token=given-as-plain-text"
    /// url.withoutCredentials()  // https://api.example/hooks/[REDACTED]?[REDACTED]
    /// ```
    public func withoutCredentials() -> String {
        let bare = Array(redacted { _ in Secret.redacted }.utf8)
        return String(decoding: Withholder.standard.urlWithoutCredentials(bare), as: UTF8.self)
    }

    /// The secrets, in their order.
    public var secrets: [Secret] {
        segments.compactMap { segment in
            guard case .secret(let secret) = segment else { return nil }
            return secret
        }
    }

    /// The bound secrets, each by its name and its hosts alone.
    public var carried: [CarriedSecret] { secrets.compactMap(\.carried) }

    /// Where the whole text may be sent: what every bound secret in it lets
    /// through, and `nil`, anywhere, where none of them is bound.
    public var bound: Bound? {
        carried.map(\.bound).reduce(nil) { (narrowest: Bound?, next: Bound) -> Bound? in
            narrowest.map { $0.narrowed(to: next) } ?? next
        }
    }

    /// The whole text as one secret: its plain pieces and the values of its
    /// secrets, under the name and held to the hosts that ``derived(_:)`` gives
    /// what is made from it. It is for a text no part of which may be shown,
    /// such as an address whose path is a credential too.
    public func whole() -> Secret { derived(expose()) }

    /// A secret whose value is `value`, made from the whole text, such as a
    /// URL spelled again. It goes where the text may (``bound``) and nowhere
    /// else.
    ///
    /// It keeps the name of the one bound secret of the text, so that a
    /// refusal still says which secret it is, and where none is bound the name
    /// of the one secret. Of several, no one name is the right one, and it has
    /// none. When a secret of the text expires is not kept, as
    /// ``Secret/derived(_:)`` does not keep it.
    public func derived(_ value: String) -> Secret {
        let naming = bound == nil ? secrets : secrets.filter { $0.bound != nil }
        let made = Secret(value, named: naming.count == 1 ? naming[0].name : nil)
        return bound.map { made.bound(to: $0) } ?? made
    }

    /// The text as a request writes one that may carry a credential: each
    /// plain piece as `{"plain": …}` and each secret by its place among
    /// `secrets`, which it is added to, so none crosses as text.
    package func pieces(into secrets: inout [Secret]) -> JSON {
        var written: [JSON] = []
        for segment in segments {
            switch segment {
            case .plain(let text): written.append(["plain": .text(text)])
            case .secret(let secret): written.append(["secret": secrets.place(secret)])
            }
        }
        return .list(written)
    }
}

/// A header whose value may carry a credential.
public struct SecretHeader: Sendable, Equatable, Redacting {
    public var name: String
    public var value: SecretText

    public init(_ name: String, _ value: SecretText) {
        self.name = name
        self.value = value
    }

    /// The name, and the value with its secrets redacted. Where the name says
    /// the value is a credential, as `Authorization` does, what was given as
    /// plain text is withheld too, and a URL, as in `Location`, is shown by
    /// ``SecretText/withoutCredentials()``. Where several are shown, see
    /// ``shown(_:)``.
    public var description: String { SecretHeader.shown([self])[0] }

    /// Each of `headers` as its ``description`` shows it, where the lines of
    /// one header are read as the one list they are: a credential given as a
    /// `Sec-WebSocket-Protocol` may stand in another line than its name.
    public static func shown(_ headers: [SecretHeader]) -> [String] {
        var values = ShownHeaders()
        return headers.map { "\($0.name): \(values.value(of: $0.name, $0.value))" }
    }

    /// The header as a request writes one.
    package func written(into secrets: inout [Secret]) -> JSON {
        [.text(name), value.pieces(into: &secrets)]
    }
}

/// `text` with the value of each of `secrets` replaced by what `standIn`
/// answers for it, wherever it stands. A secret whose value is empty is
/// passed over.
///
/// Where values overlap in the text, two secrets or one secret twice, the
/// run they cover together is taken out whole as one stand-in, so no end of
/// either is left in clear. It is the stand-in of the longest of them,
/// counted in bytes of UTF-8, and of two as long the one named first. Values
/// that only touch are each taken out on their own. The text is read once,
/// and a stand-in is never read again.
public func withoutSecrets(
    _ text: String, _ secrets: [Secret], standIn: (Secret) -> String = { $0.description }
) -> String {
    var held = secrets.enumerated()
        .map { (place: $0.offset, secret: $0.element, value: Array($0.element.expose().utf8)) }
        .filter { !$0.value.isEmpty }
        .sorted { ($1.value.count, $0.place) < ($0.value.count, $1.place) }
    defer { for place in held.indices { wipe(&held[place].value) } }
    let bytes = Array(text.utf8)
    var said: [UInt8] = []
    // The run being taken out: the byte it ends before, and the place in
    // `held` of the secret it is written as.
    var open: (end: Int, rank: Int)?
    for at in bytes.indices {
        if let run = open, at >= run.end {
            said.append(contentsOf: standIn(held[run.rank].secret).utf8)
            open = nil
        }
        // Sorted longest first, the first value that starts here reaches
        // furthest and is the one to name. A value of UTF-8 starts only
        // where a character does.
        let found = held.firstIndex { bytes[at...].starts(with: $0.value) }
        switch (open, found) {
        case (nil, nil):
            said.append(bytes[at])
        case (nil, let rank?):
            open = (at + held[rank].value.count, rank)
        case (let run?, let rank?):
            open = (max(run.end, at + held[rank].value.count), min(run.rank, rank))
        case (_?, nil):
            break
        }
    }
    if let run = open {
        said.append(contentsOf: standIn(held[run.rank].secret).utf8)
    }
    return String(decoding: said, as: UTF8.self)
}
