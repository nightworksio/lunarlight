import CLunarlight
import Lunarlight

/// What the services of a trace keep of their own, each under a key of its
/// own, as a tracestate carries it.
///
/// It is shown by its keys alone, as a value is another service's.
public struct TraceState: Sendable, Hashable, Redacting {
    /// What one service keeps. It is shown by its key alone.
    public struct Member: Sendable, Hashable, Redacting {
        public let key: String
        public let value: String

        public init(_ key: String, _ value: String) {
            self.key = key
            self.value = value
        }

        public var description: String { "Member(\(key))" }
    }

    /// Each member, in order.
    public let members: [Member]

    /// The state of `members`, in order.
    public init(_ members: [Member] = []) { self.members = members }

    /// The state the values of each tracestate header say, in order.
    ///
    /// - Throws: ``TraceStateError`` for a member that cannot be read, a key
    ///   given twice, or more than ``TraceNames/mostMembers``.
    public init(reading values: [String]) throws {
        let given = JSON.texts(values).bytes
        let read = try refusing {
            try engine.json { frame in
                lunarlight_trace_tracestate(given, given.count, &frame.buffer, &frame.failure)
            }
        }
        try self.init(read: read)
    }

    /// The state whose members the engine wrote.
    init(read: JSON) throws {
        self.members = try read.needed("members", \.asPairs).map { Member($0.name, $0.value) }
    }

    /// The state as its header carries it.
    public var header: String { members.map { "\($0.key)=\($0.value)" }.joined(separator: ",") }

    public var description: String { "TraceState(\(members.map(\.key).joined(separator: ",")))" }
}

/// Where a span stands: the trace it is a part of, its own id, whether the
/// trace is sampled, whether it is another service's, read from a request, and
/// what the services of the trace keep of their own.
public struct SpanContext: Sendable, Hashable, CustomStringConvertible {
    public let traceID: String
    public let spanID: String
    public let isSampled: Bool
    public let isRemote: Bool
    public let state: TraceState

    public init(
        traceID: String, spanID: String, isSampled: Bool, isRemote: Bool = false, state: TraceState = TraceState()
    ) {
        self.traceID = traceID
        self.spanID = spanID
        self.isSampled = isSampled
        self.isRemote = isRemote
        self.state = state
    }

    /// The context a traceparent says, another service's: the space and the
    /// tab around it are passed over.
    ///
    /// - Throws: ``TraceparentError`` for one not of the form W3C Trace
    ///   Context writes it in, of the version ff, of version 00 with more
    ///   after its flags, or naming a trace or a parent that is all zero.
    public init(traceparent text: String) throws {
        let given = Array(text.utf8)
        let read = try refusing {
            try engine.json { frame in
                lunarlight_trace_traceparent(given, given.count, &frame.buffer, &frame.failure)
            }
        }
        try self.init(parent: read)
    }

    /// The context of the traceparent the engine read.
    init(parent read: JSON) throws {
        self.init(
            traceID: try read.needed("trace_id", \.asText), spanID: try read.needed("parent_id", \.asText),
            isSampled: try read.needed("sampled", \.asBool), isRemote: true)
    }

    /// The context the engine wrote.
    init(read: JSON) throws {
        self.init(
            traceID: try read.needed("trace_id", \.asText), spanID: try read.needed("span_id", \.asText),
            isSampled: try read.needed("sampled", \.asBool), isRemote: try read.needed("remote", \.asBool),
            state: try TraceState(read: read))
    }

    /// The context a request was sent with, its headers in the order they
    /// came: `nil` where it carries no traceparent, more than one, or one that
    /// cannot be read.
    public static func received(_ headers: [HeaderField]) throws -> SpanContext? {
        let given = traced(headers).bytes
        let read = try engine.json { frame in
            lunarlight_trace_received(given, given.count, &frame.buffer, &frame.failure)
        }
        return try read.unlessNull.map { try SpanContext(read: $0) }
    }

    /// Its traceparent, of version 00.
    public var traceparent: String { "00-\(traceID)-\(spanID)-\(isSampled ? "01" : "00")" }

    /// The context as the engine reads one back.
    var handed: JSON {
        ["traceparent": .text(traceparent), "tracestate": .text(state.header), "remote": .bool(isRemote)]
    }

    /// The headers a request carries it on to the service it is sent to in:
    /// its traceparent, and its tracestate where it holds a member.
    public func carried() throws -> [HeaderField] {
        let given = handed.bytes
        let read = try refusing {
            try engine.json { frame in
                lunarlight_trace_carried(given, given.count, &frame.buffer, &frame.failure)
            }
        }
        return try read.needed(\.asHeaders)
    }

    /// The traceparent.
    public var description: String { traceparent }
}
