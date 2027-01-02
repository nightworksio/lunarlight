import Lunarlight
import LunarlightRedact
import LunarlightSecret

/// What a cassette is scrubbed of. What is left `nil` is what ships.
public struct Scrub: Sendable, Redacting {
    /// A secret written as a text of the caller's own wherever it stands: an
    /// account or a name that is not to be written, held as a secret for that
    /// reason.
    public struct Replacement: Sendable, Equatable {
        public var secret: Secret
        public var text: String

        public init(_ secret: Secret, with text: String) {
            self.secret = secret
            self.text = text
        }
    }

    /// The ids a scrub renumbers: those of so many digits, from the first on.
    public struct Renumbering: Sendable, Hashable {
        public var digits: ClosedRange<Int>
        public var first: UInt64

        public init(digits: ClosedRange<Int>, first: UInt64) {
            self.digits = digits
            self.first = first
        }
    }

    /// What stands in place of what is removed.
    public var marker: String?
    /// The keys whose values are removed.
    public var keys: Keys?
    /// The shapes whose matches are removed: none, where it is empty.
    public var shapes: [Shape]?
    /// The secrets it is told of.
    public var knowing: [Secret] = []
    public var replacing: [Replacement] = []
    public var renumbering: Renumbering?
    /// The response headers it keeps beside those that ship.
    public var keeping: [String] = []
    /// The headers whose values it keeps as they are, though their names
    /// say they carry a credential: a webhook's signature a replay checks.
    public var showing: [String] = []
    /// The longest body it keeps, in bytes.
    public var atMost: UInt64?

    /// The scrub that ships.
    public init() {}

    /// How many secrets it knows, and none of them.
    public var description: String { "Scrub(\(knowing.count + replacing.count) known)" }

    /// The scrub as the engine reads it, each secret by its place among
    /// `secrets`.
    func written(into secrets: inout [Secret]) -> JSON {
        var rules: [JSON.Member] = []
        if let marker { rules.append(JSON.Member("marker", .text(marker))) }
        if let keys { rules.append(JSON.Member("keys", keys.written)) }
        if let shapes { rules.append(JSON.Member("shapes", .list(shapes.map(\.written)))) }
        var known: [JSON] = []
        for secret in knowing { known.append(secrets.place(secret)) }
        var replaced: [JSON] = []
        for one in replacing { replaced.append([secrets.place(one.secret), .text(one.text)]) }
        var written: [JSON.Member] = [
            JSON.Member("rules", .object(rules)), JSON.Member("knowing", .list(known)),
            JSON.Member("replacing", .list(replaced)), JSON.Member("keeping", .texts(keeping)),
            JSON.Member("showing", .texts(showing)),
        ]
        if let renumbering {
            let digits: JSON = [.whole(renumbering.digits.lowerBound), .whole(renumbering.digits.upperBound)]
            written.append(JSON.Member("renumbering", ["digits": digits, "first": .whole(renumbering.first)]))
        }
        if let atMost { written.append(JSON.Member("at_most", .whole(atMost))) }
        return .object(written)
    }
}
