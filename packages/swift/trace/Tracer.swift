import CLunarlight
import Foundation
import Lunarlight
import LunarlightRedact

/// Begins spans and keeps them until they are sent to the collector. It sends
/// nothing on its own: ``flush(_:)`` sends what is held through a sender.
public struct Tracer: Sendable, CustomStringConvertible {
    /// The random bytes a span's ids take: a trace's id of sixteen and its own
    /// of eight.
    static let mostDrawn = 24

    private let handle: Handle
    private let options: TraceOptions

    /// The tracer of `service`, sending its spans to `endpoint`, each text
    /// through `redactor`.
    ///
    /// - Throws: ``EngineError`` of kind `request` for limits the engine
    ///   cannot keep.
    public init(
        _ service: String, to endpoint: Endpoint, redactedBy redactor: Redactor,
        _ options: TraceOptions = TraceOptions()
    ) throws {
        let given = options.described(service).bytes
        let (address, rules) = (endpoint.handle, redactor.handle)
        self.options = options
        self.handle = try engine.made(address, rules, freedBy: lunarlight_trace_tracer_free) { frame in
            lunarlight_trace_tracer_new(
                given, given.count, frame.lend(address), frame.lend(rules), &frame.handle, &frame.failure)
        }
    }

    /// A span named `name`, of `kind`, begun now: a child of `parent`, or the
    /// first span of a trace of its own where there is none. It is `nil` where
    /// the tracer's random source has no bytes, which is counted.
    public func begin(
        _ name: String, _ kind: TraceSpan.Kind = .internalWork, parent: SpanContext? = nil
    ) throws -> TraceSpan? {
        let begun: JSON = [
            "name": .text(name), "kind": .text(kind.rawValue), "parent": parent?.handed ?? JSON.null,
        ]
        let given = begun.bytes
        // Fewer bytes than the ids take are none: an id is never padded.
        let answered = options.random(Tracer.mostDrawn) ?? []
        let drawn = answered.count < Tracer.mostDrawn ? [] : Array(answered.prefix(Tracer.mostDrawn))
        let began = options.clock()
        let now = try Instant.asked(at: began)
        let span = try engine.run(handle) { frame -> Handle? in
            try frame.done(
                lunarlight_trace_tracer_begin(
                    frame.lend(handle), given, given.count, drawn, drawn.count, now, &frame.handle,
                    &frame.failure))
            return frame.takeHandle(lunarlight_trace_span_free)
        }
        return span.map { TraceSpan($0, began, options.clock) }
    }

    /// The context of the trace a request carries on, its headers in the
    /// order they came: `nil` where it carries none, or the tracer begins a
    /// trace of its own for every request.
    public func carriedOn(_ headers: [HeaderField]) throws -> SpanContext? {
        let given = traced(headers).bytes
        let read = try engine.json(handle) { frame in
            lunarlight_trace_tracer_carried_on(
                frame.lend(handle), given, given.count, &frame.buffer, &frame.failure)
        }
        return try read.unlessNull.map { try SpanContext(read: $0) }
    }

    /// What came of every span so far.
    public func counts() throws -> TraceCounts {
        try TraceCounts(try engine.json(of: handle, lunarlight_trace_tracer_counts))
    }

    /// How many spans have ended and are held, not sent yet.
    public func pending() throws -> Int { try engine.count(of: handle, lunarlight_trace_tracer_pending) }

    /// Whether what is held is due to be sent: a whole batch, or a span that
    /// has waited as long as the limits let it.
    public func isDue() throws -> Bool {
        let now = try Instant.asked(at: options.clock())
        return try engine.flag(handle) { frame in
            lunarlight_trace_tracer_due(frame.lend(handle), now, &frame.flag, &frame.failure)
        }
    }

    /// The oldest spans held, a batch of them, written as the request that
    /// sends them: `nil` where none is held.
    public func take() throws -> Export? {
        try taken(handle) { frame in
            lunarlight_trace_tracer_take(frame.lend(handle), &frame.handle, &frame.failure)
        }
    }

