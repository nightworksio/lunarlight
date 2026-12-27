import CLunarlight
import Lunarlight

/// A number as MF2 writes one, held as its text, so that `1.0` stays `1.0`:
/// `1e3` is `1000`.
public struct MessageNumber: Sendable, Hashable, CustomStringConvertible {
    /// The number, as MF2 writes it.
    public let description: String

    fileprivate init(written: String) { self.description = written }

    /// The whole number `whole`.
    public init(_ whole: Int) { self.description = String(whole) }

    /// The number `text` writes.
    ///
    /// - Throws: ``EngineError`` of kind `request` for a text that writes no
    ///   number, or one with more digits than a message takes.
    public init(_ text: String) throws {
        let given = Array(text.utf8)
        self.description = try evaluating {
            try engine.text { frame in
                lunarlight_messageformat_number(given, given.count, &frame.buffer, &frame.failure)
            }
        }
    }
}

/// A value a message takes, and a function is given and answers.
public enum MessageValue: Sendable, Hashable {
    case text(String)
    case texts([String])
    /// A number whose spelling is kept.
    case number(MessageNumber)
    /// A number of Swift's, which has no spelling: one that is whole is
    /// written as a whole number.
    case double(Double)

    fileprivate func written() throws -> JSON {
        switch self {
        case .text(let text): return .text(text)
        case .texts(let texts): return .texts(texts)
        case .number(let number): return ["number": .text(number.description)]
        case .double(let double):
            guard let number = JSON.double(double) else {
                throw EngineError.unreadable("a message takes no number that is not finite")
            }
            // Swift spells the double 1 as `1.0`, which a message counts as
            // another number than 1, and a double that is whole says 1.
            if let whole = Int64(exactly: double), whole != 0 || double.sign == .plus { return .whole(whole) }
            return number
        }
    }

    /// The value the engine hands out.
    fileprivate init(_ read: JSON) throws {
        if let text = read.asText {
            self = .text(text)
        } else if let texts = read.asTexts {
            self = .texts(texts)
        } else if let written = read["number"]?.asText {
            self = .number(MessageNumber(written: written))
        } else {
            throw EngineError.broken("the engine handed a function a value there is not")
        }
    }
}

extension MessageValue: ExpressibleByStringLiteral, ExpressibleByIntegerLiteral {
    public init(stringLiteral text: String) { self = .text(text) }
    public init(integerLiteral whole: Int) { self = .number(MessageNumber(whole)) }
}

/// Why an application's function cannot answer: MF2's own kinds, by which the
/// message is written with an error in place of the value.
public enum FunctionError: String, Error, Sendable, CaseIterable {
    case badSelector = "bad_selector"
    case badOperand = "bad_operand"
    case badOption = "bad_option"
    case badVariantKey = "bad_variant_key"
    case unsupportedOperation = "unsupported_operation"
}

/// A value as a function is given it, with the options the function that
/// resolved it gives the next, each an input itself.
public struct FunctionInput: Sendable, Hashable {
    public var value: MessageValue
    public var options: ByName<FunctionInput>

    public init(_ value: MessageValue, options: ByName<FunctionInput> = [:]) {
        self.value = value
        self.options = options
    }

    fileprivate init(_ read: JSON) throws {
        self.value = try MessageValue(try read.member("value"))
        self.options = try FunctionInput.each(try read.member("options"))
    }

    fileprivate static func each(_ read: JSON) throws -> ByName<FunctionInput> {
        var each: ByName<FunctionInput> = [:]
        for member in try read.needed(\.members) { each[member.name] = try FunctionInput(member.value) }
        return each
    }

    fileprivate func written() throws -> JSON {
        ["value": try value.written(), "options": try FunctionInput.written(options)]
    }

    fileprivate static func written(_ options: ByName<FunctionInput>) throws -> JSON {
        .object(try options.map { JSON.Member($0.key, try $0.value.written()) })
    }
}

