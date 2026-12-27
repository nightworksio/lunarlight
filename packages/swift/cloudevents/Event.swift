import CLunarlight
import Foundation
import Lunarlight

/// What an event is about.
///
/// It is shown by its kind and its length alone.
public enum EventData: Sendable, Hashable, Redacting {
    /// A value of JSON, as the text that writes it, which is passed on byte
    /// for byte.
    case json(String)
    /// A text of the media type the event says.
    case text(String)
    case bytes([UInt8])

    /// Its bytes, a text's and a value of JSON's in UTF-8, as its producer
    /// wrote them.
    public var utf8: [UInt8] {
        switch self {
        case .json(let text), .text(let text): return Array(text.utf8)
        case .bytes(let bytes): return bytes
        }
    }

    public var description: String {
        let kind: String
        switch self {
        case .json: kind = "json"
        case .text: kind = "text"
        case .bytes: kind = "bytes"
        }
        return "EventData(\(kind), \(utf8.count) bytes)"
    }

    fileprivate var written: JSON {
        switch self {
        case .json(let text): return ["json": .text(text)]
        case .text(let text): return ["text": .text(text)]
        case .bytes(let bytes): return ["base64": .text(Data(bytes).base64EncodedString())]
        }
    }

    fileprivate init(_ read: JSON) throws {
        if let text = read["json"]?.asText {
            self = .json(text)
        } else if let text = read["text"]?.asText {
            self = .text(text)
        } else if let bytes = read["base64"]?.asBase64 {
            self = .bytes(bytes)
        } else {
            throw EngineError.broken("the engine wrote an event's data as none is")
        }
    }
}

/// The value of an extension of an event.
public enum ExtensionValue: Sendable, Hashable, ExpressibleByStringLiteral, ExpressibleByIntegerLiteral,
    ExpressibleByBooleanLiteral
{
    case bool(Bool)
    case integer(Int)
    case text(String)

    public init(stringLiteral text: String) { self = .text(text) }
    public init(integerLiteral whole: Int) { self = .integer(whole) }
    public init(booleanLiteral flag: Bool) { self = .bool(flag) }

    fileprivate var written: JSON {
        switch self {
        case .bool(let flag): return .bool(flag)
        case .integer(let whole): return .whole(whole)
        case .text(let text): return .text(text)
        }
    }

    fileprivate init(_ read: JSON) throws {
        if let flag = read.asBool {
            self = .bool(flag)
        } else if let whole = read.asInt {
            self = .integer(whole)
        } else if let text = read.asText {
            self = .text(text)
        } else {
            throw EngineError.broken("the engine wrote an extension of a type none has")
        }
    }
}

/// What an event says of itself, each attribute as its producer writes it.
public struct EventAttributes: Sendable, Hashable {
    /// What tells it from every other event of its source.
    public var id: String
    /// Where it happened: a reference to a URI.
    public var source: String
    /// What happened.
    public var type: String
    /// The media type of its data. Data that is JSON need not say one.
    public var contentType: String?
    /// The schema its data is as: an absolute URI with no fragment.
    public var schema: String?
    /// The thing of its source it is about.
    public var subject: String?
    /// When it happened, as RFC 3339 writes a moment.
    public var time: String?
    /// Every extension by its name, one nobody here knows among them.
    public var extensions: [String: ExtensionValue] = [:]

    public init(
        id: String, source: String, type: String, contentType: String? = nil, schema: String? = nil,
        subject: String? = nil, time: String? = nil
    ) {
        self.id = id
        self.source = source
        self.type = type
        self.contentType = contentType
        self.schema = schema
        self.subject = subject
        self.time = time
    }

    fileprivate func written(_ data: EventData?) -> JSON {
        var members: [JSON.Member] = [
            JSON.Member("id", .text(id)), JSON.Member("source", .text(source)), JSON.Member("type", .text(type)),
        ]
        let optional = [
            ("datacontenttype", contentType), ("dataschema", schema), ("subject", subject), ("time", time),
        ]
        for (name, text) in optional {
            if let text { members.append(JSON.Member(name, .text(text))) }
        }
        if !extensions.isEmpty {
            let written = extensions.sorted { $0.key < $1.key }.map { JSON.Member($0.key, $0.value.written) }
            members.append(JSON.Member("extensions", .object(written)))
        }
        if let data { members.append(JSON.Member("data", data.written)) }
        return .object(members)
    }
}

/// An event of CloudEvents 1.0, each of its attributes held to the
/// specification's rule for it, so one there is can be written.
///
/// It is shown by its id, its type, the names of its extensions and what its
/// data is, and no value beside the first two: a source and an extension may
/// hold a login, and the data anything.
public struct Event: Sendable, Hashable, Redacting {
    /// The version of the specification an event is written as.
    public static let specVersion = "1.0"

    public let attributes: EventAttributes
    public let data: EventData?

    /// The event of `attributes` that is about `data`.
    ///
    /// - Throws: ``EventError`` for an attribute that is not to its rule, and
    ///   for data that is not of its media type.
    public init(_ attributes: EventAttributes, _ data: EventData? = nil) throws {
        let given = attributes.written(data).bytes
        let read = try refusing {
            try engine.json { frame in
                lunarlight_cloudevents_checked(given, given.count, &frame.buffer, &frame.failure)
            }
        }
        try self.init(read: read)
    }

    /// The event the engine wrote.
    init(read: JSON) throws {
        var attributes = EventAttributes(
            id: try read.needed("id", \.asText), source: try read.needed("source", \.asText),
            type: try read.needed("type", \.asText),
            contentType: try read.omissible("datacontenttype", \.asText),
            schema: try read.omissible("dataschema", \.asText), subject: try read.omissible("subject", \.asText),
            time: try read.omissible("time", \.asText))
        for member in try read.omissible("extensions", \.members) ?? [] {
            attributes.extensions[member.name] = try ExtensionValue(member.value)
        }
        self.attributes = attributes
        self.data = try read["data"].map { try EventData($0) }
    }

    /// The event as the engine reads one.
    var written: JSON { attributes.written(data) }

    public var description: String {
        let names = attributes.extensions.keys.sorted().joined(separator: " ")
        let about = data?.description ?? "no data"
        return "Event(id: \(attributes.id), type: \(attributes.type), extensions: [\(names)], \(about))"
    }
}
