import Lunarlight
import LunarlightStatement
import XCTest

/// `vectors/statement`, answered by the module.
final class StatementTests: XCTestCase {
    func testEveryVectorIsAnsweredAsItExpects() throws {
        let files = try Vectors.files("statement")
        var read = 0
        answerEvery(try Vectors.read("statement")) { vector in
            guard let file = vector.input["file"]?.asText else { return try StatementTests.answer(vector.input, []) }
            let directory = vector.name.split(separator: "/").dropLast().map { "\($0)/" }.joined()
            guard let bytes = files[directory + file] else { throw Unanswerable("\(directory)\(file) is no file") }
            read += 1
            return try StatementTests.answer(vector.input, bytes)
        }
        XCTAssertGreaterThan(read, 0, "no vector read a file")
    }

    /// The options of a vector as JSON: a year that is left out is the year 0,
    /// as the crate's runner reads it.
    private static func written(_ input: JSON) -> [UInt8] {
        var members: [JSON.Member] = [JSON.Member("year", input["year"] ?? 0)]
        for name in ["format", "limits"] {
            if let held = input[name] { members.append(JSON.Member(name, held)) }
        }
        return JSON.object(members).bytes
    }

    /// The options of a vector, in the module's own values where they hold
    /// them.
    private static func options(_ input: JSON) throws -> StatementOptions {
        let limits = input["limits"]?.members ?? []
        var typed = StatementLimits()
        for limit in limits {
            guard let most = limit.value.asInt, most >= 0 else { return try StatementOptions(json: written(input)) }
            switch limit.name {
            case "bytes": typed.bytes = UInt64(most)
            case "line": typed.line = UInt64(most)
            case "lines": typed.lines = UInt64(most)
            case "field": typed.field = UInt64(most)
            case "entries": typed.entries = UInt64(most)
            case "depth": typed.depth = UInt64(most)
            default: return try StatementOptions(json: written(input))
            }
        }
        guard let year = input["year"]?.asInt else { return try StatementOptions(json: written(input)) }
        return try StatementOptions(year: year, limits: typed, format: input["format"]?.asText)
    }

    private static func answer(_ input: JSON, _ file: [UInt8]) throws -> JSON {
        switch try input.string("op") {
        case "detect": return .ok(.optional(try StatementFormat.detect(file)))
        // The options alone: what they are refused with, or nothing where they
        // are taken and the file is what fails.
        case "options":
            do {
                _ = try StatementOptions(json: written(input))
                return .ok(.null)
            } catch let refused as EngineError where refused.kind == EngineError.request {
                return .ok(.text(refused.message))
            }
        case let op:
            let read: Statements
            do {
                read = try Statements(file, try options(input))
            } catch let refused as StatementError {
                return .error(refused.kind)
            }
            if let format = input["format"]?.asText {
                XCTAssertEqual(read.format, format)
                XCTAssertEqual(try StatementFormat.detect(file), format)
            }
            switch op {
            case "read": return .ok(.list(read.statements))
            case "check": return .ok(.list(read.checks.map(check)))
            default: throw Unanswerable("\(op) is nothing to ask")
            }
        }
    }

    private static func check(_ check: Statements.Check) -> JSON {
        switch check {
        case .balanced: return "balanced"
        case .unchecked(let why): return ["unchecked": .text(why)]
        case .unbalanced(let minor, let currency):
            return ["unbalanced": ["difference": ["minor": .whole(minor), "currency": .text(currency)]]]
        }
    }

    func testEveryFormatIsNamedAndAnotherRefused() throws {
        let formats = try StatementFormat.all()
        XCTAssertTrue(formats.contains("mt940"))
        for format in formats { XCTAssertEqual(try StatementFormat.named(format), format) }
        XCTAssertThrowsError(try StatementFormat.named("pdf")) {
            XCTAssertEqual(($0 as? EngineError)?.kind, EngineError.request)
        }
        XCTAssertThrowsError(try StatementOptions(year: 2026, format: "pdf"))
    }
}