/// A call of an application's function.
public struct FunctionCall: Sendable, Hashable {
    /// The locale the message is written for.
    public let locale: String
    /// What the function is called on, `nil` where the message gives it
    /// nothing.
    public let operand: FunctionInput?
    /// The options, by name.
    public let options: ByName<FunctionInput>
    /// The names of the options whose value is a variable's.
    public let variable: [String]
}

/// What an application's function resolves a call to.
public struct Resolved: Sendable, Hashable {
    /// Which way a value is written.
    public enum Direction: String, Sendable, CaseIterable {
        case leftToRight = "ltr"
        case rightToLeft = "rtl"
    }

    /// How a value is written.
    public enum Text: Sendable, Hashable {
        case written(String)
        /// It cannot be written, for this error.
        case stopped(FunctionError)
    }

    private let value: MessageValue?
    private let text: Text
    private let options: ByName<FunctionInput>
    private let direction: Direction?
    private let selects: Bool
    private let errors: [FunctionError]

    /// The text `text` alone, which is written as itself and selects nothing.
    public init(_ text: String) {
        self.value = nil
        self.text = .written(text)
        self.options = [:]
        self.direction = nil
        self.selects = false
        self.errors = []
    }

    /// The value `value`, which another function is given with `options`,
    /// written as `text`; by which a variant is chosen where `selects`; and
    /// `errors`, wrong with it though there is an answer.
    public init(
        _ value: MessageValue, text: Text, options: ByName<FunctionInput> = [:], direction: Direction? = nil,
        selects: Bool = false, errors: [FunctionError] = []
    ) {
        self.value = value
        self.text = text
        self.options = options
        self.direction = direction
        self.selects = selects
        self.errors = errors
    }

    fileprivate func written() throws -> JSON {
        let said: JSON
        switch text {
        case .written(let text): said = .text(text)
        case .stopped(let error): said = ["error": .text(error.rawValue)]
        }
        guard let value else { return said }
        var members: [JSON.Member] = [
            JSON.Member("value", try value.written()), JSON.Member("text", said),
            JSON.Member("options", try FunctionInput.written(options)), JSON.Member("selects", .bool(selects)),
            JSON.Member("errors", .texts(errors.map(\.rawValue))),
        ]
        if let direction { members.append(JSON.Member("direction", .text(direction.rawValue))) }
        return .object(members)
    }
}

/// What a function answers of a value it said it selects by.
public struct FunctionSelection: Sendable, Hashable {
    /// The keys it matches, best first.
    public var matches: [String]
    /// The keys it finds bad, each a `bad_variant_key` error at every variant
    /// that has it.
    public var bad: [String]

    public init(matches: [String], bad: [String] = []) {
        self.matches = matches
        self.bad = bad
    }
}

/// An application's function, which a message calls by its name.
///
/// Each throws a ``FunctionError`` where it cannot answer; any other error
/// gives the writing of the message up, and is what
/// ``MessageFormatter/format(_:_:)`` throws. A function is asked again with
/// the same call each time the message is written, so it answers the same. It
/// may call this module itself.
public protocol MessageFunction: Sendable {
    /// What the function resolves `call` to.
    func format(_ call: FunctionCall) throws -> Resolved

    /// Which of `keys`, those the variants have for `value`, each once and in
    /// the message's order, it matches, where the message is written for
    /// `locale`. It is asked of a value the function said it selects by.
    func select(_ value: FunctionInput, keys: [String], locale: String) throws -> FunctionSelection
}

extension MessageFunction {
    /// Refuses: a function that says it selects answers this itself.
    public func select(_: FunctionInput, keys _: [String], locale _: String) throws -> FunctionSelection {
        throw FunctionError.badSelector
    }
}

