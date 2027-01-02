import CLunarlight
import Lunarlight
import LunarlightRedact

/// Writes a service's log records and keeps them until they are sent to its
/// collector. It sends nothing on its own: ``flush(_:)`` sends what is held
/// through a sender.
public struct TraceLogger: Sendable, CustomStringConvertible {
    /// How much a log record matters, from the least.
    public enum Severity: String, Sendable, CaseIterable {
        case trace
        case debug
        case info
        case warn
        case error
        case fatal
    }

    private let handle: Handle
    private let options: TraceOptions

    /// The logger of `service`, sending its records to `endpoint`, each text
    /// through `redactor`.
    ///
    /// - Throws: ``EngineError`` of kind `request` for limits the engine
    ///   cannot keep, and for options that restart, which are a tracer's.
    public init(
        _ service: String, to endpoint: Endpoint, redactedBy redactor: Redactor,
        _ options: TraceOptions = TraceOptions()
    ) throws {
        let given = options.described(service).bytes
        let (address, rules) = (endpoint.handle, redactor.handle)
        self.options = options
        self.handle = try engine.made(address, rules, freedBy: lunarlight_trace_logger_free) { frame in
            lunarlight_trace_logger_new(
                given, given.count, frame.lend(address), frame.lend(rules), &frame.handle, &frame.failure)
        }
    }

    /// Writes `body`, of `severity`, saying `attributes` beside it, now, in
    /// the span `context` stands for where there is one: each text through the
    /// redactor.
    public func emit(
        _ severity: Severity, _ body: String, _ attributes: [Attribute] = [], in context: SpanContext? = nil
    ) throws {
        let emitted: JSON = [
            "severity": .text(severity.rawValue), "body": .text(body), "attributes": attributes.written,
            "context": context?.handed ?? JSON.null,
        ]
        let given = emitted.bytes
        let now = try Instant.asked(at: options.clock())
        try engine.told(handle) { frame in
            lunarlight_trace_logger_emit(frame.lend(handle), given, given.count, now, &frame.failure)
        }
    }

    /// What came of every record so far.
    public func counts() throws -> TraceCounts {
        try TraceCounts(try engine.json(of: handle, lunarlight_trace_logger_counts))
    }

    /// How many records are held, not sent yet.
    public func pending() throws -> Int { try engine.count(of: handle, lunarlight_trace_logger_pending) }

    /// Whether what is held is due to be sent.
    public func isDue() throws -> Bool {
        let now = try Instant.asked(at: options.clock())
        return try engine.flag(handle) { frame in
            lunarlight_trace_logger_due(frame.lend(handle), now, &frame.flag, &frame.failure)
        }
    }

    /// The oldest records held, a batch of them, written as the request that
    /// sends them: `nil` where none is held.
    public func take() throws -> Export? {
        try taken(handle) { frame in
            lunarlight_trace_logger_take(frame.lend(handle), &frame.handle, &frame.failure)
        }
    }

    /// Counts what came of sending `export`, and gives how many records the
    /// collector took.
    ///
    /// - Throws: ``ExportError`` for what the collector did not take.
    @discardableResult
    public func settle(_ export: Export, _ came: Result<Sent, any Error>) throws -> Int {
        try settled(handle, export, came) { frame, records, answer, body in
            lunarlight_trace_logger_settle(
                frame.lend(handle), records, answer, answer.count, body, body.count, &frame.count,
                &frame.failure)
        }
    }

    /// Sends what is held through `sender`, a batch at a time, and gives how
    /// many records the collector took. It stops at the first batch that
    /// failed.
    @discardableResult
    public func flush(_ sender: Sender) async throws -> Int {
        let rounds = options.limits.rounds(try pending())
        return try await flushed(rounds, sender, take: { try take() }, settle: { try settle($0, $1) })
    }

    public var description: String { "TraceLogger" }
}
