// `LunarlightCloudEvents`: an event as CloudEvents 1.0 writes one, in JSON,
// as a batch in JSON and over HTTP, over the engine of the Rust crate
// lunarlight-cloudevents.
//
// The trace an event is a part of is in its extensions `traceparent` and
// `tracestate`, texts as the headers of those names carry them.

import Lunarlight

/// The part of the engine this module calls.
let engine = Component("cloudevents")

/// Why something is no event of CloudEvents 1.0. It holds no value.
public struct EventError: Refusal, Equatable {
    /// Why, by the name every language shares, such as `missing` or `uri`.
    public let kind: String
    public let message: String
    /// The attribute it is about, where it is about one whose name can be
    /// given.
    public let attribute: String?
    /// The place in its batch of the event it is about, the first being 0.
    public let event: Int?
    public let said: JSON?
}

/// What `work` answers, a refusal of the engine's as an ``EventError``.
func refusing<Answer>(_ work: () throws -> Answer) throws -> Answer {
    do {
        return try work()
    } catch let said as EngineError where !said.isEveryones {
        throw EventError(
            kind: said.kind, message: said.message, attribute: try said.detail.omissible("attribute", \.asText),
            event: try said.detail.omissible("event", \.asInt), said: said.said)
    }
}