/// Writes messages for a locale.
public struct MessageFormatter: Sendable {
    /// A message as it was written.
    public struct Formatted: Sendable, Hashable {
        public let text: String
        /// Its parts, in their order: a text itself, and every other an
        /// object of one of `value`, `isolate`, `fallback`, `open`, `close`
        /// and `standalone`.
        public let parts: [JSON]
        /// What was wrong with it while it was written.
        public let problems: [MessageProblem]
    }

    public var locale: String

    /// Whether the characters that keep the direction of a value from moving
    /// the text around it are written: in MF2 and not in MF1, where it is
    /// `nil`.
    public var isolates: Bool?

    /// The application's own functions, by their names.
    public var functions: ByName<any MessageFunction>

    public init(locale: String, isolates: Bool? = nil, functions: ByName<any MessageFunction> = [:]) {
        self.locale = locale
        self.isolates = isolates
        self.functions = functions
    }

    /// `message` written with `arguments`, by name.
    ///
    /// - Throws: ``EngineError`` of kind `request` for a locale that is no
    ///   language tag, and what a function threw that is no
    ///   ``FunctionError``.
    public func format(_ message: Message, _ arguments: ByName<MessageValue> = [:]) throws -> Formatted {
        var members: [JSON.Member] = [
            JSON.Member("locale", .text(locale)),
            JSON.Member("arguments", .object(try arguments.map { JSON.Member($0.key, try $0.value.written()) })),
            JSON.Member("functions", .texts(functions.names)),
        ]
        if let isolates { members.append(JSON.Member("isolate", .bool(isolates))) }
        let given = JSON.object(members).bytes
        let first = try engine.step(message.handle) { frame in
            lunarlight_message_format(
                frame.lend(message.handle), given, given.count, &frame.buffer, &frame.task, &frame.failure)
        }
        let read = try first.answeredAtOnce { try answer($0) }
        return try Formatted(read: read)
    }

    /// The answer to the engine's question about a call of a function.
    private func answer(_ question: JSON) throws -> JSON {
        guard let function = functions[try question.needed("name", \.asText)] else {
            throw EngineError.broken("a function was asked for by a name none was given by")
        }
        let asked = try Asked(question)
        do {
            switch asked {
            case .select(let value, let keys, let locale):
                let selection = try function.select(value, keys: keys, locale: locale)
                return ["ok": ["matches": .texts(selection.matches), "bad": .texts(selection.bad)]]
            case .format(let call): return ["ok": try function.format(call).written()]
            }
        } catch let refused as FunctionError {
            return ["error": .text(refused.rawValue)]
        }
    }

    /// What the engine asks of a function.
    enum Asked {
        case format(FunctionCall)
        case select(FunctionInput, keys: [String], locale: String)

        init(_ question: JSON) throws {
            let locale = try question.needed("locale", \.asText)
            switch try question.needed("call", \.asText) {
            case "format":
                self = .format(
                    FunctionCall(
                        locale: locale,
                        operand: try question.member("operand").unlessNull.map { try FunctionInput($0) },
                        options: try FunctionInput.each(try question.member("options")),
                        variable: try question.needed("variable", \.asTexts)))
            case "select":
                self = .select(
                    try FunctionInput(try question.member("value")), keys: try question.needed("keys", \.asTexts),
                    locale: locale)
            default: throw EngineError.broken("a function was asked what none answers")
            }
        }
    }
}

extension MessageFormatter.Formatted {
    /// What the engine wrote.
    init(read: JSON) throws {
        self.init(
            text: try read.needed("text", \.asText), parts: try read.needed("parts", \.items),
            problems: try read.needed("errors", \.items).map { try MessageProblem($0) })
    }
}

extension FunctionError {
    /// Whether the engine knows `kind` as an error a function may answer
    /// with.
    package static func isKnown(_ kind: String) throws -> Bool {
        let given = Array(kind.utf8)
        return try engine.flag { frame in
            lunarlight_messageformat_is_function_error(given, given.count, &frame.flag, &frame.failure)
        }
    }
}
