import CLunarlight
import Lunarlight

/// How bad a problem is.
public enum Severity: String, Sendable, CaseIterable {
    case advisory
    case warning
    case error
    case critical
}

/// A code as a registry declares it.
///
/// A code is declared once, for as long as the program runs, and so it is in
/// the engine: each declaration a ``Problem`` is written with is kept once
/// for as long as the process runs. So a code is written in the source, and
/// never made from what a request says.
public struct DeclaredCode: Sendable, Hashable {
    /// The code itself.
    public var code: String
    /// The HTTP status it answers with.
    public var status: UInt16
    /// What it is, in a few words.
    public var title: String
    /// What to do about it.
    public var docs: String
    /// The index it is in, which a document's `type` is an address under.
    public var index: String?
    /// How bad it is: an error, where it is `nil`.
    public var severity: Severity?
    /// What a process that ends on it exits with: 1, where it is `nil`.
    public var exit: UInt8?
    /// What a problem with it means for its reader, whatever happened in
    /// particular, in a sentence: `nil` where ``docs`` alone say it.
    public var means: String?

    public init(
        _ code: String, status: UInt16, title: String, docs: String, index: String? = nil,
        severity: Severity? = nil, exit: UInt8? = nil
    ) {
        self.code = code
        self.status = status
        self.title = title
        self.docs = docs
        self.index = index
        self.severity = severity
        self.exit = exit
    }

    /// Whether what it declares, without the index it is in, explains the
    /// code, and whether its exit is a failure's.
    ///
    /// - Throws: ``EngineError`` of kind `request` for one that names an
    ///   index.
    public func isExplained() throws -> Bool {
        let given = written.bytes
        return try engine.flag { frame in
            lunarlight_problem_explained(given, given.count, &frame.flag, &frame.failure)
        }
    }

    fileprivate var written: JSON {
        var members: [JSON.Member] = [
            JSON.Member("code", .text(code)), JSON.Member("status", .whole(status)),
            JSON.Member("title", .text(title)), JSON.Member("docs", .text(docs)),
        ]
        if let index { members.append(JSON.Member("index", .text(index))) }
        if let severity { members.append(JSON.Member("severity", .text(severity.rawValue))) }
        if let exit { members.append(JSON.Member("exit", .whole(exit))) }
        if let means { members.append(JSON.Member("means", .text(means))) }
        return .object(members)
    }
}

/// A problem: its code, what happened, what it means and what there is to do
/// about it.
///
/// It is shown by its code alone: what happened, its detail and its members
/// may say more than a log is to hold.
public struct Problem: Sendable, Redacting {
    /// An extension member of the document, as RFC 9457 has them.
    public struct Member: Sendable, Hashable, Redacting {
        public var name: String
        /// The text of one JSON value, written into the document as it is.
        public var json: String

        public init(_ name: String, json: String) {
            self.name = name
            self.json = json
        }

        public init(_ name: String, _ value: JSON) { self.init(name, json: value.written) }

        /// The name alone.
        public var description: String { "Member(\(name))" }
    }

    public var declared: DeclaredCode
    /// What happened.
    public var what: String
    /// What it means.
    public var means: String
    /// What there is to do about it.
    public var todo: String
    /// More for whoever runs the service, which its document does not hold.
    public var detail: String?
    /// How long to wait before it is worth trying again.
    public var retryAfter: Duration?
    /// The members its document writes after its own, in their order.
    public var members: [Member] = []
    /// Where it stands with respect to being put right.
    public var state = State.actionable
    /// Where what there is to do is done. Any credential in it is withheld
    /// from the document.
    public var todoAt: String?
    /// What else there is to do, the most likely first.
    public var remedies: [Remedy] = []
    /// What each step of the work it ended came to.
    public var steps: [Step] = []
    /// Whether its document says that it has a ``detail``, where it has one.
    public var marksDetail = false
    /// The problem that caused it, in a list of at most one: a value cannot
    /// hold another of its own kind but in a list.
    private var causes: [Problem]

    /// The problem that caused it.
    public var cause: Problem? {
        get { causes.first }
        set { causes = newValue.map { [$0] } ?? [] }
    }

