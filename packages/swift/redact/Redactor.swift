import CLunarlight
import Lunarlight
import LunarlightSecret

/// How many things each rule took out, by the rule's name.
public typealias RedactReport = ByName<Int>

/// A redactor, made once from its rules and asked of every text, value and
/// stream.
public struct Redactor: Sendable, CustomStringConvertible {
    /// How many values a redactor reads of one JSON value, the value itself
    /// included, before it refuses it.
    public static let mostValues = 1_000_000

    /// The longest line, in bytes, a stream reads whole unless it is told
    /// another: a credential in a longer one is redacted where it falls
    /// within one window.
    public static let longestLine = 65_536

    /// What a redactor answers of a text.
    public struct Redacted: Sendable, Hashable {
        /// The text without what the rules match.
        public let text: String
        /// What each rule took.
        public let report: RedactReport
    }

    /// A secret found in a text: the rule that found it and where it starts,
    /// and nothing of the secret. It may be printed and logged.
    public struct Sighting: Sendable, Hashable {
        /// The rule, as a report names it: `known:SMTP_PASSWORD` or
        /// `shape:jwt`.
        public let rule: String
        /// The byte of the text's UTF-8 it starts at.
        public let offset: Int
        /// The line that is on, from 1.
        public let line: Int
    }

    package let handle: Handle

    init(_ handle: Handle) { self.handle = handle }

    /// The redactor of `rules`.
    ///
    /// - Throws: ``RedactError`` for rules that cannot be made.
    public init(_ rules: RedactRules = RedactRules()) throws {
        var secrets: [Secret] = []
        let given = rules.written(into: &secrets).bytes
        let credentials = secrets.credentials
        self.handle = try refusing {
            try engine.made(freedBy: lunarlight_redactor_free) { frame in
                let listed = try frame.lend(credentials)
                return lunarlight_redactor_new(
                    given, given.count, listed.start, listed.count, &frame.handle, &frame.failure)
            }
        }
    }

    /// The name of each known value this looks for nowhere, as it is shorter than
    /// ``RedactRules/shortestKnown`` says: `nil` for one without a name, and
    /// never a value. Each is shown wherever it is written, so a caller that
    /// finds any here warns of it, or refuses to go on.
    public func leftOut() throws -> [String?] {
        let read = try engine.json(handle) { frame in
            lunarlight_redactor_left_out(frame.lend(handle), &frame.buffer, &frame.failure)
        }
        guard let names = read.items else { throw EngineError.broken("the engine answered no list of names") }
        return names.map(\.asText)
    }

    /// `text` without what the rules match, and what each rule took.
    public func redact(_ text: String) throws -> Redacted {
        let given = Array(text.utf8)
        let read = try engine.json(handle) { frame in
            lunarlight_redactor_text(
                frame.lend(handle), given, given.count, &frame.buffer, &frame.failure)
        }
        return try Redacted(read)
    }

    /// Each of `texts` as `redact(_:)` answers it, with one crossing into the
    /// engine for all of them.
    public func redact(_ texts: [String]) throws -> [Redacted] {
        let given = JSON.texts(texts).bytes
        let read = try engine.json(handle) { frame in
            lunarlight_redactor_texts(
                frame.lend(handle), given, given.count, &frame.buffer, &frame.failure)
        }
        return try Redacted.each(read, of: texts.count)
    }

    /// The JSON value `json` writes without what the rules match, written as
    /// JSON, and what each rule took.
    ///
    /// - Throws: ``RedactError`` of kind `too_many` for a value that holds
    ///   more than ``mostValues`` values.
    public func redact(json: [UInt8]) throws -> (json: [UInt8], report: RedactReport) {
        let answered = try refusing {
            try engine.run(handle) { frame -> [UInt8] in
                try frame.done(
                    lunarlight_redactor_value(
                        frame.lend(handle), json, json.count, &frame.buffer, &frame.failure))
                return try frame.takeWhole()
            }
        }
        // The value is taken as it is written: it may hold a million others,
        // which the caller may never read.
        var reader = JSONReader(answered)
        let parts = try reader.slices()
        guard let value = parts.first(where: { $0.name == "value" })?.value,
            let report = parts.first(where: { $0.name == "report" })?.value
        else { throw EngineError.broken("the engine redacted a value, and answers none") }
        return (value, try counted(try JSON(reading: report)))
    }

