import CLunarlight
import Foundation
import Lunarlight
import LunarlightSecret

/// Sends a request as the caller's own client does: its response, with no
/// body where it was longer than the client keeps, or ``Unanswered`` thrown
/// for one that went so. Anything else it throws gives the send up.
public typealias Client = @Sendable (Request) async throws -> Response

/// What records each request it sends through the caller's client, with its
/// answer, and hands what it recorded over scrubbed.
public struct Recorder: Sendable, CustomStringConvertible {
    /// What a recorder records.
    public struct Options: Sendable {
        /// The scrub of what it hands over.
        public var scrub = Scrub()
        /// Whether it keeps how long each answer took, which is another time
        /// in every recording.
        public var keepsTiming = false
        /// Whether it writes the name of each secret in a URL or a header,
        /// `[REDACTED:API_TOKEN]`, so a replay tells one token from another.
        public var namesSecrets = false

        public init() {}
    }

    private let handle: Handle
    private let told: Handle
    private let client: Client
    private let clock: @Sendable () -> Date

    /// A recorder sending through `client`, with the time read from `clock`.
    ///
    /// - Throws: What ``Cassette/scrubbed(_:)`` throws for a scrub.
    public init(
        _ options: Options = Options(), clock: @escaping @Sendable () -> Date = { Date() },
        client: @escaping Client
    ) throws {
        var secrets: [Secret] = []
        let request: JSON = [
            "scrub": options.scrub.written(into: &secrets), "timing": .bool(options.keepsTiming),
            "naming": .bool(options.namesSecrets),
        ]
        let given = request.bytes
        let credentials = secrets.credentials
        let told = try engine.made(freedBy: lunarlight_told_free) { frame in
            lunarlight_told_new(&frame.handle, &frame.failure)
        }
        self.handle = try engine.made(told, freedBy: lunarlight_recorder_free) { frame in
            let listed = try frame.lend(credentials)
            return lunarlight_recorder_new(
                given, given.count, listed.start, listed.count, frame.lend(told), &frame.handle,
                &frame.failure)
        }
        self.told = told
        self.client = client
        self.clock = clock
    }

    /// Sends `request` through the client, and records it with its answer.
    ///
    /// - Throws: ``Unanswered`` where the client threw it or the request is
    ///   one no client sends, and what else the client threw.
    public func send(_ request: Request) async throws -> Response {
        var secrets: [Secret] = []
        let given = request.written(into: &secrets).bytes
        let credentials = secrets.credentials
        let now = try Instant.asked(at: clock())
        let first = try sending {
            try engine.step(handle, told) { frame in
                try frame.done(lunarlight_told_set_ms(frame.lend(told), now, &frame.failure))
                let listed = try frame.lend(credentials)
                return lunarlight_recorder_send(
                    frame.lend(handle), given, given.count, listed.start, listed.count, &frame.buffer,
                    &frame.task, &frame.failure)
            }
        }
        let read: JSON
        do {
            read = try await first.answered { question in
                guard question["port"]?.asText == "http", question["call"]?.asText == "send" else {
                    throw EngineError.broken("the engine asked the client what it does not answer")
                }
                let answer = try await answered(request)
                // How long the answer took is told from the time it came.
                let came = try Instant.asked(at: clock())
                try engine.told(told) { frame in
                    lunarlight_told_set_ms(frame.lend(told), came, &frame.failure)
                }
                return answer
            }
        } catch {
            throw unanswered(error)
        }
        return try Response(read: read)
    }

    /// What the client answers `request`, as the engine reads it.
    private func answered(_ request: Request) async throws -> JSON {
        do {
            return ["ok": try await client(request).written]
        } catch let went as Unanswered {
            return ["error": .text(went.kind)]
        }
    }

    /// What was recorded, scrubbed: what a test writes to its file with
    /// ``Cassette/written()``.
    ///
    /// - Throws: ``Leak`` where a credential is still in it.
    public func cassette() throws -> Cassette {
        let now = try Instant.asked(at: clock())
        return Cassette(
            try scrubbing {
                try engine.made(handle, told, freedBy: lunarlight_cassette_free) { frame in
                    try frame.done(lunarlight_told_set_ms(frame.lend(told), now, &frame.failure))
                    return lunarlight_recorder_cassette(frame.lend(handle), &frame.handle, &frame.failure)
                }
            })
    }

    public var description: String { "Recorder" }
}
