import CLunarlight
import Lunarlight

/// A range of bytes a request asks for, each counted from 0.
public enum ByteRange: Sendable, Hashable, CustomStringConvertible {
    /// Every byte from this one on.
    case from(UInt64)
    /// The bytes from the first to the last, both among them.
    case bytes(ClosedRange<UInt64>)
    /// The last this many bytes.
    case last(UInt64)

    /// The most ranges one `Range` is read with.
    public static let most = 100

    /// The range as a `Range` writes it: `0-99`, `100-` or `-500`.
    public var description: String {
        switch self {
        case .from(let first): return "\(first)-"
        case .bytes(let span): return "\(span.lowerBound)-\(span.upperBound)"
        case .last(let length): return "-\(length)"
        }
    }

    private var written: JSON {
        switch self {
        case .from(let first): return ["first": .text(String(first))]
        case .bytes(let span):
            return ["first": .text(String(span.lowerBound)), "last": .text(String(span.upperBound))]
        case .last(let length): return ["suffix": .text(String(length))]
        }
    }

    /// The value of the `Range` that asks for this range alone.
    ///
    /// - Throws: As ``header(_:)``.
    public func header() throws -> String { try ByteRange.header([self]) }

    /// The value of the `Range` that asks for `ranges`: `bytes=0-99, 200-`.
    ///
    /// - Throws: ``EngineError`` of kind `request` where there are none or more
    ///   than ``most``, and for the last 0 bytes, which asks for nothing.
    public static func header(_ ranges: [ByteRange]) throws -> String {
        let given = JSON.list(ranges.map(\.written)).bytes
        return try engine.text { frame in
            lunarlight_http_write_range(given, given.count, &frame.buffer, &frame.failure)
        }
    }

    /// The ranges the value of a `Range` asks for, in order.
    ///
    /// - Throws: ``ByteRangeError``.
    public static func read(_ header: String) throws -> [ByteRange] {
        let given = Array(header.utf8)
        let read = try reading {
            try engine.json { frame in
                lunarlight_http_read_range(given, given.count, &frame.buffer, &frame.failure)
            }
        }
        return try ByteRange.each(read)
    }

    /// The ranges the engine read.
    static func each(_ read: JSON) throws -> [ByteRange] {
        try read.needed("ranges", \.items).map { try ByteRange($0) }
    }

    /// Each of the three is null where the range has none: a last byte that
    /// cannot be read is not taken for a range that has no end.
    private init(_ read: JSON) throws {
        let first = try read.nullable("first", \.asDigits)
        let last = try read.nullable("last", \.asDigits)
        let suffix = try read.nullable("suffix", \.asDigits)
        switch (first, last, suffix) {
        case (let first?, let last?, nil) where first <= last: self = .bytes(first...last)
        case (let first?, nil, nil): self = .from(first)
        case (nil, nil, let length?): self = .last(length)
        default: throw EngineError.broken("the engine read a range that is none")
        }
    }
}

/// What a `Content-Range` says: the part an answer holds of a whole, and the
/// whole's length where it is known.
public struct ContentRange: Sendable, Hashable, CustomStringConvertible {
    /// The first byte and the last, both in the part; `nil` in a `416`, which
    /// holds none.
    public let part: ClosedRange<UInt64>?
    /// The whole's length, `nil` where it is not known.
    public let complete: UInt64?
    /// The range as a `Content-Range` writes it: `bytes 0-99/1000`.
    public let description: String

    /// The value `header` of a `Content-Range`, read.
    ///
    /// - Throws: ``ByteRangeError``.
    public init(_ header: String) throws {
        let given = Array(header.utf8)
        let read = try reading {
            try engine.json { frame in
                lunarlight_http_read_content_range(given, given.count, &frame.buffer, &frame.failure)
            }
        }
        try self.init(read: read)
    }

    /// What the engine read.
    init(read: JSON) throws {
        self.part = try span(read)
        self.complete = try read.nullable("complete", \.asDigits)
        self.description = try read.needed("written", \.asText)
    }

    /// Holds an answer of `status` and `headers` to what was asked: the part
    /// it is, or `nil` for the whole, which is asked for by asking for no
    /// range.
    ///
    /// Only its `Content-Range` is handed to the engine: another header may
    /// hold a credential.
    ///
    /// - Throws: ``PartError`` where it is not what was asked for, whatever its
    ///   body: none of it is to be used as the part.
    public static func received(
        _ asked: ByteRange?, status: UInt16, headers: [HeaderField]
    ) throws -> ContentRange? {
        let sent = asked.map { JSON.text("bytes=\($0)") } ?? JSON.null
        let came: JSON = [
            "asked": sent, "status": .whole(status), "headers": named("content-range", headers),
        ]
        let given = came.bytes
        let read: JSON
        do {
            read = try engine.json { frame in
                lunarlight_http_received_range(given, given.count, &frame.buffer, &frame.failure)
            }
        } catch let said as EngineError {
            guard let reason = PartError.Reason(rawValue: said.kind) else { throw said }
            throw PartError(reason: reason, message: said.message, said: said.said)
        }
        return read.asText == "whole" ? nil : try ContentRange(read: read)
    }
}

/// How a server answers a request for a range of a whole of known length.
public struct RangeAnswer: Sendable, Hashable {
    /// `200`, `206` or `416`.
    public let status: UInt16
    /// The `Content-Range` it is answered with, where it has one.
    public let contentRange: String?
    /// The bytes that are answered: `nil` for the whole, and for none in a
    /// `416`.
    public let part: ClosedRange<UInt64>?

    /// The answer to a request made with `method` and `headers` for a whole of
    /// `length` bytes. An `If-Range` is the caller's to weigh first.
    public init(method: String, headers: [HeaderField], length: UInt64) throws {
        let request: JSON = [
            "method": .text(method), "headers": named("range", headers), "length": .text(String(length)),
        ]
        let given = request.bytes
        let read = try engine.json { frame in
            lunarlight_http_answer_range(given, given.count, &frame.buffer, &frame.failure)
        }
        try self.init(read: read)
    }

    /// The answer the engine gave.
    init(read: JSON) throws {
        self.status = try read.needed("status") { $0.asInt.flatMap { UInt16(exactly: $0) } }
        self.contentRange = try read.nullable("content_range", \.asText)
        self.part = try read.member("part").unlessNull.map { part in
            guard let found = try span(part) else { throw EngineError.broken("the engine answered a part of no bytes") }
            return found
        }
    }
}

/// The part the engine wrote by its first byte and its last, `nil` where both
/// are null.
private func span(_ read: JSON) throws -> ClosedRange<UInt64>? {
    let first = try read.nullable("first", \.asDigits)
    let last = try read.nullable("last", \.asDigits)
    if first == nil, last == nil { return nil }
    guard let first, let last, first <= last else {
        throw EngineError.broken("the engine answered a part without both its ends")
    }
    return first...last
}

/// The headers of `headers` called `name`, which is in small letters, as the
/// engine reads them.
private func named(_ name: String, _ headers: [HeaderField]) -> JSON {
    .list(headers.filter { $0.name.lowercased() == name }.map { [.text($0.name), .text($0.value)] })
}
