import CLunarlight
import Lunarlight
import LunarlightSecret

/// Which keys of a JSON value, a form or a settings line hold a credential,
/// in an order of their own: where several hold one key, the first names it
/// in the report.
public struct Keys: Sendable, Hashable {
    private let pieces: [JSON]

    private init(_ pieces: [JSON]) { self.pieces = pieces }

    /// No key: a redactor of these redacts by shape and value alone.
    public static let none = Keys([])

    /// The keys that name a credential, which ship.
    public static let credentials = Keys([["set": "credentials"]])

    /// The keys that name what a person keeps private, such as a file's name,
    /// which ship.
    public static let privateContent = Keys([["set": "private_content"]])

    /// The keys a settings file names a credential by.
    public static let settings = Keys([["set": "settings"]])

    /// These keys and every key of `names`, compared as a key is.
    public func named(_ names: [String]) -> Keys { Keys(pieces + [["named": .texts(names)]]) }

    /// These keys and every key that holds one of `words`.
    public func holding(_ words: [String]) -> Keys { Keys(pieces + [["holding": .texts(words)]]) }

    /// These keys and every key that ends with one of `endings`.
    public func ending(_ endings: [String]) -> Keys { Keys(pieces + [["ending": .texts(endings)]]) }

    /// These keys, and then `others`.
    public func and(_ others: Keys) -> Keys { Keys(pieces + others.pieces) }

    /// Whether one of these keys is `name`: whether a name alone says that what
    /// is under it is to be removed, before there is a value.
    public func holds(_ name: String) throws -> Bool {
        let keys = written.bytes
        let name = Array(name.utf8)
        return try engine.flag { frame in
            lunarlight_redact_holds(keys, keys.count, name, name.count, &frame.flag, &frame.failure)
        }
    }

    /// The keys as the engine reads them.
    package var written: JSON { .list(pieces) }
}

/// A rule by shape: a pattern whose first group is the credential, or the
/// whole match where it has none, checked when it is made.
public struct Shape: Sendable, Hashable, CustomStringConvertible {
    /// A sum the characters of a value hold to.
    public enum Checksum: String, Sendable, CaseIterable {
        /// An international bank account number's.
        case iban
        /// A Dutch citizen service number's.
        case bsn
    }

    /// What the report counts what it takes out by.
    public let name: String

    /// The shape as the engine reads one.
    package let written: JSON

    private init(_ name: String, _ written: JSON) {
        self.name = name
        self.written = written
    }

    private init(checking name: String, _ written: JSON) throws {
        let given = written.bytes
        try refusing {
            try engine.told { frame in
                lunarlight_redact_check_shape(given, given.count, &frame.failure)
            }
        }
        self.init(name, written)
    }

    /// The shape `name` of `pattern`. Each of `proofs`, a pattern too, has to be
    /// found in what it takes out, or that is left, and a checksum is asked of
    /// it.
    ///
    /// - Throws: ``RedactError`` where the engine cannot make it.
    public init(_ name: String, pattern: String, proofs: [String] = [], checksum: Checksum? = nil) throws {
        var members: [JSON.Member] = [JSON.Member("name", .text(name)), JSON.Member("pattern", .text(pattern))]
        if !proofs.isEmpty {
            members.append(JSON.Member("proof", proofs.count == 1 ? .text(proofs[0]) : .texts(proofs)))
        }
        if let checksum { members.append(JSON.Member("checksum", .text(checksum.rawValue))) }
        try self.init(checking: name, .object(members))
    }

    /// The segment of a URL's path after `prefix`, as a service puts a key
    /// there.
    ///
    /// - Throws: ``RedactError`` where the engine cannot make it.
    public init(_ name: String, segmentAfter prefix: String) throws {
        try self.init(checking: name, ["name": .text(name), "after": .text(prefix)])
    }

    /// The shapes that ship, in their order: a list that adds to them or
    /// leaves some out starts from these.
    public static func standard() throws -> [Shape] {
        let read = try engine.json { frame in lunarlight_redact_standard(&frame.buffer, &frame.failure) }
        return try texts(read).enumerated().map { place, name in Shape(name, ["standard": .whole(place)]) }
    }

    /// The name.
    public var description: String { "Shape(\(name))" }
}

/// What a redactor is made of. What is left `nil` is what ships: forgetting
/// a rule must not be how a token is logged.
public struct RedactRules: Sendable, Redacting {
    /// What stands in place of what is removed: `[REDACTED]`, where it is
    /// `nil`.
    public var marker: String?

