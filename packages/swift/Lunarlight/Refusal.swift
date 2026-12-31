import Foundation

/// An error a component of Lunarlight answers.
///
/// Each module has error types of its own that conform to it, which say
/// more; what no component names is an ``EngineError``. A message quotes no
/// secret it was handed.
public protocol Refusal: LocalizedError, Sendable, CustomStringConvertible {
    /// Why, by the name every language shares, such as `malformed`.
    var kind: String { get }

    /// What went wrong, in words.
    var message: String { get }

    /// What the error said in no language, for a caller that says it in a
    /// language of its own: an object of its message's `id` and its
    /// `arguments`, each private one `null`. It is `nil` where the error is
    /// said in words alone.
    var said: JSON? { get }
}

extension Refusal {
    /// The message.
    public var description: String { message }

    /// The message, which `localizedDescription` answers.
    public var errorDescription: String? { message }
}

/// A failure as the engine tells it, where no type of a module's own says
/// more.
public struct EngineError: Refusal {
    /// The kind of what was handed over that cannot be read: no engine was
    /// asked anything.
    public static let request = "request"

    /// The kind of an engine that waited for an answer nobody is asked for,
    /// which is a fault of its surface and never the caller's.
    public static let unanswered = "unanswered"

    /// The kind of a call that broke off inside the engine, which no input
    /// should make it do.
    public static let fault = "fault"

    public let kind: String
    public let message: String

    /// What else the failure says, by name: an object, empty for most.
    public let detail: JSON

    public let said: JSON?

    package init(kind: String, message: String, detail: JSON = .object([]), said: JSON? = nil) {
        self.kind = kind
        self.message = message
        self.detail = detail
        self.said = said
    }

    /// A request that cannot be handed over.
    package static func unreadable(_ message: String) -> EngineError {
        EngineError(kind: request, message: message)
    }

    /// The engine answering what it cannot have.
    package static func broken(_ message: String) -> EngineError {
        EngineError(kind: fault, message: message)
    }

    /// Whether the kind is one every component answers, and so none of a
    /// component's own.
    package var isEveryones: Bool {
        kind == EngineError.request || kind == EngineError.unanswered || kind == EngineError.fault
    }
}

/// A request that went unanswered, which a client of the caller's throws to
/// say how.
public struct Unanswered: Refusal, Equatable {
    /// The way a request goes unanswered.
    public enum Way: String, Sendable, CaseIterable {
        /// It is one no client sends.
        case unsendable
        /// It was not let out, as by a policy of where a connection may lead.
        case refused
        /// No connection was made.
        case unconnected
        /// The connection broke before the answer was whole.
        case broken
        /// No answer came in time.
        case timedOut = "timed_out"
    }

    public let way: Way
    public let message: String
    /// What the engine said, where it is the engine that tells of the
    /// request: a client of the caller's says it in words alone.
    public let said: JSON?

    public var kind: String { way.rawValue }

    public init(_ way: Way) { self.init(way, "the request went unanswered: \(way.rawValue)") }

    package init(_ way: Way, _ message: String, said: JSON? = nil) {
        self.way = way
        self.message = message
        self.said = said
    }
}

/// What may hold a credential, and so is shown by its `description` alone.
///
/// `print`, string interpolation, `debugPrint` and `dump`, a debugger's `po`,
/// and a type of the caller's that holds one in a property all read one of
/// the three answers below, and each of them is that description: `dump`
/// walks what a `Mirror` lists, and this one lists nothing. No type that
/// conforms to it is `Codable`.
///
/// A debugger that reads the memory itself, as LLDB's `v` and the list of
/// variables of Xcode do, asks none of the three and may show what it finds.
public protocol Redacting: CustomStringConvertible, CustomDebugStringConvertible, CustomReflectable {}

extension Redacting {
    /// The description, which shows no credential.
    public var debugDescription: String { description }

    /// A mirror with no children, which `dump` finds nothing in.
    public var customMirror: Mirror { Mirror(self, children: [Mirror.Child]()) }
}

/// A header of a request or of an answer: its name and its value.
///
/// It is shown by its name, as its value may be a credential.
public struct HeaderField: Sendable, Hashable, Redacting {
    public var name: String
    public var value: String

    public init(_ name: String, _ value: String) {
        self.name = name
        self.value = value
    }

    /// The name, and how many bytes the value is.
    public var description: String { "HeaderField(\(name), \(value.utf8.count) bytes)" }
}
