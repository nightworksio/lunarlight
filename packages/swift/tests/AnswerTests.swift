import Foundation
import LunarlightSecret
import XCTest

@testable import Lunarlight
@testable import LunarlightCassette
@testable import LunarlightCloudEvents
@testable import LunarlightEgress
@testable import LunarlightHLS
@testable import LunarlightHTTP
@testable import LunarlightLocale
@testable import LunarlightMessageFormat
@testable import LunarlightOpenID
@testable import LunarlightProblem
@testable import LunarlightRedact
@testable import LunarlightSchedule
@testable import LunarlightStatement
@testable import LunarlightTrace
@testable import LunarlightWebhook

/// What an answer of the engine may leave out or say no value for.
private struct Mild {
    /// The members that may be null, a list's items by its name and `[]`.
    var nullable: Set<String> = []
    /// The members that may be left out.
    var omissible: Set<String> = []
    /// The members any value may stand under.
    var any: Set<String> = []
}

/// That an answer of the engine which is not what it should be throws, and is
/// never the mild case: no secret found, no limit, held to no address.
final class AnswerTests: XCTestCase {
    /// Each way `answer` is broken at one place, and where: a member left out,
    /// null, or half, which is no text, no flag, no count, no list and no
    /// object.
    private static func broken(_ answer: JSON, _ name: String, _ mild: Mild) -> [(where: String, answer: JSON)] {
        var found: [(where: String, answer: JSON)] = []
        switch answer {
        case .object(let members):
            for (at, member) in members.enumerated() {
                func with(_ value: JSON?) -> JSON {
                    var changed = members
                    changed.remove(at: at)
                    if let value { changed.insert(JSON.Member(member.name, value), at: at) }
                    return .object(changed)
                }
                if !mild.omissible.contains(member.name) { found.append(("no \(member.name)", with(nil))) }
                for one in inside(member.value, member.name, mild) { found.append((one.where, with(one.answer))) }
            }
        case .list(let items):
            for (at, item) in items.enumerated() {
                for one in inside(item, "\(name)[]", mild) {
                    var changed = items
                    changed[at] = one.answer
                    found.append((one.where, .list(changed)))
                }
            }
        default: break
        }
        return found
    }

    /// The same of a value under `name`.
    private static func inside(_ value: JSON, _ name: String, _ mild: Mild) -> [(where: String, answer: JSON)] {
        if mild.any.contains(name) { return [] }
        var found = broken(value, name, mild)
        if !mild.nullable.contains(name) { found.append(("a null \(name)", .null)) }
        if let half = JSON.double(0.5) { found.append(("half a \(name)", half)) }
        return found
    }

    /// Holds `read` to taking `written` and to throwing for each way it is
    /// broken.
    private func holds(
        _ written: String, _ mild: Mild = Mild(), line: UInt = #line, _ read: (JSON) throws -> Void
    ) throws {
        let answer = try JSON(reading: Array(written.utf8))
        XCTAssertNoThrow(try read(answer), written, line: line)
        var broken = AnswerTests.broken(answer, "", mild)
        XCTAssertFalse(broken.isEmpty, written, line: line)
        broken.append(("null", .null))
        broken.append(("half", try XCTUnwrap(JSON.double(0.5))))
        for one in broken { fails(one.answer, "\(one.where): \(one.answer.written)", line: line, read) }
    }

    private func fails(_ answer: JSON, _ what: String, line: UInt = #line, _ read: (JSON) throws -> Void) {
        XCTAssertThrowsError(try read(answer), what, line: line) {
            XCTAssertEqual(($0 as? EngineError)?.kind, EngineError.fault, "\(what): \($0)", line: line)
        }
    }

    // MARK: The answers that guard something

