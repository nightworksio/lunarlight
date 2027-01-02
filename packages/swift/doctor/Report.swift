import CLunarlight
import Lunarlight
import LunarlightSecret

/// One check, and what it found.
public struct Check: Sendable, Redacting {
    /// How a check came out.
    public enum Status: String, Sendable, CaseIterable {
        case ok
        case warn
        case fail
        case skip
    }

    /// Where a finding points.
    public struct Location: Sendable, Hashable {
        public var file: String
        /// The line, `nil` where it is the file as a whole.
        public var line: UInt32?
        /// The column, `nil` where it is the whole line.
        public var column: UInt32?

        public init(file: String, line: UInt32? = nil, column: UInt32? = nil) {
            self.file = file
            self.line = line
            self.column = column
        }
    }

    /// One thing a check saw.
    public struct Evidence: Sendable, Equatable, Redacting {
        public var name: String
        /// What it saw, `nil` where it was never handed over.
        public var value: SecretText?

        public init(_ name: String, _ value: SecretText?) {
            self.name = name
            self.value = value
        }

        /// The name, and the value with its secrets redacted.
        public var description: String { "\(name): \(value?.description ?? "nothing")" }
    }

    public var id: String
    public var title: String
    public var status: Status
    /// What it found.
    public var what: String
    /// What that means. A warning or a failure says so and what to do, or
    /// says all three in the one sentence of ``what`` and leaves both `nil`.
    public var means: String?
    /// What to do about it.
    public var todo: String?
    public var location: Location?
    /// What it saw, in the order it is shown in.
    public var evidence: [Evidence] = []
    /// The JSON text of the messages its sentences are said by, each an `id`
    /// and its `arguments` under `title`, `what`, `means` or `todo`. The JSON
    /// of a report writes them, for a reader that has their catalog.
    public var said: String?

    public init(
        _ id: String, title: String, status: Status, what: String, means: String? = nil, todo: String? = nil,
        location: Location? = nil
    ) {
        self.id = id
        self.title = title
        self.status = status
        self.what = what
        self.means = means
        self.todo = todo
        self.location = location
    }

    /// The id and how it came out.
    public var description: String { "Check(\(id), \(status.rawValue))" }

    fileprivate func written(into secrets: inout [Secret]) -> JSON {
        var written: [JSON.Member] = [
            JSON.Member("id", .text(id)), JSON.Member("title", .text(title)),
            JSON.Member("status", .text(status.rawValue)), JSON.Member("what", .text(what)),
        ]
        if let means { written.append(JSON.Member("means", .text(means))) }
        if let todo { written.append(JSON.Member("todo", .text(todo))) }
        if let said { written.append(JSON.Member("said", .text(said))) }
        if let location {
            let place: JSON = [
                "file": .text(location.file), "line": .whole(location.line ?? 0),
                "column": .whole(location.column ?? 0),
            ]
            written.append(JSON.Member("location", place))
        }
        var seen: [JSON] = []
        for one in evidence {
            let value = one.value?.pieces(into: &secrets) ?? JSON.null
            seen.append(["name": .text(one.name), "value": value])
        }
        written.append(JSON.Member("evidence", .list(seen)))
        return .object(written)
    }
}

/// What a doctor found, made once and rendered as often as it is asked. No
/// rendering shows a secret of its evidence.
public struct Report: Sendable, CustomStringConvertible {
    /// The most bytes a step's summary takes, which GitHub's runner holds one
    /// to.
    public static let stepSummary = 1_048_576

    private let handle: Handle

    /// The report's status, the worst of its checks': `skip` where it has no
    /// check or every one was skipped.
    public let status: Check.Status

    /// The report of the doctor `name`, of `checks`, beside `extension`, the
    /// JSON text of the application's own object, which the JSON and the
    /// SARIF renderings write as the application wrote it.
    ///
    /// - Throws: ``EngineError`` of kind `request` for an extension that is
    ///   not one JSON object with each key once, and for a check said by no
    ///   message for a sentence it has.
    public init(_ name: String, _ checks: [Check], extension application: String? = nil) throws {
        var secrets: [Secret] = []
        let listed = checks.map { $0.written(into: &secrets) }
        var members: [JSON.Member] = [JSON.Member("name", .text(name)), JSON.Member("checks", .list(listed))]
        if let application { members.append(JSON.Member("extension", .text(application))) }
        let given = JSON.object(members).bytes
        let credentials = secrets.credentials
        let made = try engine.made(freedBy: lunarlight_report_free) { frame in
            let listed = try frame.lend(credentials)
            return lunarlight_report_new(
                given, given.count, listed.start, listed.count, &frame.handle, &frame.failure)
        }
        guard let status = Check.Status(rawValue: try engine.said(of: made, lunarlight_report_status)) else {
            throw EngineError.broken("the engine names a status there is not")
        }
        self.handle = made
        self.status = status
    }

    /// The exit code it calls for, where a warning exits with `warn` and a
    /// failure with `fail`: 0 where it holds or was skipped.
    public func exitCode(warn: UInt8, fail: UInt8) throws -> UInt8 {
        try engine.run(handle) { frame in
            try frame.done(
                lunarlight_report_exit_code(frame.lend(handle), warn, fail, &frame.byte, &frame.failure))
            return frame.byte
        }
    }

    /// The report as lines for a person to read.
    public func text() throws -> String { try engine.text(of: handle, lunarlight_report_text) }

    /// The report as JSON, in the format
    /// `schemas/doctor-report.schema.json` describes.
    public func json() throws -> String { try engine.text(of: handle, lunarlight_report_json) }

    /// The report as annotations on a GitHub Actions run.
    public func gitHub() throws -> String { try engine.text(of: handle, lunarlight_report_github) }

    /// The report as the Markdown of a step's summary, within `bytes`.
    public func markdown(within bytes: Int = Report.stepSummary) throws -> String {
        try engine.text(handle) { frame in
            lunarlight_report_markdown(frame.lend(handle), max(bytes, 0), &frame.buffer, &frame.failure)
        }
    }

    /// The report as a SARIF 2.1.0 log, with a finding that points at no file
    /// put at `unplaced`, and every file written from the directory `root`,
    /// each left as it is where it is `nil`.
    public func sarif(unplaced: String? = nil, root: String? = nil) throws -> String {
        try engine.text(handle) { frame in
            let place = frame.lend(optional: unplaced)
            let from = frame.lend(optional: root)
            return lunarlight_report_sarif(
                frame.lend(handle), place.start, place.count, from.start, from.count, &frame.buffer,
                &frame.failure)
        }
    }

    /// The report as GitLab's Code Quality, with a finding that points at no
    /// file put at `unplaced`.
    public func codeQuality(unplaced: String? = nil) throws -> String {
        try engine.text(handle) { frame in
            let place = frame.lend(optional: unplaced)
            return lunarlight_report_code_quality(
                frame.lend(handle), place.start, place.count, &frame.buffer, &frame.failure)
        }
    }

    /// The report as the annotations of a check run: JSON of each check that
    /// is one, and the id of each that is none, with a finding that points at
    /// no file put at `unplaced`.
    public func annotations(unplaced: String? = nil) throws -> String {
        try engine.text(handle) { frame in
            let place = frame.lend(optional: unplaced)
            return lunarlight_report_annotations(
                frame.lend(handle), place.start, place.count, &frame.buffer, &frame.failure)
        }
    }

    public var description: String { "Report(\(status.rawValue))" }
}