    /// `value` without what the rules match, and what each rule took.
    ///
    /// - Throws: What ``redact(json:)`` throws.
    public func redact(value: JSON) throws -> (value: JSON, report: RedactReport) {
        let (json, report) = try redact(json: value.bytes)
        return (try JSON(reading: json), report)
    }

    /// What `redact(_:)` takes out of `text`: what each marker it writes
    /// stands for, in their order.
    public func taken(from text: String) throws -> [Secret] {
        let given = Array(text.utf8)
        let list = try engine.made(handle, freedBy: lunarlight_secret_list_free) { frame in
            lunarlight_redactor_taken(
                frame.lend(handle), given, given.count, &frame.handle, &frame.failure)
        }
        return try Secret.values(handedOver: list).map { Secret($0) }
    }

    /// Every secret the rules find in `text`, in the order they stand, told
    /// without a part of it, so a check that refuses a recording or a log
    /// says what leaked and may be read by anyone.
    public func scan(_ text: String) throws -> [Sighting] {
        let given = Array(text.utf8)
        let read = try engine.json(handle) { frame in
            lunarlight_redactor_scan(
                frame.lend(handle), given, given.count, &frame.buffer, &frame.failure)
        }
        return try Sighting.each(read)
    }

    /// A stream, which reads lines of up to `longestLine` bytes whole.
    public func stream(longestLine: Int = Redactor.longestLine) throws -> RedactorStream {
        let made = try engine.made(handle, freedBy: lunarlight_stream_free) { frame in
            var longest = max(longestLine, 0)
            return lunarlight_redactor_stream(frame.lend(handle), &longest, &frame.handle, &frame.failure)
        }
        return RedactorStream(made)
    }

    public var description: String { "Redactor" }
}

extension Redactor.Redacted {
    init(_ read: JSON) throws {
        self.text = try read.needed("text", \.asText)
        self.report = try counted(try read.member("report"))
    }

    /// Each of the `count` texts that were handed over: with one fewer, each
    /// after it would stand for another text than it was made of.
    static func each(_ read: JSON, of count: Int) throws -> [Self] {
        let answered = try read.needed(\.items)
        guard answered.count == count else {
            throw EngineError.broken("the engine answered another number of texts than it was handed")
        }
        return try answered.map { try Self($0) }
    }
}

extension Redactor.Sighting {
    /// The secrets the engine found: a list, which is empty for a clean text
    /// alone.
    static func each(_ read: JSON) throws -> [Self] {
        try read.needed(\.items).map { one in
            Self(
                rule: try one.needed("rule", \.asText), offset: try one.needed("offset", \.asInt),
                line: try one.needed("line", \.asInt))
        }
    }
}

/// A report as the engine writes one.
func counted(_ read: JSON) throws -> RedactReport {
    var report: RedactReport = [:]
    for member in try read.needed(\.members) { report[member.name] = try member.value.needed(\.asInt) }
    return report
}

/// A chunked scrubber of bytes, which answers as
/// a ``Redactor`` does of a text, wherever its input is cut.
///
/// Its pieces are pushed in their order: it is `Sendable`, and what two tasks
/// push at once goes in whichever order they come.
public struct RedactorStream: Sendable, CustomStringConvertible {
    private let handle: Handle

    init(_ handle: Handle) { self.handle = handle }

    /// The redacted bytes of `piece` and those before it that no later piece
    /// can change.
    public func push(_ piece: [UInt8]) throws -> [UInt8] {
        try engine.run(handle) { frame in
            try frame.done(
                lunarlight_stream_push(
                    frame.lend(handle), piece, piece.count, &frame.buffer, &frame.failure))
            return try frame.takeWhole()
        }
    }

    /// The rest of the redacted bytes.
    public func finish() throws -> [UInt8] {
        try engine.run(handle) { frame in
            try frame.done(lunarlight_stream_finish(frame.lend(handle), &frame.buffer, &frame.failure))
            return try frame.takeWhole()
        }
    }

    /// What was removed so far, by rule.
    public func report() throws -> RedactReport {
        try counted(try engine.json(handle) { lunarlight_stream_report($0.lend(handle), &$0.buffer, &$0.failure) })
    }

    public var description: String { "RedactorStream" }
}