    /// Counts what came of sending `export`, and gives how many spans the
    /// collector took.
    ///
    /// - Throws: ``ExportError`` for what the collector did not take.
    @discardableResult
    public func settle(_ export: Export, _ came: Result<Sent, any Error>) throws -> Int {
        try settled(handle, export, came) { frame, records, answer, body in
            lunarlight_trace_tracer_settle(
                frame.lend(handle), records, answer, answer.count, body, body.count, &frame.count,
                &frame.failure)
        }
    }

    /// Sends what is held through `sender`, a batch at a time, until what was
    /// held as it was called is sent, and gives how many spans the collector
    /// took. It stops at the first batch that failed, and leaves what is held
    /// after it for the next call.
    @discardableResult
    public func flush(_ sender: Sender) async throws -> Int {
        let rounds = options.limits.rounds(try pending())
        return try await flushed(rounds, sender, take: { try take() }, settle: { try settle($0, $1) })
    }

    public var description: String { "Tracer" }
}

/// One piece of work a tracer began. What it is told is kept once it ends;
/// nothing is told it after. One that never ends is not kept.
public struct TraceSpan: Sendable, CustomStringConvertible {
    /// What a span is to the work around it.
    public enum Kind: String, Sendable, CaseIterable {
        /// Work inside the service, which nobody asked of it from outside.
        case internalWork = "internal"
        case server
        case client
        case producer
        case consumer
    }

    /// How a span's work went. It is shown by its name alone, as the words of
    /// an error have not been through a redactor.
    public enum Status: Sendable, Hashable, Redacting {
        /// Nothing is said of it.
        case unset
        case ok
        /// The work failed, for the reason the words give.
        case error(String)

        public var description: String {
            switch self {
            case .unset: return "unset"
            case .ok: return "ok"
            case .error: return "error"
            }
        }

        fileprivate var written: JSON {
            if case .error(let words) = self { return ["error": .text(words)] }
            return .text(description)
        }
    }

    private let handle: Handle
    private let began: Date
    private let clock: @Sendable () -> Date

    fileprivate init(_ handle: Handle, _ began: Date, _ clock: @escaping @Sendable () -> Date) {
        self.handle = handle
        self.began = began
        self.clock = clock
    }

    /// Where it stands in its trace.
    public func context() throws -> SpanContext {
        try SpanContext(read: try engine.json(of: handle, lunarlight_trace_span_context))
    }

    /// Whether what it is told is kept: it has not ended, and its trace is
    /// sampled.
    public func isRecording() throws -> Bool {
        try engine.flag(handle) { frame in
            lunarlight_trace_span_recording(frame.lend(handle), &frame.flag, &frame.failure)
        }
    }

    /// Names it `name`, in place of the name it was begun with.
    public func rename(_ name: String) throws {
        let given = Array(name.utf8)
        try engine.told(handle) { frame in
            lunarlight_trace_span_name(frame.lend(handle), given, given.count, &frame.failure)
        }
    }

    /// Says each of `attributes` of it, through the redactor.
    public func set(_ attributes: Attribute...) throws { try set(attributes) }

    /// The same, of a list.
    public func set(_ attributes: [Attribute]) throws {
        let given = attributes.written.bytes
        try engine.told(handle) { frame in
            lunarlight_trace_span_set(frame.lend(handle), given, given.count, &frame.failure)
        }
    }

    /// Says how it went.
    public func set(status: Status) throws {
        let given = status.written.bytes
        try engine.told(handle) { frame in
            lunarlight_trace_span_status(frame.lend(handle), given, given.count, &frame.failure)
        }
    }

    /// Ends it now, keeping it to be sent where its trace is sampled. It is
    /// ended once: what it is told after is not kept. It lasted for as long as
    /// the clock went on since it was begun, to the microsecond, and for no
    /// time where the clock was set back.
    public func end() throws {
        let micros = (clock().timeIntervalSince(began) * 1_000_000).rounded()
        // More than are in a length of 64 bits, and not a number, are held too.
        let nanoseconds = micros > 0 ? UInt64(min(micros, 1e16)) * 1000 : 0
        try engine.told(handle) { frame in
            lunarlight_trace_span_end_ns(frame.lend(handle), nanoseconds, &frame.failure)
        }
    }

    public var description: String { "TraceSpan" }
}
