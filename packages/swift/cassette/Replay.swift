import CLunarlight
import Lunarlight
import LunarlightSecret

/// How a replay plays a cassette back.
public struct ReplayRules: Sendable, Hashable {
    /// The path templates, such as `/notes/{id}`, two paths are the same for.
    public var paths: [String] = []
    /// The keys of the query a request is compared by, all of it where it is
    /// `nil`.
    public var query: [String]?
    /// The headers a request is compared by, beside its method, its URL and
    /// its body.
    public var headers: [String] = []
    /// Whether the last exchange that matches answers again.
    public var isRepeating = false
    /// Whether it holds to the order the exchanges were recorded in.
    public var isInOrder = false
    /// Whether a request the cassette holds no answer to passes at
    /// ``Replay/finish()``.
    public var letsStraysPass = false

    public init() {}

    fileprivate var written: JSON {
        var matching: [JSON.Member] = [
            JSON.Member("paths", .texts(paths)), JSON.Member("headers", .texts(headers)),
        ]
        if let query { matching.append(JSON.Member("query", .texts(query))) }
        return [
            "matching": .object(matching), "repeating": .bool(isRepeating), "in_order": .bool(isInOrder),
            "strays_answered": .bool(letsStraysPass),
        ]
    }
}

/// A replay that strayed from its cassette.
public struct Strayed: Refusal, Equatable {
    /// An exchange that had to be asked for and was not.
    public struct Unused: Sendable, Hashable {
        /// Its place in the cassette.
        public let place: Int
        /// Its request, as ``Cassette/exchanges()`` writes one.
        public let request: JSON
    }

    public let kind: String
    public let message: String
    /// Each request that was not one it holds, in a line without its
    /// credentials.
    public let unmatched: [String]
    public let unused: [Unused]
    public let said: JSON?

    init(_ said: EngineError) throws {
        self.kind = said.kind
        self.message = said.message
        self.said = said.said
        self.unmatched = try said.detail.needed("unmatched", \.asTexts)
        self.unused = try said.detail.needed("unused", \.items).map { one in
            Unused(place: try one.needed("place", \.asInt), request: try one.member("request"))
        }
    }
}

/// A cassette played back: each request is answered with what was recorded
/// for the request it matches.
public struct Replay: Sendable, CustomStringConvertible {
    private let handle: Handle

    /// A replay of `cassette` by `rules`.
    ///
    /// - Throws: ``EngineError`` of the template's own kind, whose detail
    ///   holds its place, for a path template that cannot be read.
    public init(_ cassette: Cassette, _ rules: ReplayRules = ReplayRules()) throws {
        let given = rules.written.bytes
        self.handle = try engine.made(cassette.handle, freedBy: lunarlight_replay_free) { frame in
            lunarlight_replay_new(
                frame.lend(cassette.handle), given, given.count, &frame.handle, &frame.failure)
        }
    }

    /// The answer to `request`.
    ///
    /// - Throws: ``Unanswered``: refused, for a request the cassette holds no
    ///   answer to, and the way one went that was recorded unanswered.
    public func send(_ request: Request) throws -> Response {
        var secrets: [Secret] = []
        let given = request.written(into: &secrets).bytes
        let credentials = secrets.credentials
        let read = try sending {
            try engine.json(handle) { frame in
                let listed = try frame.lend(credentials)
                return lunarlight_replay_send(
                    frame.lend(handle), given, given.count, listed.start, listed.count, &frame.buffer,
                    &frame.failure)
            }
        }
        return try Response(read: read)
    }

    /// Holds the replay to its cassette: each request was one it holds, and
    /// each exchange that had to be asked for was.
    ///
    /// - Throws: ``Strayed``.
    public func finish() throws {
        do {
            try engine.told(handle, lunarlight_replay_finish)
        } catch let said as EngineError where said.kind == "strayed" {
            throw try Strayed(said)
        }
    }

    public var description: String { "Replay" }
}
