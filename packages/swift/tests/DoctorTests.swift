import Lunarlight
import LunarlightDoctor
import LunarlightSecret
import XCTest

/// `vectors/doctor`, answered by the module.
final class DoctorTests: XCTestCase {
    func testEveryVectorIsAnsweredAsItExpects() throws {
        answerEvery(try Vectors.read("doctor")) { .ok(try DoctorTests.answer($0.input)) }
    }

    private static func value(_ given: JSON?) throws -> SecretText? {
        guard let given, given != JSON.null else { return nil }
        if let plain = given.asText { return SecretText(plain) }
        var text = SecretText()
        for piece in given.items ?? [] {
            if let plain = piece["plain"]?.asText {
                text = text.appending(plain)
            } else {
                text = text.appending(Secret(try piece.string("secret"), named: piece["name"]?.asText))
            }
        }
        return text
    }

    private static func check(_ given: JSON) throws -> Check {
        guard let status = Check.Status(rawValue: try given.string("status")) else { throw Unanswerable("no status") }
        var location: Check.Location?
        if let place = given["location"], place != JSON.null {
            func number(_ name: String) -> UInt32? {
                place[name]?.asInt.flatMap { $0 == 0 ? nil : UInt32($0) }
            }
            location = Check.Location(file: try place.string("file"), line: number("line"), column: number("column"))
        }
        var check = Check(
            try given.string("id"), title: try given.string("title"), status: status, what: try given.string("what"),
            means: given["means"]?.asText, todo: given["todo"]?.asText, location: location)
        check.said = given["said"]?.asText
        check.evidence = try (given["evidence"]?.items ?? []).map {
            Check.Evidence(try $0.string("name"), try value($0["value"]))
        }
        return check
    }

    private static func answer(_ input: JSON) throws -> JSON {
        let checks = try (input["checks"]?.items ?? []).map(check)
        let report = try Report(try input.string("name"), checks, extension: input["extension"]?.asText)
        let unplaced = input["unplaced"]?.asText
        return [
            "annotations": .text(try report.annotations(unplaced: unplaced)),
            "code_quality": .text(try report.codeQuality(unplaced: unplaced)),
            "github": .text(try report.gitHub()),
            "json": .text(try report.json()),
            "markdown": .text(try report.markdown(within: input["within"]?.asInt ?? Report.stepSummary)),
            "sarif": .text(try report.sarif(unplaced: unplaced, root: input["root"]?.asText)),
            "text": .text(try report.text()),
        ]
    }

    func testAWarningIsTheStatusAndTheExitCode() throws {
        let warning = Check("a", title: "A", status: .warn, what: "w", means: "m", todo: "t")
        let report = try Report("doctor", [warning])
        XCTAssertEqual(report.status, .warn)
        XCTAssertEqual(try report.exitCode(warn: 3, fail: 4), 3)
        XCTAssertEqual(try Report("doctor", []).status, .skip)
    }

    func testAnApplicationsObjectIsKeptAndOneThatIsNoneRefused() throws {
        let report = try Report("doctor", [], extension: #"{ "zone": "eu west" }"#)
        XCTAssertTrue(try report.json().hasSuffix(#","extension":{"zone":"eu west"}}"#))
        XCTAssertThrowsError(try Report("doctor", [], extension: #"{"a":1,"a":2}"#))
    }
}
