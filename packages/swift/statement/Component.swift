// `LunarlightStatement`: a bank's export read, MT940, CAMT.053, CODA, a
// bank's CSV or PayPal's, over the engine of the Rust crate
// lunarlight-statement.

import CLunarlight
import Lunarlight

/// The part of the engine this module calls.
let engine = Component("statement")

/// A file that cannot be read as the format it was read as. The message names
/// a line or a limit and never content of the file.
public struct StatementError: Refusal, Equatable {
    /// The reader's name for why, such as `malformed` or `bad_amount`.
    public let kind: String
    public let message: String
    public let said: JSON?
}

/// What `work` answers, a reader's refusal as a ``StatementError``.
private func refusing<Answer>(_ work: () throws -> Answer) throws -> Answer {
    do {
        return try work()
    } catch let said as EngineError where !said.isEveryones {
        throw StatementError(kind: said.kind, message: said.message, said: said.said)
    }
}

/// The formats of statements.
public enum StatementFormat {
    /// The name of every format, in the order ``detect(_:)`` tries them.
    public static func all() throws -> [String] {
        let read = try engine.json { frame in
            lunarlight_statement_formats(&frame.buffer, &frame.failure)
        }
        return try read.needed(\.asTexts)
    }

    /// The format `file` is in, by its name, without reading the whole file,
    /// `nil` where it is in none.
    public static func detect(_ file: [UInt8]) throws -> String? {
        try engine.optional { frame in
            lunarlight_statement_detect(file, file.count, &frame.buffer, &frame.failure)
        }
    }

    /// The format `name` names, by the name it has in every language.
    ///
    /// - Throws: ``EngineError`` of kind `request` for one there is not, in
    ///   the words the crate refuses it in.
    public static func named(_ name: String) throws -> String {
        let given = Array(name.utf8)
        return try engine.text { frame in
            lunarlight_statement_format(given, given.count, &frame.buffer, &frame.failure)
        }
    }
}

/// The limits a file is read within, each the reader's own where it is `nil`.
public struct StatementLimits: Sendable, Hashable {
    /// The most bytes of a file.
    public var bytes: UInt64?
    /// The most bytes of a line.
    public var line: UInt64?
    /// The most lines.
    public var lines: UInt64?
    /// The most bytes of a field.
    public var field: UInt64?
    /// The most entries of a statement.
    public var entries: UInt64?
    /// The deepest an XML file nests.
    public var depth: UInt64?

    public init(
        bytes: UInt64? = nil, line: UInt64? = nil, lines: UInt64? = nil, field: UInt64? = nil,
        entries: UInt64? = nil, depth: UInt64? = nil
    ) {
        self.bytes = bytes
        self.line = line
        self.lines = lines
        self.field = field
        self.entries = entries
        self.depth = depth
    }

    /// Those that are set, as the engine reads them.
    fileprivate var written: JSON {
        let named = [
            ("bytes", bytes), ("line", line), ("lines", lines), ("field", field), ("entries", entries),
            ("depth", depth),
        ]
        return .object(named.compactMap { name, limit in limit.map { JSON.Member(name, .whole($0)) } })
    }
}

/// What a file is read with, checked when it is made.
public struct StatementOptions: Sendable, Hashable, CustomStringConvertible {
    fileprivate let written: [UInt8]

    /// The options of a file read in `year`, which settles a two-digit year,
    /// as a component reads no clock; within `limits`; and as `format`, which
    /// is detected where it is `nil`.
    ///
    /// - Throws: ``EngineError`` of kind `request`, in the words the crate
    ///   refuses them in, for a year no reader reads in or a format there is
    ///   not.
    public init(year: Int, limits: StatementLimits = StatementLimits(), format: String? = nil) throws {
        var members: [JSON.Member] = [JSON.Member("year", .whole(year)), JSON.Member("limits", limits.written)]
        if let format { members.append(JSON.Member("format", .text(format))) }
        try self.init(json: JSON.object(members).bytes)
    }

    /// The options written as JSON, as a configuration writes them:
    /// `{ "year", "limits", "format" }`.
    ///
    /// - Throws: ``EngineError`` of kind `request` for what
    ///   ``init(year:limits:format:)`` refuses, and for a limit there is not.
    public init(json written: [UInt8]) throws {
        try engine.told { frame in
            lunarlight_statement_check_options(written, written.count, &frame.failure)
        }
        self.written = written
    }

    /// The options as JSON.
    public var description: String { "StatementOptions(\(String(decoding: written, as: UTF8.self)))" }
}

/// Every statement of a file, and the check of each.
public struct Statements: Sendable, Hashable {
    /// Whether a statement's opening balance and its entries add up to its
    /// closing balance.
    public enum Check: Sendable, Hashable {
        case balanced
        /// It cannot be told, and why.
        case unchecked(String)
        /// It does not add up: by how much, in the minor units of a currency.
        case unbalanced(minor: Int64, currency: String)
    }

    /// The name of the format the file was read as.
    public let format: String

    /// Each statement, in the members every language writes one with. An
    /// amount is a whole number of minor units, kept in all its digits.
    public let statements: [JSON]

    /// The check of each, in their order. A statement that does not add up
    /// is read all the same.
    public let checks: [Check]

    /// Every statement of `file`, read with `options`.
    ///
    /// - Throws: ``StatementError`` where the file cannot be read.
    public init(_ file: [UInt8], _ options: StatementOptions) throws {
        let read = try refusing {
            try engine.json { frame in
                lunarlight_statement_read(
                    file, file.count, options.written, options.written.count, &frame.buffer, &frame.failure)
            }
        }
        try self.init(read: read)
    }

    /// What the engine read: a check for each statement, so that none goes
    /// for one that was held to its balances.
    init(read: JSON) throws {
        self.format = try read.needed("format", \.asText)
        self.statements = try read.needed("statements", \.items)
        self.checks = try read.needed("checks", \.items).map { try Check($0) }
        guard checks.count == statements.count else {
            throw EngineError.broken("the engine checked another number of statements than it read")
        }
    }
}

extension Statements.Check {
    fileprivate init(_ read: JSON) throws {
        if read.asText == "balanced" {
            self = .balanced
        } else if let why = read["unchecked"]?.asText {
            self = .unchecked(why)
        } else if let difference = read["unbalanced"]?["difference"], let currency = difference["currency"]?.asText,
            case .number(let written)? = difference["minor"], let minor = Int64(written.description)
        {
            self = .unbalanced(minor: minor, currency: currency)
        } else {
            throw EngineError.broken("the engine checked a statement in words there are not")
        }
    }
}
