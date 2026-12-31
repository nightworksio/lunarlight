import CLunarlight
import Foundation
import LunarlightLocale
import LunarlightRedact
import LunarlightSecret
import XCTest

@testable import Lunarlight

/// The core every module is written over.
final class CoreTests: XCTestCase {
    func testJSONIsWrittenAsItWasRead() throws {
        for text in [
            #"{"a":[1,-2.50,1e3,"x\u000a\"\\",true,false,null],"b":{}}"#, "0", "\"\"", "[]", #""é\u0001""#,
        ] {
            XCTAssertEqual(try JSON(reading: Array(text.utf8)).written, text)
        }
        XCTAssertEqual(try JSON(reading: Array(#""\ud83d\ude00\u00e9\/""#.utf8)), .text("😀é/"))
        XCTAssertEqual(try JSON(reading: Array(#""\ud83d!""#.utf8)), .text("\u{FFFD}!"))
    }

    func testAFailureSaysItsMessageByIdAndWithholdsWhatIsPrivate() throws {
        let bytes = Array("en-$".utf8)
        XCTAssertThrowsError(
            try Component("locale").run { frame in
                try frame.done(lunarlight_tag_parse(bytes, bytes.count, &frame.handle, &frame.failure))
            }
        ) {
            XCTAssertEqual(
                ($0 as? EngineError)?.said,
                .object([
                    JSON.Member("id", "locale.tag.malformed"),
                    JSON.Member("arguments", .object([JSON.Member("subtag", .null)])),
                ])
            )
        }
        XCTAssertNil(EngineError(kind: "kind", message: "words").said)
    }

    func testWhatIsNoJSONIsRefused() {
        for text in [
            "", "{", "[1,]", "{\"a\":1,}", "{a:1}", "01", "1.", ".5", "+1", "nul", "\"\n\"", "\"\\x\"", "\"\\u12\"",
            "[1] 2", "\"open", "1e", "-",
        ] {
            XCTAssertThrowsError(try JSON(reading: Array(text.utf8)), text)
        }
    }

    func testANumberIsHeldToJSONWhereItIsMade() throws {
        for text in ["0", "-1.50", "1e3", "12345678901234567890"] {
            XCTAssertEqual(JSON.number(try JSON.Number(text)).written, text)
        }
        for text in ["", "1,2", " 1", "1 ", "01", "NaN", "true", "[1]", "\"1\""] {
            XCTAssertThrowsError(try JSON.Number(text), text) {
                XCTAssertEqual(($0 as? EngineError)?.kind, EngineError.request)
            }
        }
        XCTAssertNil(JSON.double(.infinity))
        XCTAssertNil(JSON.double(.nan))
    }

    func testJSONIsReadToItsDepthAndNoFurther() {
        func nested(_ levels: Int) -> [UInt8] {
            Array((String(repeating: "[", count: levels) + "0" + String(repeating: "]", count: levels)).utf8)
        }
        XCTAssertNoThrow(try JSON(reading: nested(JSON.deepest)))
        XCTAssertThrowsError(try JSON(reading: nested(JSON.deepest + 1)))
    }

    func testTwoTextsOfOtherBytesAreTwo() {
        XCTAssertNotEqual(JSON.text("caf\u{E9}"), JSON.text("cafe\u{301}"))
    }

    func testAnInstantIsWrittenAsItIsRead() {
        for text in [
            "1970-01-01T00:00:00Z", "2026-12-27T23:59:59.250000Z", "2024-02-29T12:00:00Z", "0001-01-01T00:00:00Z",
            "9999-12-31T23:59:59Z", "1969-12-31T23:59:59Z",
            "-009999-01-02T01:59:59Z", "-000001-12-31T23:59:59.500000Z",
        ] {
            XCTAssertEqual(Instant.read(text).map(Instant.written), text)
        }
        XCTAssertEqual(Instant.read("2026-01-01T01:30:00+01:30"), Instant.read("2026-01-01T00:00:00Z"))
        XCTAssertEqual(Instant.written(Date(timeIntervalSince1970: -1e15)), "-009999-01-02T01:59:59Z")
        for text in [
            "", "-2026-01-01T00:00:00Z", "2026-02-29T00:00:00Z", "2026-13-01T00:00:00Z", "2026-01-01",
            "2026-01-01T00:00:00",
        ] {
            XCTAssertNil(Instant.read(text), text)
        }
        XCTAssertEqual(Instant.millis(Date(timeIntervalSince1970: 1.5)), 1500)
    }

    /// Runs what makes and lets go of handles so often that one freed twice
    /// or read after it was freed ends the test, above all under a sanitizer.
    func testHandlesOutliveWhatTheyWereMadeFromAndEachOther() async throws {
        var kept: [LanguageTag] = []
        for _ in 0..<200 { kept.append(try LanguageTag("nl-be").canonical()) }
        XCTAssertEqual(Set(kept.map(\.description)), ["nl-BE"])
        let redactor = try Redactor(RedactRules(known: [Secret("hunter2")]))
        await withTaskGroup(of: Bool.self) { group in
            for _ in 0..<8 {
                group.addTask {
                    (0..<100).allSatisfy { _ in (try? redactor.redact("a hunter2").text) == "a [REDACTED]" }
                }
            }
            for await isRedacted in group { XCTAssertTrue(isRedacted) }
        }
    }

    func testARefusalLeavesTheModuleAsItWas() throws {
        for _ in 0..<100 { XCTAssertThrowsError(try LanguageTag("not a tag")) }
        XCTAssertEqual(try LanguageTag("nl").description, "nl")
        XCTAssertThrowsError(try LanguageTag(utf8: [0xFF])) { XCTAssertEqual(($0 as? TagError)?.kind, "not_utf8") }
        XCTAssertThrowsError(try LanguageTag(utf8: []))
    }

    func testTheVersionIsTheCrates() throws {
        let manifest = String(decoding: try Vectors.bytes("Cargo.toml"), as: UTF8.self)
        XCTAssertTrue(manifest.contains("\nversion = \"\(Lunarlight.version)\"\n"), Lunarlight.version)
    }
}