    func testOnlyNullHoldsAConnectionToNoAddress() throws {
        let mild = Mild(nullable: ["addresses"])
        try holds(#"{"host":"a.example","addresses":["192.0.2.1"]}"#, mild) { _ = try Egress.PassedDial(read: $0) }
        let url = #"[{"plain":"wss://a.example/?t="},{"secret":0}]"#
        try holds(#"{"url":\#(url),"addresses":["192.0.2.1"]}"#, mild) {
            _ = try Egress.PassedHandshake(read: $0, [Secret("x")])
        }
        XCTAssertNil(try Egress.PassedDial(read: ["host": "a", "addresses": .null]).addresses)
        XCTAssertEqual(try Egress.PassedDial(read: ["host": "a", "addresses": []]).addresses, [])
        fails(["url": [["secret": 1]], "addresses": .null], "a secret that was not handed over") {
            _ = try Egress.PassedHandshake(read: $0, [Secret("x")])
        }
    }

    func testOnlyNullLetsACollectorsAnswerBeReadWithoutEnd() throws {
        let headers = #"[["a","b"],["c",[{"secret":0}]]]"#
        try holds(
            #"{"method":"POST","url":[{"secret":0}],"headers":\#(headers),"most":65536}"#, Mild(nullable: ["most"])
        ) { _ = try Export.Head($0, [Secret("x")]) }
    }

    func testAnAnswerThatCannotBeReadTellsNoTextAsClean() throws {
        try holds(#"[{"rule":"shape:jwt","offset":3,"line":1}]"#) { _ = try Redactor.Sighting.each($0) }
        XCTAssertEqual(try Redactor.Sighting.each([]), [])
        let mild = Mild(omissible: ["key:a"])
        try holds(#"[{"text":"b","report":{"key:a":1}}]"#, mild) { _ = try Redactor.Redacted.each($0, of: 1) }
        try holds(#"{"key:a":1}"#, mild) { _ = try LunarlightRedact.counted($0) }
        let one: JSON = ["text": "b", "report": [:]]
        for (answered, asked) in [([], 1), ([one], 0), ([one], 2), ([one, one], 1)] as [([JSON], Int)] {
            fails(.list(answered), "\(answered.count) texts for \(asked)") {
                _ = try Redactor.Redacted.each($0, of: asked)
            }
        }
    }

    func testAStretchThatCannotBeReadIsNoHoursThatDoNotHold() throws {
        // 22:00 on 2026-12-27 and 07:00 on the day after, in UTC.
        let start: JSON = ["milliseconds": .whole(1_798_408_800_000)]
        let end: JSON = ["milliseconds": .whole(1_798_441_200_000)]
        try holds(#"[{"holds":true,"start":\#(start.written),"end":\#(end.written)}]"#) {
            _ = try QuietHours.Stretch.each($0, of: 1)
        }
        XCTAssertEqual(
            try QuietHours.Stretch.each([["holds": false, "start": .null, "end": .null]], of: 1), [nil])
        for one in [
            ["holds": false, "start": start, "end": .null], ["holds": false, "start": .null, "end": end],
            ["holds": true, "start": .null, "end": .null],
            ["holds": true, "start": "2026-12-27T22:00:00Z", "end": end],
            ["holds": true, "start": .whole(1_798_408_800_000), "end": end],
        ] as [JSON] {
            fails([one], one.written) { _ = try QuietHours.Stretch.each($0, of: 1) }
        }
        fails([], "no stretch for a moment") { _ = try QuietHours.Stretch.each($0, of: 1) }
    }

    // MARK: Every other

    func testAnAnswerOfAPlaylistOrARangeIsReadWholeOrNotAtAll() throws {
        try holds(
            #"""
            {"kind":"media","version":"7",
             "tags":[{"line":2,"name":"EXT-X-KEY","value":"URI=\"k\"","attributes":[["URI","\"k\""]]}],
             "addresses":[{"line":2,"role":"attribute","tag":"EXT-X-KEY","attribute":"URI","written":"k",
                           "reference":"k","resolved":"https://a.example/k"}],
             "skipped":[{"line":3,"reason":"comment"}],"variables":[["a","b"]]}
            """#, Mild(nullable: ["version", "value", "tag", "attribute", "resolved"])
        ) { _ = try Playlist(read: $0, from: [], with: [], []) }
        let types = [
            "quoted", "list", "enumerated", "integer", "hex", "hex_bytes", "float", "signed_float", "resolution",
        ]
        try holds(
            #"""
            {"quoted":"a","list":["a"],"enumerated":"a","integer":"1","hex":"0A","hex_bytes":"0a","float":"1.5",
             "signed_float":"-.5","resolution":["1","2"]}
            """#, Mild(nullable: Set(types))
        ) {
            let read = try AttributeValue.Readings(read: $0)
            if read.hexBytes != nil { XCTAssertEqual(read.hexBytes, [10]) }
        }
        try holds(#"{"ranges":[{"first":"0","last":"9","suffix":null}]}"#, Mild(nullable: ["last", "suffix"])) {
            _ = try ByteRange.each($0)
        }
        fails(["ranges": [["first": "9", "last": "0", "suffix": .null]]], "a range that ends before it starts") {
            _ = try ByteRange.each($0)
        }
        try holds(#"{"first":"0","last":"9","complete":"10","written":"bytes 0-9/10"}"#, Mild(nullable: ["complete"])) {
            _ = try ContentRange(read: $0)
        }
        try holds(
            #"{"status":206,"content_range":"bytes 0-9/10","part":{"first":"0","last":"9"}}"#,
            Mild(nullable: ["content_range", "part"])
        ) { _ = try RangeAnswer(read: $0) }
        fails(["status": 206, "content_range": .null, "part": ["first": .null, "last": .null]], "a part of no bytes") {
            _ = try RangeAnswer(read: $0)
        }
    }

    func testAnAnswerOfACassetteOrAnEventIsReadWholeOrNotAtAll() throws {
        for body in [#"{"text":"a"}"#, #"{"base64":"YQ=="}"#] {
            try holds(#"{"status":200,"headers":[["a","b"]],"body":\#(body)}"#, Mild(nullable: ["body"])) {
                _ = try Response(read: $0)
            }
        }
        try holds(#"{"unmatched":["GET /a"],"unused":[{"place":0,"request":{}}]}"#, Mild(any: ["request"])) {
            _ = try Strayed(EngineError(kind: "strayed", message: "", detail: $0))
        }
        let optional = ["datacontenttype", "dataschema", "subject", "time", "extensions", "a", "b", "data"]
        for data in [#"{"json":"1"}"#, #"{"text":"a"}"#, #"{"base64":"YQ=="}"#] {
            let event = #"""
                {"id":"1","source":"/a","type":"t","datacontenttype":"text/plain","dataschema":"https://a.example/",
                 "subject":"s","time":"2026-12-27T00:00:00Z","extensions":{"a":true,"b":"c"},"data":\#(data)}
                """#
            let mild = Mild(omissible: Set(optional))
            try holds(event, mild) { _ = try Event(read: $0) }
            try holds(#"{"mode":"binary","events":[\#(event)]}"#, mild) { _ = try EventMessage.events($0) }
        }
        try holds(#"{"headers":[["a","b"]],"body":"YQ=="}"#) { _ = try EventMessage(read: $0) }
    }

    func testAnAnswerOfAProblemOrAStatementIsReadWholeOrNotAtAll() throws {
        try holds(#"[{"code":"A_E1","what":"a","times":2,"said":"twice"}]"#, Mild(nullable: ["said"])) {
            _ = try Problem.Folded.each($0)
        }
        try holds(#"{"wait_ms":200,"said":"a"}"#, Mild(nullable: ["wait_ms", "said"])) {
            _ = try Retry.Outcome(read: $0)
        }
        for check in [
            #""balanced""#, #"{"unchecked":"no balance"}"#,
            #"{"unbalanced":{"difference":{"minor":1,"currency":"EUR"}}}"#,
        ] {
            try holds(#"{"format":"mt940","statements":[{}],"checks":[\#(check)]}"#, Mild(any: ["statements[]"])) {
                _ = try Statements(read: $0)
            }
        }
        fails(["format": "mt940", "statements": [[:]], "checks": []], "a statement that was not checked") {
            _ = try Statements(read: $0)
        }
    }

    func testAnAnswerOfAWebhookIsReadWholeOrNotAtAll() throws {
        let proven = #"{"scheme":"stripe","proof":"signed","id":"stripe:1","until":{"milliseconds":1798329600000},"#
        try holds(proven + #""key":"1","digest":"00"}"#, Mild(nullable: ["id", "until", "key", "digest"])) {
            _ = try Verified.Proven($0)
        }
        try holds(#"{"endorsed":["1"],"passed_over":["2"]}"#, Mild(nullable: ["endorsed[]"])) {
            _ = try Bot.Endorsement(read: $0)
        }
        try holds(#"[["a","b"]]"#) { _ = try $0.needed(\.asHeaders) }
        try holds(#"{"what":"exp","timing":"expired"}"#, Mild(omissible: ["what", "timing"])) {
            _ = try WebhookRefusal(EngineError(kind: "outside_tolerance", message: "", detail: $0))
        }
    }

    func testAnAnswerOfAnIDTokenIsReadWholeOrNotAtAll() throws {
        try holds(#"{"issuer":"https://a.example","key_id":"1"}"#, Mild(nullable: ["key_id"])) {
            _ = try IDTokenRules.Screened(read: $0)
        }
        try holds(#"{"what":"exp","timing":"expired"}"#, Mild(omissible: ["what", "timing"])) {
            _ = try OpenIDRefusal(EngineError(kind: "outside_tolerance", message: "", detail: $0))
        }
    }

    func testAnAnswerOfALocaleOrAScheduleIsReadWholeOrNotAtAll() throws {
        let word = #"{"word":"Sie","exact":true,"ambiguous":false,"ambiguous_at_start":true}"#
        try holds(#"{"addressing":"words","formal":[\#(word)],"informal":[\#(word)]}"#) {
            _ = try Addressing(read: $0)
        }
        try holds(
            #"{"addressing":"words","marks":[{"address":"formal","word":"Sie","ambiguous":true,"start":0,"end":3}]}"#
        ) { _ = try AddressMarks(read: $0) }
        let parts = ["language", "extlang", "script", "region", "variants", "extensions", "private_use"]
        try holds(
            #"""
            {"language":"nl","extlang":"a","script":"Latn","region":"BE","variants":["b"],"extensions":"u-c",
             "private_use":"x-d"}
            """#, Mild(omissible: Set(parts))
        ) { _ = try LanguageTag.Parts($0) }
        let available = [try LanguageTag("nl")]
        XCTAssertEqual(try LanguageTag.chosen(0, available), available[0])
        for place in [1, -1, .null, "0"] as [JSON] {
            fails(place, place.written) { _ = try LanguageTag.chosen($0, available) }
        }
        try holds(
            #"{"minute":[0],"hour":[1,2],"day":[1],"month":[1],"weekday":[0],"either_day":false}"#
        ) { _ = try Cron("0 1,2 * * *", read: $0) }
    }

    func testAnAnswerOfAMessageIsReadWholeOrNotAtAll() throws {
        let place = #""start":0,"end":1"#
        try holds(#"{"n":{"kinds":["number"],\#(place)}}"#, Mild(omissible: ["n"])) { _ = try Message.arguments($0) }
        try holds(#"[{"kind":"k","name":"n","meant":"one",\#(place)}]"#, Mild(nullable: ["meant"])) {
            _ = try Message.findings($0)
        }
        try holds(#"{"text":"a","parts":["a"],"errors":[{"kind":"k","line":1,\#(place)}]}"#, Mild(any: ["parts[]"])) {
            _ = try MessageFormatter.Formatted(read: $0)
        }
        try holds(#"{"one":"n = 1"}"#, Mild(omissible: ["one"])) { _ = try PluralRules.categories($0) }
        try holds(
            #"{"one":{"integers":["1"],"decimals":["1.0"],"more_integers":false,"more_decimals":true}}"#,
            Mild(omissible: ["one"])
        ) { _ = try PluralRules.samples($0) }
        let input = #"{"value":{"number":"1"},"options":{"o":{"value":["a"],"options":{}}}}"#
        try holds(
            #"{"call":"format","locale":"en","operand":\#(input),"options":{"o":\#(input)},"variable":["o"]}"#,
            Mild(nullable: ["operand"], omissible: ["o"])
        ) { _ = try MessageFormatter.Asked($0) }
        try holds(
            #"{"call":"select","locale":"en","value":\#(input),"keys":["one"]}"#, Mild(omissible: ["o"])
        ) { _ = try MessageFormatter.Asked($0) }
    }

    func testAnAnswerOfATraceIsReadWholeOrNotAtAll() throws {
        try holds(#"{"trace_id":"a","span_id":"b","sampled":true,"remote":false,"members":[["a","b"]]}"#) {
            _ = try SpanContext(read: $0)
        }
        try holds(#"{"trace_id":"a","parent_id":"b","sampled":true}"#) { _ = try SpanContext(parent: $0) }
        try holds(#"{"ended":1,"dropped":0,"undrawn":0,"sent":0,"rejected":0,"failed":0}"#) {
            _ = try TraceCounts($0)
        }
        try holds(#"{"records":1,"may_pass":true,"status":500}"#, Mild(omissible: ["records", "status"])) {
            _ = try ExportError(EngineError(kind: "refused", message: "", detail: $0))
        }
    }

    func testARefusalWhoseDetailCannotBeReadIsAFault() throws {
        try holds(#"{"name":"mine","reason":"open"}"#, Mild(omissible: ["name", "reason"])) {
            _ = try RedactError(EngineError(kind: "pattern", message: "", detail: $0))
        }
        for detail in [[:], ["line": 1], ["line": "1", "at": 0]] as [JSON] {
            fails(detail, detail.written) { detail in
                try LunarlightHLS.refusing { throw EngineError(kind: "malformed", message: "", detail: detail) }
            }
        }
    }

    // MARK: Names

    /// Two names Swift holds to be one, and the engine to be two.
    private static let composed = "caf\u{E9}"
    private static let decomposed = "cafe\u{301}"

    func testASecretsBindingIsReadWholeOrNotAtAll() throws {
        try holds(#"{"hosts":["a.example"],"plain":false}"#) { _ = try Bound(read: $0) }
        XCTAssertEqual(try Bound(read: ["hosts": [], "plain": false]).hosts, [])
        try holds(#"{"reason":"unlisted","secret":"KEY","host":"a.example"}"#, Mild(nullable: ["secret", "host"])) {
            _ = try Misdirected(EngineError(kind: "misdirected", message: "", detail: $0))
        }
        XCTAssertNil(try Misdirected(EngineError(kind: "unlisted", message: "")))
    }

    func testNamesOfOtherBytesAreTwo() throws {
        let read: JSON = .object([
            JSON.Member(AnswerTests.composed, 1), JSON.Member(AnswerTests.decomposed, 2),
        ])
        let report = try LunarlightRedact.counted(read)
        XCTAssertEqual(report.count, 2)
        XCTAssertEqual(report[AnswerTests.composed], 1)
        XCTAssertEqual(report[AnswerTests.decomposed], 2)
        XCTAssertNotEqual(report, [AnswerTests.composed: 2, AnswerTests.decomposed: 1])
        let names = [AnswerTests.decomposed, AnswerTests.composed]
        XCTAssertEqual(report.names.map { Array($0.utf8) }, names.map { Array($0.utf8) })
        XCTAssertEqual(ByName(["b": 1, "a": 2]).description, "[a: 2, b: 1]")
        XCTAssertEqual(ByName<Int>().description, "[:]")

        let input: JSON = ["value": "a", "options": [:]]
        let options: JSON = .object([
            JSON.Member(AnswerTests.composed, input), JSON.Member(AnswerTests.decomposed, input),
        ])
        let asked = try MessageFormatter.Asked(
            ["call": "format", "locale": "en", "operand": .null, "options": options, "variable": []])
        guard case .format(let call) = asked else { return XCTFail("another question") }
        XCTAssertEqual(call.options.count, 2)
        XCTAssertNil(call.operand)
    }

    // MARK: What shows no secret

    private struct Quoting: Error { let connection: String }

    func testARefusalDoesNotShowWhatTheHostThrew() throws {
        let cause = Quoting(connection: "postgres://user:hunter2@db")
        let unkept = try XCTUnwrap(try WebhookRefusal(EngineError(kind: "unkept", message: "m"), cause: cause))
        let unresolved = EgressRefusal(kind: "unresolved", message: "m", cause: cause)
        for one in shown(unkept) + shown(unresolved) { XCTAssertFalse(one.contains("hunter2"), one) }
        XCTAssertEqual("\(unkept) \(unresolved)", "m m")
        XCTAssertNotNil(unkept.cause as? Quoting)
    }

    func testACredentialShowsNothingAndCrossesWhole() throws {
        let credential = Secret("hunter2", named: "API_KEY").credential
        for one in shown(credential) { XCTAssertFalse(one.contains("hunter2") || one.contains("104"), one) }
        for value in ["hunter2-hunter2", "hunt\u{E9}r2 \u{1F600} hunter2"] {
            let redactor = try Redactor(RedactRules(known: [Secret(value)]))
            XCTAssertEqual(try redactor.redact("a \(value) b").text, "a [REDACTED] b")
        }
        XCTAssertEqual(try Redactor(RedactRules(known: [Secret("")])).redact("a b").text, "a b")
    }

    func testWhatIsWipedIsZero() {
        var held: [UInt8] = Array("hunter2".utf8)
        wipe(&held)
        XCTAssertEqual(held, [UInt8](repeating: 0, count: 7))
        var none: [UInt8] = []
        wipe(&none)
        XCTAssertEqual(none, [])
    }
}
