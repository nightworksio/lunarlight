import Foundation
import Lunarlight
import LunarlightRedact
import LunarlightSecret
import XCTest

/// The time a test tells, which it moves.
final class Told: @unchecked Sendable {
    private let lock = NSLock()
    private var moment: Date

    init(_ moment: Date = Date(timeIntervalSince1970: 0)) { self.moment = moment }

    var now: Date {
        get { lock.withLock { moment } }
        set { lock.withLock { moment = newValue } }
    }
}

/// `vectors/redact`, answered by the module.
final class RedactTests: XCTestCase {
    func testEveryVectorIsAnsweredAsItExpects() throws {
        answerEvery(try Vectors.read("redact", hasSeams: true)) { vector in
            do {
                return .ok(try RedactTests.answer(vector.input))
            } catch let refused as RedactError {
                return .error(refused.kind)
            } catch let refused as EngineError where refused.kind == EngineError.request {
                // A setting of the values learned that the engine cannot take.
                return .error(refused.kind)
            }
        }
    }

    // MARK: The rules

    private static func keys(_ given: JSON) throws -> Keys {
        var keys = Keys.none
        for set in given["sets"]?.asTexts ?? [] {
            switch set {
            case "credentials": keys = keys.and(.credentials)
            case "private_content": keys = keys.and(.privateContent)
            case "settings": keys = keys.and(.settings)
            default: throw Unanswerable("\(set) is no set of keys")
            }
        }
        return keys.named(given["named"]?.asTexts ?? []).holding(given["holding"]?.asTexts ?? [])
            .ending(given["ending"]?.asTexts ?? [])
    }

    static func shape(_ given: JSON) throws -> Shape {
        let name = try given.string("name")
        if let after = given["after"]?.asText { return try Shape(name, segmentAfter: after) }
        let proofs = given["proof"]?.asTexts ?? given["proof"]?.asText.map { [$0] } ?? []
        return try Shape(
            name, pattern: try given.string("pattern"), proofs: proofs,
            checksum: given["checksum"]?.asText.flatMap(Shape.Checksum.init(rawValue:)))
    }

    private static func secret(_ given: JSON) throws -> Secret {
        let secret = Secret(try given.string("value"), named: given["name"]?.asText)
        guard let expires = given["expires"]?.asText else { return secret }
        return secret.expiring(at: try moment(expires))
    }

    private static func rules(_ input: JSON) throws -> RedactRules {
        let given = input.at("rules")
        var rules = RedactRules()
        rules.marker = given["marker"]?.asText
        rules.namesKnown = given["named_known"]?.asBool ?? false
        rules.keys = try given["keys"].map(keys)
        rules.shapes = try given["shapes"]?.items?.map(shape)
        for known in given["known"]?.items ?? [] {
            if let text = known["replacement"]?.asText {
                rules.replaced.append((text: text, known: [try secret(known)]))
            } else {
                rules.known.append(try secret(known))
            }
        }
        rules.shortestKnown = given["shortest_known"]?.asInt
        rules.references = try given["references"].map(keys)
        rules.handed = (given["handed"]?.asTexts ?? []).map { Secret($0) }
        rules.markerKey = given["marker_key"]?.asText.map { Secret($0) }
        return rules
    }

    private static func written(_ report: RedactReport) -> JSON {
        .object(report.map { JSON.Member($0.key, .whole($0.value)) })
    }

    // MARK: What is asked

    private static func answer(_ input: JSON) throws -> JSON {
        if let held = input["spell"]?.asText {
            let secret = Secret(held)
            return [
                "spellings": .texts(try secret.spellings().map { $0.expose() }),
                "either_case": .texts(try secret.spellings(inEitherCase: true).map { $0.expose() }),
            ]
        }
        if let name = input["reference"]?.asText { return ["is": .bool(try Reference.isName(name))] }
        if let name = input["holds"]?.asText { return ["is": .bool(try keys(input.at("keys")).holds(name))] }
        if input["gate"] != nil { return try gated(input) }
        if let given = input["alike"] { return try compared(given) }
        if input["learned"] != nil { return try learning(input) }
        return try redacted(input)
    }

    private static func gated(_ input: JSON) throws -> JSON {
        let gate = try Gate(try input.strings("gate").map { Secret($0) })
        if let text = input["finds"]?.asText { return .bool(try gate.finds(in: Array(text.utf8))) }
        if let text = input["checked"]?.asText { return ["text": .text(try gate.check(text).text)] }
        let redactor = try Redactor(try rules(input))
        return ["text": .text(try gate.check(try input.string("redacted"), redactedBy: redactor).text)]
    }

