import CLunarlight
import Foundation
import Lunarlight

/// How much of what somebody else sent is read.
public struct EventLimits: Sendable, Hashable {
    /// The most bytes of a document, or of a message with its attributes.
    public var bytes: Int
    /// The deepest its JSON nests.
    public var depth: Int
    /// The most extensions of one event.
    public var extensions: Int
    /// The most events of a batch.
    public var events: Int

    /// The crate's own limits, but for those that are given: 1 MiB, 128
    /// levels, 64 extensions and 1000 events.
    public init(bytes: Int = 1 << 20, depth: Int = 128, extensions: Int = 64, events: Int = 1000) {
        self.bytes = bytes
        self.depth = depth
        self.extensions = extensions
        self.events = events
    }

    /// The limits as the engine reads them, one below none as none.
    fileprivate var written: JSON {
        [
            "bytes": .whole(max(bytes, 0)), "depth": .whole(max(depth, 0)),
            "extensions": .whole(max(extensions, 0)), "events": .whole(max(events, 0)),
        ]
    }
}

/// The headers and the body that carry events, for a request or a response
/// alike.
///
/// It is shown by the names of its headers and the length of its body.
public struct EventMessage: Sendable, Hashable, Redacting {
    /// The media type of one event in JSON.
    public static let eventJSON = "application/cloudevents+json"
    /// The media type of a batch of events in JSON.
    public static let batchJSON = "application/cloudevents-batch+json"
    /// What the header of an attribute starts with.
    public static let headerPrefix = "ce-"

    /// How a message carries events.
    public enum Mode: String, Sendable, CaseIterable {
        /// One event, its attributes in headers and its data the body.
        case binary
        /// One event, whole in the body as a document.
        case structured
        /// Any number of events, in the body as one document. A sender uses
        /// it only where its receiver asked for it.
        case batched
    }

    public var headers: [HeaderField]
    public var body: [UInt8]

    public init(headers: [HeaderField], body: [UInt8]) {
        self.headers = headers
        self.body = body
    }

    /// The message that carries `event`, in the binary or the structured mode.
    ///
    /// - Throws: ``EventError``: in the binary mode, of kind `mode` for data
    ///   whose media type is an event format's, which would be read as the
    ///   event, and of kind `charset` for data that is a text whose media type
    ///   names a character encoding other than UTF-8.
    public init(_ event: Event, isBinary: Bool = true) throws {
        try self.init(isBinary ? .binary : .structured, [event])
    }

    /// The message that carries `events` in the batched mode.
    public init(batch events: [Event]) throws { try self.init(.batched, events) }

    private init(_ mode: Mode, _ events: [Event]) throws {
        let named = Array(mode.rawValue.utf8)
        let given = JSON.list(events.map(\.written)).bytes
        let read = try refusing {
            try engine.json { frame in
                lunarlight_cloudevents_message(
                    named, named.count, given, given.count, &frame.buffer, &frame.failure)
            }
        }
        try self.init(read: read)
    }

    /// The message the engine wrote.
    init(read: JSON) throws {
        self.init(headers: try read.needed("headers", \.asHeaders), body: try read.needed("body", \.asBase64))
    }

    /// The names of the headers, and the length of the body.
    public var description: String {
        "EventMessage(\(headers.map(\.name).joined(separator: " ")), \(body.count) bytes)"
    }

    /// The events the message carries, in whichever mode it is, read within
    /// `limits`, and that mode.
    ///
    /// A header that is none of an event's is passed over and never handed to
    /// the engine, since it may hold a credential.
    ///
    /// - Throws: ``EventError`` for what is no event and what is past a
    ///   limit.
    public func events(within limits: EventLimits = EventLimits()) throws -> (mode: Mode, events: [Event]) {
        let own = headers.filter { header in
            let name = header.name.lowercased()
            return name == "content-type" || name.hasPrefix(EventMessage.headerPrefix)
        }
        let given = JSON.list(own.map { [.text($0.name), .text($0.value)] }).bytes
        let bounds = limits.written.bytes
        let read = try refusing {
            try engine.json { frame in
                lunarlight_cloudevents_received(
                    given, given.count, body, body.count, bounds, bounds.count, &frame.buffer, &frame.failure)
            }
        }
        return try EventMessage.events(read)
    }

    /// The mode and the events the engine read.
    static func events(_ read: JSON) throws -> (mode: Mode, events: [Event]) {
        let mode = try read.needed("mode") { $0.asOne(of: Mode.self) }
        return (mode, try read.needed("events", \.items).map { try Event(read: $0) })
    }
}

extension Event {
    /// The event `document` writes in JSON, read within `limits`.
    ///
    /// - Throws: ``EventError``.
    public init(json document: [UInt8], within limits: EventLimits = EventLimits()) throws {
        let message = EventMessage(headers: [HeaderField("content-type", EventMessage.eventJSON)], body: document)
        guard let event = try message.events(within: limits).events.first else {
            throw EngineError.broken("the engine read a document and answers no event")
        }
        self = event
    }

    /// The events of the batch `document` writes in JSON, in their order,
    /// read within `limits`, whole or not at all.
    ///
    /// - Throws: ``EventError``.
    public static func batch(json document: [UInt8], within limits: EventLimits = EventLimits()) throws -> [Event] {
        let message = EventMessage(headers: [HeaderField("content-type", EventMessage.batchJSON)], body: document)
        return try message.events(within: limits).events
    }

    /// What is answered for each event of the batch `document` writes in JSON,
    /// in their order, read within `limits`: the event, or why it is none. One
    /// that is none costs no other.
    ///
    /// - Throws: ``EventError`` where there is no batch to read events from, as
    ///   the document is too large, no JSON around its events or no array, or
    ///   has more events than the limits allow.
    public static func each(
        ofBatch document: [UInt8], within limits: EventLimits = EventLimits()
    ) throws -> [Result<Event, EventError>] {
        let bounds = limits.written.bytes
        let read = try refusing {
            try engine.json { frame in
                lunarlight_cloudevents_each(
                    document, document.count, bounds, bounds.count, &frame.buffer, &frame.failure)
            }
        }
        return try read.needed("events", \.items).map { one -> Result<Event, EventError> in
            if let event = one["event"] { return .success(try Event(read: event)) }
            let refused = try one.member("refused")
            return .failure(
                try EventError(
                    try refused.needed("kind", \.asText), try refused.needed("message", \.asText),
                    detail: try refused.member("detail"), said: nil))
        }
    }

    /// The event as a JSON document, compact.
    ///
    /// - Throws: ``EventError``.
    public func json() throws -> [UInt8] { try EventMessage(self, isBinary: false).body }

    /// `events` as the JSON document of a batch.
    ///
    /// - Throws: ``EventError``.
    public static func json(batch events: [Event]) throws -> [UInt8] { try EventMessage(batch: events).body }
}