    /// Whether each known value that has a name is written as
    /// `[REDACTED:NAME]`, so a log says which secret was withheld.
    ///
    /// A name is shown where it is 1 to 64 ASCII letters, digits, `-`, `.`
    /// and `_`; a value of any other name is written as the marker.
    public var namesKnown = false

    /// The keys whose values are removed: ``Keys/credentials`` and
    /// ``Keys/privateContent``, where it is `nil`.
    public var keys: Keys?

    /// The shapes whose matches are removed: ``Shape/standard()``, where it
    /// is `nil`, and none where it is empty.
    public var shapes: [Shape]?

    /// The values to take out wherever they stand, each reported by its name
    /// where it has one.
    public var known: [Secret] = []

    /// Values to take out as ``known`` are, each listed under the text written
    /// in its place, as it is. One that is known without a text too goes as
    /// this says.
    public var replaced: [(text: String, known: [Secret])] = []

    /// The fewest characters of a known value that is looked for; 1, where it is
    /// `nil`. One letter stands for every such letter of a text. A shorter
    /// value is shown wherever it is written, and ``Redactor/leftOut()`` names
    /// each.
    public var shortestKnown: Int?

    /// The keys under which a secret's name is left, and with them a marker
    /// `[REDACTED:NAME]`; none, where it is `nil`.
    ///
    /// A name is told from a value by its form alone, which no random value
    /// takes: words of capitals, joined by `_`. Name only the keys whose
    /// value is a name in what is redacted: under one, a password written in
    /// capitals would be left as a name is.
    public var references: Keys?

    /// Values the caller shows a person on purpose, a token made for them or
    /// a link signed for them, each left where it stands alone. A redactor's
    /// alone: ``Learned`` refuses them.
    public var handed: [Secret] = []

    /// The key each marker is drawn from its value with, as
    /// `[REDACTED:~1f0c9ae2]`, so a reader of a log sees that two places held
    /// one secret: an HMAC, cut to 32 bits. It is 32 random bytes or more.
    ///
    /// Without the key a marker says nothing more, and no guess at a PIN can
    /// be tried against it. Whoever holds the key can try them.
    public var markerKey: Secret?

    /// The rules that ship.
    public init() {}

    /// The rules that ship, with `known` taken out beside them.
    public init(known: [Secret]) { self.known = known }

    /// How many secrets the rules know, and none of them.
    public var description: String {
        "RedactRules(\(replaced.reduce(known.count) { $0 + $1.known.count }) known)"
    }

    /// The rules as the engine reads them, each secret they hold by its place
    /// among `secrets`.
    func written(into secrets: inout [Secret]) -> JSON {
        var written: [JSON.Member] = [JSON.Member("named_known", .bool(namesKnown))]
        if let marker { written.append(JSON.Member("marker", .text(marker))) }
        if let keys { written.append(JSON.Member("keys", keys.written)) }
        if let shapes { written.append(JSON.Member("shapes", .list(shapes.map(\.written)))) }
        written.append(JSON.Member("known", .list(known.map { place($0, in: &secrets) })))
        if !replaced.isEmpty {
            var texts: [JSON] = []
            for one in replaced {
                texts.append(["text": .text(one.text), "known": .list(one.known.map { place($0, in: &secrets) })])
            }
            written.append(JSON.Member("replaced", .list(texts)))
        }
        if let shortestKnown { written.append(JSON.Member("shortest_known", .whole(shortestKnown))) }
        if let references { written.append(JSON.Member("references", references.written)) }
        if !handed.isEmpty {
            written.append(JSON.Member("handed", .list(handed.map { place($0, in: &secrets) })))
        }
        if let markerKey { written.append(JSON.Member("marker_key", place(markerKey, in: &secrets))) }
        return .object(written)
    }

    private func place(_ secret: Secret, in secrets: inout [Secret]) -> JSON { secrets.place(secret) }
}

/// Whether `name` is plainly the name of a secret and no secret, one a
/// redactor leaves as a reference: words of capitals, each with digits after
/// it or none, or of digits alone, joined by `_`, beginning with a capital,
/// such as `SERVER_TOKEN`.
public enum Reference {
    /// The longest name of a secret, in bytes, that is held to be one.
    public static let mostBytes = 64

    /// The longest word of one, in bytes. A Base32 secret of 80 bits is 16
    /// capitals, so no such secret is one word of a name.
    public static let mostWordBytes = 15

    public static func isName(_ name: String) throws -> Bool { try isName(utf8: Array(name.utf8)) }

    /// The same, of bytes, which name none where they are not UTF-8.
    public static func isName(utf8 bytes: [UInt8]) throws -> Bool {
        try engine.flag { frame in
            lunarlight_redact_is_reference(bytes, bytes.count, &frame.flag, &frame.failure)
        }
    }
}