    private static func compared(_ given: JSON) throws -> JSON {
        let fresh = given.at("fresh")
        let hex = fresh["hex"]?.items?.compactMap { $0.asInt.map { UInt32($0) } } ?? [32]
        let alike = try Alike(
            uuids: fresh["uuids"]?.asBool ?? true, hex: hex, moments: fresh["moments"]?.asBool ?? true)
        let difference = try alike.difference(of: given.at("taken"), from: given.at("held"))
        return ["difference": difference.map { JSON.texts($0) } ?? JSON.null]
    }

    private static func redacted(_ input: JSON) throws -> JSON {
        let redactor = try Redactor(try rules(input))
        if input["left_out"] != nil { return .list(try redactor.leftOut().map { $0.map { .text($0) } ?? .null }) }
        if let value = input["value"] {
            let (once, report) = try twice(redactor, value.bytes)
            return ["value": once, "report": report]
        }
        if let given = input["nested"] { return try nested(redactor, given) }
        if let given = input["repeated"] { return try repeated(redactor, given) }
        if let text = input["text"]?.asText { return try redactedText(redactor, text) }
        if let text = input["taken"]?.asText {
            let taken = try redactor.taken(from: text).map { $0.expose() }
            return ["text": .text(try redactor.redact(text).text), "taken": .texts(taken)]
        }
        if let text = input["scan"]?.asText {
            return .list(
                try redactor.scan(text).map {
                    ["rule": .text($0.rule), "offset": .whole($0.offset), "line": .whole($0.line)]
                })
        }
        if let pieces = input["pieces"]?.asTexts {
            let longest = input["longest_line"]?.asInt ?? Redactor.longestLine
            let stream = try redactor.stream(longestLine: longest)
            let (text, report) = try streamed(stream, pieces.map { Array($0.utf8) })
            return ["text": .text(String(decoding: text, as: UTF8.self)), "report": written(report)]
        }
        let lines = try input.strings("lines")
        return .texts(try lines.filter { try redactor.redact($0).text != $0 })
    }

    private static func streamed(_ stream: RedactorStream, _ pieces: [[UInt8]]) throws -> ([UInt8], RedactReport) {
        var out: [UInt8] = []
        for piece in pieces { out.append(contentsOf: try stream.push(piece)) }
        out.append(contentsOf: try stream.finish())
        return (out, try stream.report())
    }

    /// A text redacted: twice is once, a batch answers alike, and so does a
    /// stream wherever it is cut.
    private static func redactedText(_ redactor: Redactor, _ text: String) throws -> JSON {
        let once = try redactor.redact(text)
        let again = try redactor.redact(once.text)
        guard again.text == once.text, again.report.isEmpty else {
            throw Unanswerable("redacting twice is not redacting once: \(again)")
        }
        guard try redactor.redact([text]) == [once] else { throw Unanswerable("the batch answers otherwise") }
        let bytes = Array(text.utf8)
        // A stream removes a line past its bound, and a text has none. So one
        // that is longer is read by a stream that holds all of it, cut at a few
        // places.
        let longest = max(bytes.count, Redactor.longestLine)
        let step = bytes.count > Redactor.longestLine ? bytes.count / 16 + 1 : 1
        for at in stride(from: 0, through: bytes.count, by: step) {
            let stream = try redactor.stream(longestLine: longest)
            let (cut, report) = try streamed(stream, [Array(bytes[..<at]), Array(bytes[at...])])
            guard cut == Array(once.text.utf8), report == once.report else {
                throw Unanswerable("cut at \(at), the stream answers otherwise")
            }
        }
        return ["text": .text(once.text), "report": written(once.report)]
    }

    /// A value redacted, which twice is once.
    private static func twice(_ redactor: Redactor, _ json: [UInt8]) throws -> (JSON, JSON) {
        let (once, report) = try redactor.redact(json: json)
        let (again, nothing) = try redactor.redact(json: once)
        guard again == once, nothing.isEmpty else {
            throw Unanswerable("redacting a value twice is not redacting it once: \(nothing)")
        }
        return (try JSON(reading: once), written(report))
    }

