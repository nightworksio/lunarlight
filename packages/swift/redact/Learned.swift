import CLunarlight
import Foundation
import Lunarlight
import LunarlightSecret

/// Values learned while the process runs, such as a token minted at run time,
/// each held until it can no longer be valid and none let go before its time,
/// however many there are; removed by the redactor and looked for by the gate
/// it hands out.
///
/// What it is set with is settled when it is made; what it holds is shared by
/// every copy.
public struct Learned: Sendable, CustomStringConvertible {
    /// What the values are held by.
    public struct Options: Sendable {
        /// The fewest characters a value has: a shorter one is left alone.
        public var shortest: UInt32
        /// How long a value is held past its expiry, a part of a second cut
        /// up to the next.
        public var margin: Duration
        /// How long a value that was only sent is held after it last was, a
        /// part of a second cut up to the next.
        public var retained: Duration
        /// How many values are many.
        public var crowdedPast: UInt32
        /// Whether each value is removed in every spelling as well.
        public var isSpelled: Bool

        public init(
            shortest: UInt32, margin: Duration = .seconds(600), retained: Duration = .seconds(86_400),
            crowdedPast: UInt32 = 4096, isSpelled: Bool = false
        ) {
            self.shortest = shortest
            self.margin = margin
            self.retained = retained
            self.crowdedPast = crowdedPast
            self.isSpelled = isSpelled
        }
    }

    private let handle: Handle
    private let told: Handle
    private let clock: (@Sendable () -> Date)?

    /// No values yet, for a redactor of `rules`, each let go of by `clock`,
    /// which is read before each call that may let one go. Where it is `nil`,
    /// no value is let go. Such a call is refused, of kind `request`, where
    /// the clock tells an instant before the year -9999 or past the year 9999.
    ///
    /// - Throws: ``RedactError`` for rules that cannot be made, and
    ///   ``EngineError`` of kind `request` for a margin or a time retained
    ///   that is below none.
    public init(
        _ rules: RedactRules = RedactRules(), _ options: Options,
        clock: (@Sendable () -> Date)? = { Date() }
    ) throws {
        var secrets: [Secret] = []
        let given = rules.written(into: &secrets).bytes
        let credentials = secrets.credentials
        let told = try engine.made(freedBy: lunarlight_told_free) { frame in
            lunarlight_told_new(&frame.handle, &frame.failure)
        }
        var made = try refusing {
            try engine.made(freedBy: lunarlight_learned_free) { frame in
                let listed = try frame.lend(credentials)
                return lunarlight_learned_new(
                    given, given.count, options.shortest, listed.start, listed.count, &frame.handle,
                    &frame.failure)
            }
        }
        let margin = try options.margin.heldSeconds()
        let retained = try options.retained.heldSeconds()
        // Each setting answers the same values, holding what was set.
        if clock != nil {
            made = try Learned.set(made) { frame, from in
                lunarlight_learned_told(frame.lend(from), frame.lend(told), &frame.handle, &frame.failure)
            }
        }
        made = try Learned.set(made) { frame, from in
            lunarlight_learned_margin_seconds(frame.lend(from), margin, &frame.handle, &frame.failure)
        }
        made = try Learned.set(made) { frame, from in
            lunarlight_learned_retained_seconds(frame.lend(from), retained, &frame.handle, &frame.failure)
        }
        made = try Learned.set(made) { frame, from in
            lunarlight_learned_crowded_past(
                frame.lend(from), options.crowdedPast, &frame.handle, &frame.failure)
        }
        if options.isSpelled {
            made = try engine.made(of: made, lunarlight_learned_spelled, freedBy: lunarlight_learned_free)
        }
        self.handle = made
        self.told = told
        self.clock = clock
    }

    private static func set(
        _ from: Handle, _ call: (Frame, Handle) throws -> LunarlightStatus
    ) throws -> Handle {
        try engine.made(freedBy: lunarlight_learned_free) { try call($0, from) }
    }

    /// One operation, with the values' clock told the time first. The clock
    /// is read before the engine is asked, so one that calls the engine
    /// itself is read as any other.
    private func run<Answer>(_ work: (Frame) throws -> Answer) throws -> Answer {
        let now = try clock.map { try Instant.asked(at: $0()) }
        return try refusing {
            try engine.run(handle, told) { frame in
                if let now { try frame.done(lunarlight_told_set_ms(frame.lend(told), now, &frame.failure)) }
                return try work(frame)
            }
        }
    }

    /// Holds `secret` for as long as the process runs, or until it can no
    /// longer be valid where it carries when it expires.
    public func keep(_ secret: Secret) throws {
        let credential = secret.credential
        try run { frame in
            try frame.done(
                lunarlight_learned_keep(frame.lend(handle), try frame.lend(credential), &frame.failure))
        }
    }

    /// Holds `secret`, which expires at `expires`, until it can no longer be
    /// valid.
    public func keep(_ secret: Secret, until expires: Date) throws {
        let credential = secret.credential
        let until = Instant.kept(until: expires)
        try run { frame in
            try frame.done(
                lunarlight_learned_keep_until_ms(
                    frame.lend(handle), try frame.lend(credential), until, &frame.failure))
        }
    }

    /// Holds every secret of `text` until it can no longer be valid: one that
    /// carries when it expires for the margin past it, however often it is
    /// sent, and any other for as long as is retained after it was last sent.
    public func sent(_ text: SecretText) throws {
        var secrets: [Secret] = []
        let given = text.pieces(into: &secrets).bytes
        let credentials = secrets.credentials
        try run { frame in
            let listed = try frame.lend(credentials)
            try frame.done(
                lunarlight_learned_sent(
                    frame.lend(handle), given, given.count, listed.start, listed.count, &frame.failure))
        }
    }

    /// How many values are many, for a caller to warn as it nears it.
    public func many() throws -> Int { try engine.count(of: handle, lunarlight_learned_many) }

    /// How many values are held, where more are than are many, told once each
    /// time it becomes so, and `nil` otherwise.
    public func crowded() throws -> Int? {
        try run { frame in
            try frame.done(
                lunarlight_learned_crowded(frame.lend(handle), &frame.flag, &frame.count, &frame.failure))
            return frame.flag ? frame.count : nil
        }
    }

    /// A redactor of the rules and of every value held now.
    public func redactor() throws -> Redactor {
        Redactor(try made(lunarlight_learned_redactor, lunarlight_redactor_free))
    }

    /// A gate of every value held now of at least the shortest length.
    public func gate() throws -> Gate { Gate(try made(lunarlight_learned_gate, lunarlight_gate_free)) }

    private func made(_ make: MakesHandle, _ free: @escaping Free) throws -> Handle {
        try run { frame in
            try frame.done(make(frame.lend(handle), &frame.handle, &frame.failure))
            guard let made = frame.takeHandle(free) else { throw EngineError.broken("the engine made no handle") }
            return made
        }
    }

    public var description: String { "Learned" }
}
