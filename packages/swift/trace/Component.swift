// `LunarlightTrace`: traces, metrics and logs as OpenTelemetry carries them,
// each text through a redactor first, so that nothing a service says of its
// work carries a credential, over the engine of the Rust crate
// lunarlight-trace.
//
// Nothing is sent on its own: what is held is taken as an `Export`, which the
// caller's client sends.

import CLunarlight
import Lunarlight

/// The part of the engine this module calls.
let engine = Component("trace")

/// The names and the bounds of what is written.
public enum TraceNames {
    /// The header a trace is carried on in.
    public static let traceparent = "traceparent"
    /// The header that carries what the services of a trace keep of their
    /// own.
    public static let tracestate = "tracestate"
    /// The most members a tracestate holds.
    public static let mostMembers = 32
    /// The most bytes of a collector's answer that are read.
    public static let mostAnswerBytes = 65_536
    /// The attribute a point is counted under once a metric holds as many
    /// sets of attributes as its limits allow.
    public static let overflow = "otel.metric.overflow"
    /// The attribute of the resource that names the service.
    public static let service = "service.name"
    /// The scope everything is written under, unless another is given.
    public static let scope = "lunarlight-trace"
}

/// A traceparent that cannot be read.
public struct TraceparentError: Refusal, Equatable {
    static let kinds: Set<String> = [
        "malformed", "forbidden_version", "trailing", "zero_trace_id", "zero_parent_id",
    ]

    /// `malformed`, `forbidden_version`, `trailing`, `zero_trace_id` or
    /// `zero_parent_id`.
    public let kind: String
    public let message: String
    public let said: JSON?
}

/// A tracestate that cannot be read.
public struct TraceStateError: Refusal, Equatable {
    static let kinds: Set<String> = ["member", "key", "value", "repeated", "too_many"]

    /// `member`, `key`, `value`, `repeated` or `too_many`.
    public let kind: String
    public let message: String
    public let said: JSON?
}

/// Records the collector did not take, which are counted as failed and not
/// sent again. The message never names the collector's address.
public struct ExportError: Refusal, Equatable {
    /// `unanswered`, `refused` or `failed`.
    public let kind: String
    public let message: String
    /// How many records were lost.
    public let records: Int
    /// Whether the next request may fare better.
    public let mayPass: Bool
    /// The status the collector answered with, `nil` where it did not answer.
    public let status: Int?
    public let said: JSON?

    /// The refusal `said` is, `nil` where it is about no records.
    init?(_ said: EngineError) throws {
        guard let records = try said.detail.omissible("records", \.asInt) else { return nil }
        self.kind = said.kind
        self.message = said.message
        self.records = records
        self.mayPass = try said.detail.needed("may_pass", \.asBool)
        self.status = try said.detail.omissible("status", \.asInt)
        self.said = said.said
    }
}

/// What `work` answers, a refusal of the engine's as this module's error that
/// it is.
func refusing<Answer>(_ work: () throws -> Answer) throws -> Answer {
    do {
        return try work()
    } catch let said as EngineError {
        if TraceparentError.kinds.contains(said.kind) {
            throw TraceparentError(kind: said.kind, message: said.message, said: said.said)
        }
        if TraceStateError.kinds.contains(said.kind) {
            throw TraceStateError(kind: said.kind, message: said.message, said: said.said)
        }
        if let refusal = try ExportError(said) { throw refusal }
        throw said
    }
}

/// `headers` as the engine reads them. A trace's own two alone are handed over:
/// another may hold a credential.
func traced(_ headers: [HeaderField]) -> JSON {
    let own = headers.filter { header in
        let name = header.name.lowercased()
        return name == TraceNames.traceparent || name == TraceNames.tracestate
    }
    return .list(own.map { [.text($0.name), .text($0.value)] })
}