    /// A value within so many lists or objects, which a vector describes.
    private static func nested(_ redactor: Redactor, _ given: JSON) throws -> JSON {
        guard let levels = given["levels"]?.asInt else { throw Unanswerable("no levels") }
        let isLists = try given.string("within") == "list"
        var text = Array(String(repeating: isLists ? "[" : #"{"a":"#, count: levels).utf8)
        text.append(contentsOf: given.at("value").bytes)
        text.append(contentsOf: String(repeating: isLists ? "]" : "}", count: levels).utf8)
        let under = given["under"]?.asText
        if let under { text = Array("{".utf8) + JSON.text(under).bytes + Array(":".utf8) + text + Array("}".utf8) }
        let (whole, report) = try twice(redactor, text)
        var left = whole
        if let under {
            guard let inner = left[under], left.members?.count == 1 else { throw Unanswerable("\(under) is gone") }
            left = inner
        }
        var found = 0
        while let inner = isLists ? left.items : left.members?.filter({ $0.name == "a" }).map(\.value),
            inner.count == 1, isLists || left.members?.count == 1
        {
            left = inner[0]
            found += 1
        }
        var described = (given.members ?? []).filter { $0.name != "levels" && $0.name != "value" }
        described.append(JSON.Member("levels", .whole(found)))
        described.append(JSON.Member("value", left))
        return ["nested": .object(described), "report": report]
    }

    private static func repeated(_ redactor: Redactor, _ given: JSON) throws -> JSON {
        guard let times = given["times"]?.asInt else { throw Unanswerable("no times") }
        let item = given.at("value").written
        let list: String = repeatElement(item, count: times).joined(separator: ",")
        let (once, report) = try twice(redactor, Array("[\(list)]".utf8))
        guard let items = once.items, let first = items.first, items.allSatisfy({ $0 == first }) else {
            throw Unanswerable("the answer is no list of equal items")
        }
        return ["repeated": ["times": .whole(items.count), "value": first], "report": report]
    }

    // MARK: What is learned

    private static func learning(_ input: JSON) throws -> JSON {
        let given = input.at("learned")
        guard let shortest = given["shortest"]?.asInt else { throw Unanswerable("no shortest") }
        var options = Learned.Options(shortest: UInt32(shortest))
        if let margin = given["margin"]?.asInt { options.margin = .seconds(margin) }
        if let retained = given["retained"]?.asInt { options.retained = .seconds(retained) }
        if let many = given["many"]?.asInt { options.crowdedPast = UInt32(many) }
        options.isSpelled = given["spelled"]?.asBool ?? false
        let told = Told()
        let learned: Learned
        if let timed = given["timed"]?.asText, timed == "system" {
            // A timed of system leaves the clock the values are made with.
            learned = try Learned(try rules(input), options)
        } else {
            var clock: (@Sendable () -> Date)?
            if let timed = given["timed"]?.asText {
                told.now = try moment(timed)
                clock = { told.now }
            }
            learned = try Learned(try rules(input), options, clock: clock)
        }
        var answers: [JSON] = []
        for step in input["steps"]?.items ?? [] {
            for member in step.members ?? [] {
                answers.append(try answered(learned, told, member.name, member.value))
            }
        }
        return .list(answers)
    }

    private static func answered(_ learned: Learned, _ told: Told, _ step: String, _ given: JSON) throws -> JSON {
        switch step {
        case "keep": try learned.keep(try secret(given))
        case "keep_until":
            let value = Secret(try given.string("value"), named: given["name"]?.asText)
            try learned.keep(value, until: try moment(try given.string("expires")))
        case "sent":
            var text = SecretText()
            for piece in given.items ?? [] {
                if let held = piece["secret"] {
                    text = text.appending(try secret(held))
                } else {
                    text = text.appending(try piece.string("plain"))
                }
            }
            try learned.sent(text)
        case "at":
            guard let written = given.asText else {
                // Past the last instant the engine reads: what reads it is refused.
                told.now = Date(timeIntervalSince1970: 1e12)
                XCTAssertThrowsError(try learned.crowded()) {
                    XCTAssertEqual(($0 as? EngineError)?.kind, EngineError.request)
                }
                break
            }
            told.now = try moment(written)
        case "crowded": return try learned.crowded().map { JSON.whole($0) } ?? JSON.null
        case "many": return .whole(try learned.many())
        case "text":
            let redacted = try learned.redactor().redact(given.asText ?? "")
            return ["text": .text(redacted.text), "report": written(redacted.report)]
        default: throw Unanswerable("\(step) is no step")
        }
        return .null
    }

    // MARK: Beside the vectors

    func testTheConstantsAreTheCrates() throws {
        let tables = try Vectors.tables("redact")
        XCTAssertEqual(tables["LONGEST_LINE"]?.asInt, Redactor.longestLine)
        XCTAssertEqual(tables["MOST_BYTES"]?.asInt, Reference.mostBytes)
        XCTAssertEqual(tables["MOST_WORD_BYTES"]?.asInt, Reference.mostWordBytes)
        let names = (tables["SHAPES"]?.items ?? []).map { $0.items?.first?.asText }
        XCTAssertEqual(try Shape.standard().map(\.name), names)
        XCTAssertFalse(names.isEmpty)
    }

    func testMostValuesIsTheEnginesBound() throws {
        let redactor = try Redactor()
        func list(_ items: Int) -> [UInt8] {
            let zeros: String = repeatElement("0", count: items).joined(separator: ",")
            return Array("[\(zeros)]".utf8)
        }
        XCTAssertNoThrow(try redactor.redact(json: list(Redactor.mostValues - 1)))
        XCTAssertThrowsError(try redactor.redact(json: list(Redactor.mostValues))) {
            XCTAssertEqual(($0 as? RedactError)?.reason, .tooMany)
        }
    }

    func testAShapeThatCannotBeMadeSaysWhich() {
        XCTAssertThrowsError(try Shape("mine", pattern: "(")) {
            let refused = $0 as? RedactError
            XCTAssertEqual(refused?.reason, .pattern)
            XCTAssertEqual(refused?.name, "mine")
            XCTAssertNotNil(refused?.detail)
        }
    }

    func testWhatIsLearnedOfTheGateIsLookedFor() throws {
        let learned = try Learned(RedactRules(), Learned.Options(shortest: 4))
        try learned.keep(Secret("hunter2"))
        XCTAssertTrue(try learned.gate().finds(in: Array("a hunter2".utf8)))
        XCTAssertFalse(try learned.gate().finds(in: Array("a hunter".utf8)))
        XCTAssertThrowsError(try learned.gate().check("hunter2")) {
            XCTAssertEqual(($0 as? RedactError)?.reason, .leak)
        }
    }

    func testTheClockOfTheSystemLetsAnExpiredSecretGo() throws {
        let learned = try Learned(RedactRules(), Learned.Options(shortest: 4))
        try learned.keep(Secret("hunter2"), until: Date(timeIntervalSince1970: 0))
        XCTAssertEqual(try learned.redactor().redact("a hunter2").text, "a hunter2")
    }

    func testWhatIsKeptUntilAnInstantOutOfRangeIsKeptUntilTheEnd() throws {
        let learned = try Learned(RedactRules(), Learned.Options(shortest: 4))
        try learned.keep(Secret("hunter2"), until: Date(timeIntervalSince1970: 1e15))
        try learned.keep(Secret("correct-horse"), until: Date(timeIntervalSince1970: 253_402_207_200))
        XCTAssertEqual(
            try learned.redactor().redact("a hunter2 and a correct-horse").text, "a [REDACTED] and a [REDACTED]")
    }

    func testASecretIsSpelledAsOneSpellingAsked() throws {
        XCTAssertEqual(try Secret("a b").spelled("base64").expose(), "YSBi")
        XCTAssertThrowsError(try Secret("a b").spelled("url"))
        // A spelling is made from the secret, so it goes where the secret
        // may, for as long as it may.
        let held = try Secret("a b", named: "PIN").only(to: "api.example.com")
            .expiring(at: Date(timeIntervalSince1970: 1_800_000_000))
        let spelled = try [held.spelled("base64")] + held.spellings(inEitherCase: true)
        for spelling in spelled {
            XCTAssertEqual(spelling.name, "PIN")
            XCTAssertEqual(spelling.bound, held.bound)
            XCTAssertEqual(spelling.expires, held.expires)
        }
    }

    func testAValueKeepsItsShape() throws {
        let (value, report) = try Redactor().redact(value: ["password": "x", "kept": [1, nil]])
        XCTAssertEqual(value, ["password": "[REDACTED]", "kept": [1, nil]])
        XCTAssertEqual(report, ["key:password": 1])
    }
}
