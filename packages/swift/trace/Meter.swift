import CLunarlight
import Lunarlight
import LunarlightRedact

/// Counts and measures a service's work, each set of attributes through the
/// redactor.
public struct Meter: Sendable, CustomStringConvertible {
    /// What a metric's points count: what came since it was last read, or
    /// everything since the meter started.
    public enum Temporality: String, Sendable, CaseIterable {
        case delta
        case cumulative
    }

    private let handle: Handle
    private let options: TraceOptions
    /// What its points count.
    public let temporality: Temporality

    /// The meter of `service`, its points counting by `temporality`, started
    /// now, each text through `redactor`.
    ///
    /// - Throws: ``EngineError`` of kind `request` for limits the engine
    ///   cannot keep, and for options that restart, which are a tracer's.
    public init(
        _ service: String, redactedBy redactor: Redactor, _ temporality: Temporality = .cumulative,
        _ options: TraceOptions = TraceOptions()
    ) throws {
        let counting = JSON.Member("temporality", .text(temporality.rawValue))
        let given = options.described(service, [counting]).bytes
        let now = try Instant.asked(at: options.clock())
        let rules = redactor.handle
        self.options = options
        self.temporality = temporality
        self.handle = try engine.made(rules, freedBy: lunarlight_trace_meter_free) { frame in
            lunarlight_trace_meter_new(
                given, given.count, frame.lend(rules), now, &frame.handle, &frame.failure)
        }
    }

    /// The counter `name`: one that only ever grows. Asked for again by the
    /// same name, the meter hands out the same one.
    public func counter(_ name: String, description: String = "", unit: String = "") throws -> Counter {
        let called = Array(name.utf8)
        let described = Array(description.utf8)
        let measured = Array(unit.utf8)
        let made = try engine.made(handle, freedBy: lunarlight_trace_counter_free) { frame in
            lunarlight_trace_meter_counter(
                frame.lend(handle), called, called.count, described, described.count, measured, measured.count,
                &frame.handle, &frame.failure)
        }
        return Counter(made, name)
    }

    /// The histogram `name`, its buckets bounded by `bounds`: those that are
    /// numbers and finite, in rising order, each once;
    /// ``Histogram/defaultBounds`` where it is `nil`. Asked for again by the
    /// same name, the meter hands out the same one, with the bounds it was
    /// first given.
    public func histogram(
        _ name: String, description: String = "", unit: String = "", bounds: [Double]? = nil
    ) throws -> Histogram {
        let called = Array(name.utf8)
        let described = Array(description.utf8)
        let measured = Array(unit.utf8)
        var bounded = JSON.null
        if let bounds { bounded = .list(bounds.compactMap { JSON.double($0) }) }
        let given = bounded.bytes
        let made = try engine.made(handle, freedBy: lunarlight_trace_histogram_free) { frame in
            lunarlight_trace_meter_histogram(
                frame.lend(handle), called, called.count, described, described.count, measured, measured.count,
                given, given.count, &frame.handle, &frame.failure)
        }
        return Histogram(made, name)
    }

    /// Every metric as it stands now, written as the request that sends it to
    /// `endpoint`: `nil` where there is no point to send.
    public func take(for endpoint: Endpoint) throws -> Export? {
        let now = try Instant.asked(at: options.clock())
        let address = endpoint.handle
        let held = try engine.run(handle, address) { frame -> Handle? in
            try frame.done(
                lunarlight_trace_meter_take(
                    frame.lend(handle), frame.lend(address), now, &frame.handle, &frame.failure))
            return frame.takeHandle(lunarlight_trace_export_free)
        }
        return try held.map { try Export($0) }
    }

    /// Counts what came of sending `export`, and gives how many points the
    /// collector took.
    ///
    /// - Throws: ``ExportError`` for what the collector did not take.
    @discardableResult
    public func settle(_ export: Export, _ came: Result<Sent, any Error>) throws -> Int {
        try settled(handle, export, came) { frame, records, answer, body in
            lunarlight_trace_meter_settle(
                frame.lend(handle), records, answer, answer.count, body, body.count, &frame.count,
                &frame.failure)
        }
    }

    /// Takes every metric and sends it to `endpoint` through `sender`, and
    /// gives how many points the collector took.
    @discardableResult
    public func flush(to endpoint: Endpoint, _ sender: Sender) async throws -> Int {
        try await flushed(1, sender, take: { try take(for: endpoint) }, settle: { try settle($0, $1) })
    }

    /// What came of every point so far.
    public func counts() throws -> TraceCounts {
        try TraceCounts(try engine.json(of: handle, lunarlight_trace_meter_counts))
    }

    /// Every metric as Prometheus' text, counted from when the meter started.
    public func prometheus() throws -> String {
        let now = try Instant.asked(at: options.clock())
        return try engine.text(handle) { frame in
            lunarlight_trace_meter_prometheus(frame.lend(handle), now, &frame.buffer, &frame.failure)
        }
    }

    public var description: String { "Meter(\(temporality.rawValue))" }
}

/// A sum that only ever grows, told by its attributes. The meter keeps what it
/// counted for as long as the meter is there.
public struct Counter: Sendable, CustomStringConvertible {
    private let handle: Handle
    public let name: String

    fileprivate init(_ handle: Handle, _ name: String) {
        self.handle = handle
        self.name = name
    }

    /// Adds `value` to the sum of the set `attributes`, each through the
    /// redactor.
    public func add(_ value: UInt64, _ attributes: Attribute...) throws { try add(value, attributes) }

    /// The same, of a list.
    public func add(_ value: UInt64, _ attributes: [Attribute]) throws {
        let given = attributes.written.bytes
        try engine.told(handle) { frame in
            lunarlight_trace_counter_add(frame.lend(handle), value, given, given.count, &frame.failure)
        }
    }

    public var description: String { "Counter(\(name))" }
}

/// What is measured of each piece of work, in buckets, told by its attributes.
/// The meter keeps what it measured for as long as the meter is there.
public struct Histogram: Sendable, CustomStringConvertible {
    /// The bounds of the buckets where none are given, as OpenTelemetry has
    /// them.
    public static let defaultBounds: [Double] = [
        0, 5, 10, 25, 50, 75, 100, 250, 500, 750, 1000, 2500, 5000, 7500, 10000,
    ]

    /// The bounds OpenTelemetry's semantic conventions give a duration in
    /// seconds.
    public static let secondsBounds: [Double] = [
        0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1, 2.5, 5, 7.5, 10,
    ]

    private let handle: Handle
    public let name: String

    fileprivate init(_ handle: Handle, _ name: String) {
        self.handle = handle
        self.name = name
    }

    /// Counts `value` in the buckets of the set `attributes`, each through the
    /// redactor. A value that is no number, or is infinite, is passed over.
    public func record(_ value: Double, _ attributes: Attribute...) throws { try record(value, attributes) }

    /// The same, of a list.
    public func record(_ value: Double, _ attributes: [Attribute]) throws {
        let given = attributes.written.bytes
        try engine.told(handle) { frame in
            lunarlight_trace_histogram_record(frame.lend(handle), value, given, given.count, &frame.failure)
        }
    }

    public var description: String { "Histogram(\(name))" }
}