    public init(
        _ declared: DeclaredCode, what: String, means: String, todo: String, detail: String? = nil,
        retryAfter: Duration? = nil, cause: Problem? = nil
    ) {
        self.declared = declared
        self.what = what
        self.means = means
        self.todo = todo
        self.detail = detail
        self.retryAfter = retryAfter
        self.causes = cause.map { [$0] } ?? []
    }

    /// The code alone.
    public var description: String { "Problem(\(declared.code))" }

    fileprivate var written: JSON {
        var written: [JSON.Member] = [
            JSON.Member("declared", declared.written), JSON.Member("what", .text(what)),
            JSON.Member("means", .text(means)), JSON.Member("todo", .text(todo)),
        ]
        if let detail { written.append(JSON.Member("detail", .text(detail))) }
        if let retryAfter { written.append(JSON.Member("retry_after_ms", .whole(retryAfter.wholeMillis))) }
        if let cause { written.append(JSON.Member("cause", cause.written)) }
        if state != .actionable { written.append(JSON.Member("state", .text(state.rawValue))) }
        if let todoAt { written.append(JSON.Member("todo_at", .text(todoAt))) }
        if !remedies.isEmpty { written.append(JSON.Member("remedies", .list(remedies.map(\.written)))) }
        if !steps.isEmpty { written.append(JSON.Member("steps", .list(steps.map(\.written)))) }
        if marksDetail { written.append(JSON.Member("marking_detail", .bool(true))) }
        if !members.isEmpty {
            // The value goes as a text, and not as the JSON it is: read as a
            // value on the way, it would be written again in another shape.
            let pairs: [JSON] = members.map { [.text($0.name), .text($0.json)] }
            written.append(JSON.Member("members", .list(pairs)))
        }
        return .object(written)
    }

    /// A problem as its document, and what a process that ends on it exits
    /// with.
    public struct Document: Sendable, Hashable {
        /// RFC 9457's document as JSON, the crate's own text: its escapes and
        /// the order of its members are every language's.
        public let json: String
        /// What a process that ends on it exits with.
        public let exit: UInt8
    }

    /// The problem as its document, `application/problem+json`.
    ///
    /// - Throws: ``EngineError``: of kind `request` for a code that does not
    ///   explain itself or names no index, and for a member the document does
    ///   not take of kind `name`, `reserved`, `repeated`, `too_many`,
    ///   `too_long`, `too_deep` or `json`.
    public func document() throws -> Document {
        let given = written.bytes
        let answered = try engine.run { frame -> [UInt8] in
            try frame.done(
                lunarlight_problem_document(given, given.count, &frame.buffer, &frame.failure))
            return try frame.takeWhole()
        }
        // The document is taken as it is written, and never read and written
        // again.
        var reader = JSONReader(answered)
        let parts = try reader.slices()
        guard let document = parts.first(where: { $0.name == "document" })?.value,
            let exit = parts.first(where: { $0.name == "exit" })?.value,
            let code = UInt8(String(decoding: exit, as: UTF8.self))
        else { throw EngineError.broken("the engine answered a problem without its document") }
        return Document(json: String(decoding: document, as: UTF8.self), exit: code)
    }

    /// A problem said once.
    public struct Folded: Sendable, Hashable {
        public let code: String
        /// What happened.
        public let what: String
        /// How many times it came.
        public let times: Int
        /// How often it came in words, `nil` where it came once.
        public let said: String?
    }

    /// `problems`, each said once, in the order they first came, with how
    /// often it came. Two are the same where their code and what happened
    /// are.
    ///
    /// - Throws: What ``document()`` throws.
    public static func folded(_ problems: [Problem]) throws -> [Folded] {
        let given = JSON.list(problems.map(\.written)).bytes
        let read = try engine.json { frame in
            lunarlight_problem_folded(given, given.count, &frame.buffer, &frame.failure)
        }
        return try Folded.each(read)
    }
}

extension Problem.Folded {
    /// The problems the engine folded.
    static func each(_ read: JSON) throws -> [Self] {
        try read.needed(\.items).map { one in
            Self(
                code: try one.needed("code", \.asText), what: try one.needed("what", \.asText),
                times: try one.needed("times", \.asInt), said: try one.nullable("said", \.asText))
        }
    }
}
