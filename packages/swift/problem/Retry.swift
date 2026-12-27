import CLunarlight
import Lunarlight

/// How often to try, and how long to wait in between.
public struct Retry: Sendable, Hashable {
    /// The waits between tries: the first, doubled each time up to the
    /// longest, and spread over the half below it where it is jittered.
    public struct Backoff: Sendable, Hashable {
        public var first: Duration
        public var longest: Duration
        public var isJittered: Bool

        public init(first: Duration, longest: Duration, isJittered: Bool) {
            self.first = first
            self.longest = longest
            self.isJittered = isJittered
        }
    }

    /// What a retry comes to after an attempt.
    public enum Outcome: Sendable, Hashable {
        /// Try again, after so long.
        case again(after: Duration)
        /// It is given up on, and how the failure reads.
        case givenUp(said: String?)
    }

    public var attempts: UInt32
    /// The engine's own where it is `nil`: 200 ms, doubled, and not spread.
    public var backoff: Backoff?

    public init(attempts: UInt32, backoff: Backoff? = nil) {
        self.attempts = attempts
        self.backoff = backoff
    }

    /// What the retry comes to after attempt `attempt`, a jittered wait
    /// spread by two random bytes, which the system draws.
    public func after(_ attempt: UInt32) throws -> Outcome {
        try after(attempt, draw: UInt64(UInt16.random(in: .min ... .max)))
    }

    /// What the retry comes to after attempt `attempt`, a jittered wait
    /// spread by `draw`, two random bytes read big-endian, or not where it is
    /// `nil`.
    ///
    /// - Throws: ``EngineError`` of kind `out_of_range` for a draw past 16
    ///   bits.
    public func after(_ attempt: UInt32, draw: UInt64?) throws -> Outcome {
        var tries: [JSON.Member] = [JSON.Member("attempts", .whole(attempts))]
        if let backoff {
            let waits: JSON = [
                "first_ms": .whole(backoff.first.wholeMillis), "longest_ms": .whole(backoff.longest.wholeMillis),
                "jitter": .bool(backoff.isJittered),
            ]
            tries.append(JSON.Member("backoff", waits))
        }
        let drawn: JSON = draw.map { JSON.whole($0) } ?? JSON.null
        let request: JSON = ["retry": .object(tries), "attempt": .whole(attempt), "draw": drawn]
        let given = request.bytes
        let read = try engine.json { frame in
            lunarlight_problem_retry(given, given.count, &frame.buffer, &frame.failure)
        }
        return try Outcome(read: read)
    }
}

extension Retry.Outcome {
    /// What the engine answered: a wait that cannot be read does not give the
    /// retry up.
    init(read: JSON) throws {
        let said = try read.nullable("said", \.asText)
        if let wait = try read.nullable("wait_ms", \.asInt) {
            self = .again(after: .milliseconds(wait))
        } else {
            self = .givenUp(said: said)
        }
    }
}
