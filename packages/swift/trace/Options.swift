import Foundation
import Lunarlight

/// How much is kept.
public struct TraceLimits: Sendable, Hashable {
    /// How many records are held.
    public var records: Int
    /// How many go in one export.
    public var batch: Int
    /// How many attributes each keeps.
    public var attributes: Int
    /// How long a text is kept, in bytes.
    public var value: Int
    /// How long a record waits before it is due to be sent.
    public var wait: Duration
    /// How many sets of attributes a metric keeps.
    public var series: Int
    /// How many bytes the records held take together.
    public var bytes: Int

    /// The crate's own limits, but for those that are given.
    public init(
        records: Int = 2048, batch: Int = 512, attributes: Int = 128, value: Int = 4096, wait: Duration = .seconds(5),
        series: Int = 2000, bytes: Int = 8 << 20
    ) {
        self.records = records
        self.batch = batch
        self.attributes = attributes
        self.value = value
        self.wait = wait
        self.series = series
        self.bytes = bytes
    }

    fileprivate var written: JSON {
        [
            "records": .whole(records), "batch": .whole(batch), "attributes": .whole(attributes),
            "value": .whole(value), "series": .whole(series), "bytes": .whole(bytes),
            "wait_ms": .whole(wait.wholeMillis),
        ]
    }

    /// How many batches `held` records are.
    func rounds(_ held: Int) -> Int {
        let whole = max(batch, 1)
        return held / whole + (held % whole == 0 ? 0 : 1)
    }
}

/// What a ``Tracer``, a ``Meter`` and a ``TraceLogger`` are made with.
public struct TraceOptions: Sendable {
    /// The library that writes what is kept, and its version.
    public struct Scope: Sendable, Hashable {
        public var name: String
        public var version: String?

        public init(_ name: String, version: String? = nil) {
            self.name = name
            self.version = version
        }
    }

    /// The attributes of the resource, beside the service's name.
    public var resource: [Attribute] = []
    public var limits = TraceLimits()
    /// ``TraceNames/scope``, where it is `nil`.
    public var scope: Scope?
    /// Whether a tracer begins a trace of its own for every request, which is
    /// a tracer's alone: a meter and a logger refuse it.
    public var isRestarting = false
    /// Tells the time, of which the milliseconds are read. What reads it is
    /// refused, of kind `request`, where it is before the year -9999 or past
    /// the year 9999.
    public var clock: @Sendable () -> Date = { Date() }
    /// Answers so many random bytes, which a span's ids are drawn from, `nil`
    /// where it has none.
    public var random: @Sendable (Int) -> [UInt8]? = { count in
        var system = SystemRandomNumberGenerator()
        return (0..<count).map { _ in UInt8.random(in: .min ... .max, using: &system) }
    }

    public init() {}

    /// What the engine is told of `service` before it starts.
    func described(_ service: String, _ more: [JSON.Member] = []) -> JSON {
        var members: [JSON.Member] = [
            JSON.Member("service", .text(service)), JSON.Member("resource", resource.written),
            JSON.Member("limits", limits.written),
        ]
        if let scope {
            let named: JSON = ["name": .text(scope.name), "version": .optional(scope.version)]
            members.append(JSON.Member("scope", named))
        }
        if isRestarting { members.append(JSON.Member("restarting", .bool(true))) }
        return .object(members + more)
    }
}

/// What came of what was kept so far.
public struct TraceCounts: Sendable, Hashable {
    /// Ended and kept.
    public let ended: Int
    /// Dropped, as the queue was full.
    public let dropped: Int
    /// Not begun, as there were no random bytes.
    public let undrawn: Int
    /// Taken by the collector.
    public let sent: Int
    /// Rejected by it.
    public let rejected: Int
    public let failed: Int

    init(_ read: JSON) throws {
        func count(_ name: String) throws -> Int {
            try read.needed(name, \.asInt)
        }
        self.ended = try count("ended")
        self.dropped = try count("dropped")
        self.undrawn = try count("undrawn")
        self.sent = try count("sent")
        self.rejected = try count("rejected")
        self.failed = try count("failed")
    }
}
