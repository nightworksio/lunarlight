import Foundation
import Lunarlight
import LunarlightCloudEvents
import LunarlightDoctor
import LunarlightEgress
import LunarlightOpenID
import LunarlightProblem
import LunarlightRedact
import LunarlightTrace
import LunarlightWebhook
import XCTest

@testable import LunarlightSecret

/// Every way Swift shows a value: as a text, to a debugger, by `dump` and by
/// what reflects it.
func shown(_ value: Any) -> [String] {
    var dumped = ""
    dump(value, to: &dumped)
    var reflected = ""
    for child in Mirror(reflecting: value).children { dump(child.value, to: &reflected) }
    return [
        "\(value)", String(describing: value), String(reflecting: value), "\([value])", "\(Optional(value) as Any)",
        dumped, reflected,
    ]
}

/// `vectors/secret`, answered by the module.
final class SecretVectorTests: XCTestCase {
    func testEveryVectorIsAnsweredAsItExpects() throws {
        answerEvery(try Vectors.read("secret")) { try SecretVectorTests.answer($0) }
    }

    /// Holds a case to asking of nothing the runner does not answer.
    fileprivate static func only(_ names: Set<String>, _ input: JSON) throws {
        for member in input.members ?? [] where !names.contains(member.name) {
            throw Unanswerable("\(member.name) is nothing the runner answers")
        }
    }

    private static func answer(_ vector: Vector) throws -> JSON {
        let input = vector.input
        switch vector.kind {
        case "bound":
            if vector.name.hasPrefix("bound/read/") { return try boundRead(input) }
            guard vector.name.hasPrefix("bound/sent/") else { throw Unanswerable("\(vector.name) is of no kind") }
            return .ok(try boundSent(input))
        case "setting":
            try only(["name"], input)
            return .ok(["secret": .bool(Secret.isNamed(by: try input.string("name")))])
        case "withheld":
            try only(["lines"], input)
            return .ok(.list(try input.strings("lines").map(withheld)))
        case "strict":
            try only(["strict"], input)
            return .ok(.list(try input.strings("strict").map(strictly)))
        case "excerpt":
            try only(["said", "most"], input)
            guard let most = input["most"]?.asInt else { throw Unanswerable("no most") }
            return .ok(.text(Withholder.standard.excerpt(try input.string("said"), most: most)))
        case "whole": return .ok(try whole(input))
        case "address":
            try only(["address"], input)
            return .ok(.text(try text(input["address"]).withoutCredentials()))
        case "path":
            try only(["path"], input)
            return .ok(.text(Withholder.standard.pathWithoutCredentials(try input.string("path"))))
        case "drawn":
            try only(["texts"], input)
            return .ok(
                .list(
                    try input.strings("texts").map { text in
                        [
                            "address": .text(SecretText(text).withoutCredentials()),
                            "path": .text(Withholder.standard.pathWithoutCredentials(text)),
                        ]
                    }))
        case "repeated": return .ok(try repeated(input))
        case "without-secrets": return .ok(.text(try takenOut(input)))
        case "redaction":
            try only(["redaction"], input)
            return .ok(.text(input["redaction"]?.asText.map(Secret.redaction(of:)) ?? Secret.redacted))
        case "expired":
            try only(["expires", "at"], input)
            var secret = Secret("hunter2", named: "TOKEN")
            if let expires = input["expires"]?.asText { secret = secret.expiring(at: try moment(expires)) }
            return .ok(["expired": .bool(secret.hasExpired(at: try moment(try input.string("at"))))])
        case "same":
            try only(["held", "presented"], input)
            let held = Secret(try input.string("held"))
            return .ok(["matches": .bool(held.matches(try input.string("presented").utf8))])
        default: throw Unanswerable("\(vector.name) is of no kind")
        }
    }

    /// How much is shown of a long text of each piece, alone and behind a
    /// long word.
    private static func repeated(_ input: JSON) throws -> JSON {
        try only(["repeated", "front", "bytes"], input)
        guard let bytes = input["bytes"]?.asInt else { throw Unanswerable("no bytes") }
        let word = String(repeating: try input.string("front"), count: bytes)
        let shown = { (text: String) -> JSON in
            [
                "address": .whole(SecretText("https://a/\(text)").withoutCredentials().utf8.count),
                "path": .whole(Withholder.standard.pathWithoutCredentials(text).utf8.count),
                "withheld": .whole(Withholder.standard.withheld(everyLineOf: text).utf8.count),
            ]
        }
        return .list(
            try input.strings("repeated").map { piece in
                let alone = String(repeating: piece, count: bytes / piece.utf8.count)
                return ["alone": shown(alone), "behind": shown(word + alone)]
            })
    }

    private static func withheld(_ line: String) throws -> JSON {
        let standard = Withholder.standard
        guard let worded = Withholder(marker: "(set, not shown)") else { throw Unanswerable("a marker is refused") }
        var login = JSON.null
        if let found = Login(in: line) {
            login = [.text(found.scheme), .text(found.login.expose()), .text(found.rest)]
        }
        return [
            "withheld": .text(standard.withheld(line)), "text": .text(standard.withheld(everyLineOf: line)),
            "query": .text(standard.withoutQuery(line)), "credentials": .text(standard.withoutCredentials(line)),
            "none": .text(standard.withheld(line, vouchedFor: { _ in false })),
            "all": .text(standard.withheld(line, vouchedFor: { _ in true })),
            "secret": .bool(Secret.isNamed(by: line)), "login": login,
            "worded": .text(worded.withheld(everyLineOf: line)), "marker": .bool(Withholder(marker: line) != nil),
        ]
    }

    private static func strictly(_ line: String) throws -> JSON {
        let strict = Withholder.standard.strict()
        guard let worded = Withholder(marker: "(set, not shown)") else { throw Unanswerable("a marker is refused") }
        return [
            "withheld": .text(strict.withheld(line)),
            "all": .text(strict.withheld(line, vouchedFor: { _ in true })),
            "credentials": .text(strict.withoutCredentials(line)),
            "path": .text(strict.pathWithoutCredentials(line)),
            "worded": .text(worded.strict().withheld(everyLineOf: line)),
        ]
    }

    private static func takenOut(_ input: JSON) throws -> String {
        try only(["text", "secrets", "named"], input)
        let secrets = try (input["secrets"]?.items ?? []).map { given in
            try only(["value", "name"], given)
            return Secret(try given.string("value"), named: given["name"]?.asText)
        }
        guard let isNamed = input["named"]?.asBool else { throw Unanswerable("named is no flag") }
        let text = try input.string("text")
        if isNamed { return withoutSecrets(text, secrets) }
        return withoutSecrets(text, secrets, standIn: { _ in Secret.redacted })
    }

    /// The text whose pieces `given` writes.
    private static func text(_ given: JSON?) throws -> SecretText {
        guard let pieces = given?.items else { throw Unanswerable("no pieces") }
        return SecretText(
            try pieces.map { piece in
                if let plain = piece["plain"]?.asText {
                    try only(["plain"], piece)
                    return .plain(plain)
                }
                try only(["value", "name", "bound"], piece)
                let held = Secret(try piece.string("value"), named: piece["name"]?.asText)
                return .secret(try boundInTurn(held, piece["bound"]))
            })
    }

    /// `secret`, bound in turn to each of the bindings `given` lists.
    private static func boundInTurn(_ secret: Secret, _ given: JSON?) throws -> Secret {
        try (given?.items ?? []).reduce(secret) { held, given in
            try only(["hosts", "plain"], given)
            let bound = try Bound(try given.strings("hosts"))
            return held.bound(to: given["plain"]?.asBool == true ? bound.overPlain() : bound)
        }
    }

    private static func whole(_ input: JSON) throws -> JSON {
        try only(["pieces", "derived"], input)
        let text = try text(input["pieces"])
        let made = input["derived"]?.asText.map(text.derived) ?? text.whole()
        let bound = made.bound.map { ["hosts": .texts($0.hosts), "plain": .bool($0.takesPlain)] as JSON }
        return [
            "value": .text(made.expose()), "name": .optional(made.name), "bound": bound ?? JSON.null,
            "printed": .bool(shown(made).contains { $0.contains(made.expose()) }),
        ]
    }

    private static func boundRead(_ input: JSON) throws -> JSON {
        try only(["hosts"], input)
        do {
            return .ok(.texts(try Bound(try input.strings("hosts")).hosts))
        } catch let refused as HostRefusal {
            return [
                "error": .text(refused.kind), "place": .whole(refused.place), "reason": .text(refused.reason.rawValue),
                "at": .whole(refused.offset),
            ]
        }
    }

    private static func boundSent(_ input: JSON) throws -> JSON {
        try only(["bound", "name", "value", "host", "secure", "derived"], input)
        let value = try input.string("value")
        var secret = try boundInTurn(Secret(value, named: input["name"]?.asText), input["bound"])
        if input["derived"]?.asBool == true { secret = secret.derived("\(value)-derived") }
        var printed = shown(secret) + shown(secret.bound as Any) + shown(secret.carried as Any)
        var refused = JSON.null
        do {
            try secret.check(host: input["host"]?.asText, secure: input["secure"]?.asBool ?? false)
        } catch let misdirected as Misdirected {
            refused = [
                "kind": .text(misdirected.kind), "secret": .optional(misdirected.secret),
                "host": .optional(misdirected.host),
            ]
            printed += shown(misdirected) + [misdirected.message, misdirected.localizedDescription]
        }
        return ["refused": refused, "printed": .bool(printed.contains { $0.contains(value) })]
    }

    func testAnInputTheRunnerDoesNotKnowIsRefused() {
        for (name, input) in [
            ("setting/a", ["name": "a", "more": 1]), ("guess/a", []), ("bound/guess/a", []),
            ("bound/read/a", ["hosts": [], "more": 1]),
            ("bound/sent/a", ["bound": [["hosts": [], "plain": false, "more": 1]], "value": "v"]),
        ] as [(String, JSON)] {
            let vector = Vector(name: name, input: input, expect: .null)
            XCTAssertThrowsError(try SecretVectorTests.answer(vector), name) { XCTAssertTrue($0 is Unanswerable) }
        }
    }

    func testTheConstantsAreTheCrates() throws {
        let tables = try Vectors.tables("secret")
        XCTAssertEqual(Secret.redacted, tables["REDACTED"]?.asText)
        XCTAssertEqual(Secret.redactedPrefix, tables["REDACTED_PREFIX"]?.asText)
        XCTAssertEqual(Secret.redaction(of: "X"), "\(try tables.string("NAMED"))X]")
        XCTAssertEqual(Secret.standInValue, tables["STAND_IN"]?.asText)
        XCTAssertEqual(Withholder.jwt, tables["JWT"]?.asText)
        XCTAssertEqual(Withholder.keyLength, tables["KEY_LENGTH"]?.asInt)
        let pieces: JSON = [
            "COMMIT": .whole(KeyPieces.commit), "JOINTS": .text(KeyPieces.joints),
            "MOST_NUMBER": .whole(KeyPieces.mostNumber), "SHORT": .whole(KeyPieces.short),
        ]
        XCTAssertTrue(Vectors.same(pieces, tables.at("KEY_PIECES")), tables.at("KEY_PIECES").written)
        XCTAssertEqual(segmentNames, try tables.strings("SEGMENT_WORDS"))
        XCTAssertEqual(keyNames, try tables.strings("KEY_NAMES"))
        XCTAssertEqual(commitWords, try tables.strings("COMMIT_WORDS"))
        XCTAssertEqual(kindedPrefixes, try tables.strings("KEY_KINDED"))
        let prefixes = JSON.object(
            keyPrefixes.map { prefix, body in
                JSON.Member(prefix, ["joints": .text(body.joints), "least": .whole(body.least)])
            })
        XCTAssertTrue(Vectors.same(prefixes, tables.at("KEY_PREFIXES")), "the vendors' prefixes differ")
        XCTAssertEqual(Secret.credentialWords, try tables.strings("CREDENTIAL_WORDS"))
        XCTAssertEqual(Secret.accountWords, try tables.strings("ACCOUNT_WORDS"))
        XCTAssertEqual(Secret.wholeWords, try tables.strings("WHOLE_WORDS"))
        XCTAssertEqual(Secret.headers, try tables.strings("SECRET_HEADERS"))
    }

    // MARK: The parts the module reads for itself

    func testEveryCodePointIsReadAsTheCrateReadsIt() throws {
        let tables = try Vectors.tables("secret")
        XCTAssertEqual(unicodeVersion, tables["UNICODE_VERSION"]?.asText)
        let held: [(String, (UInt32) -> Bool)] = [
            ("ALPHABETIC", isAlphabetic), ("LOWERCASE", isLowercase), ("NUMERIC", { holds(numeric, $0) }),
            ("WHITE_SPACE", isWhite),
        ]
        for (name, isHeld) in held {
            var ranges: [String] = []
            var first: UInt32?
            // One past the last code point, so that a range that ends there
            // is ended.
            for value in UInt32(0)...0x110000 {
                let isIn = value < 0x110000 && isHeld(value)
                if isIn, first == nil { first = value }
                if !isIn, let from = first {
                    ranges.append(String(format: "%04X..%04X", from, value - 1))
                    first = nil
                }
            }
            XCTAssertTrue(ranges == (try tables.strings(name)), "\(name) differs from the crate's")
        }
    }

    func testTheJWTPatternFindsWhatTheWithholderFinds() throws {
        let pieces = try Vectors.tables("secret").strings("JWT_PIECES")
        let pattern = try NSRegularExpression(pattern: Withholder.jwt)
        guard let withholder = Withholder(marker: "#") else { return XCTFail("a marker is refused") }
        var texts = [""]
        for _ in 1...4 {
            texts = texts.flatMap { text in pieces.map { text + $0 } }
            var wrong: [String] = []
            for text in texts {
                let written = NSString(string: text)
                var found = ""
                var at = 0
                for match in pattern.matches(in: text, range: NSRange(location: 0, length: written.length)) {
                    let token = match.range(at: 1)
                    found += written.substring(with: NSRange(location: at, length: token.location - at)) + "#"
                    at = token.location + token.length
                }
                found += written.substring(from: at)
                if withholder.withoutTokens(Array(text.utf8)) != Array(found.utf8) { wrong.append(text) }
            }
            XCTAssertEqual(wrong.prefix(5), [], "the withholder and the pattern find other tokens")
        }
    }

    func testAJWTBehindAGluedNameOrAJSONEscapeIsWithheldAndItsRunReadOnce() {
        let token = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ4In0.c2lnbmF0dXJl"
        let marker = Secret.redacted
        let standard = Withholder.standard
        XCTAssertEqual(standard.withheld("cookie session-\(token)"), "cookie session-\(marker)")
        XCTAssertEqual(standard.withheld("my_app-session_\(token)"), "my_app-session_\(marker)")
        XCTAssertEqual(
            standard.withheld(#"{\u0022jwt\u0022:\u0022"# + token + #"\u0022}"#),
            #"{\u0022jwt\u0022:\u0022"# + marker + #"\u0022}"#)
        for kept in ["a_b-c_d-\(token)", #"\u002"# + token, "x1234\(token)"] {
            XCTAssertEqual(standard.withheld(kept), kept, "a token glued to a word was taken")
        }
        let runs = [
            String(repeating: "-eyJ_eyJ", count: 25_000),
            String(repeating: "a-eyJhbGciOiIifQ", count: 12_500) + ".eyJ",
        ]
        for run in runs { XCTAssertEqual(standard.withheld(run), run) }
    }
}

/// What the vectors do not ask of the rules: how long they take.
final class SecretTimeTests: XCTestCase {
    /// Holds `read` to reading once a text of each piece of
    /// `vectors/secret/repeated/`, and one with a long word in front: that
    /// takes a part of a second, and once for each piece in it, many.
    ///
    /// A build that measures coverage on a busy machine takes longer for every
    /// text, so one that takes long is held to a text of a quarter of it: read
    /// once it takes four times that, and read for each piece sixteen times. A
    /// machine that pauses in one measure does not in each of three, and a text
    /// that is read for each piece is slow in all of them.
    static func readsOnce(file: StaticString = #filePath, line: UInt = #line, _ read: (String) -> Void) throws {
        let bytes = 10_000
        let pieces = try Vectors.read("secret").filter { $0.kind == "repeated" }
            .flatMap { try $0.input.strings("repeated") }
        XCTAssertFalse(pieces.isEmpty, file: file, line: line)
        for piece in pieces {
            for word in ["", "a"] {
                func took(_ bytes: Int) -> Duration {
                    let repeated = String(repeating: piece, count: bytes / piece.utf8.count)
                    let text = String(repeating: word, count: bytes) + repeated
                    return ContinuousClock().measure { read(text) }
                }
                let once = (1...3).contains { _ in
                    let whole = took(bytes)
                    return whole < .seconds(1) || whole < took(bytes / 4) * 8
                }
                XCTAssertTrue(once, "\(piece) behind \"\(word)\" is read again and again", file: file, line: line)
            }
        }
    }

    func testALongTextIsReadOnceWhateverItRepeats() throws {
        try SecretTimeTests.readsOnce { text in
            _ = Withholder.standard.withheld(text)
            _ = Withholder.standard.withheld(everyLineOf: text)
            _ = SecretText("https://a/\(text)").withoutCredentials()
            _ = Withholder.standard.pathWithoutCredentials(text)
        }
    }
}

/// `vectors/http/credential/header`, answered by the module.
final class SecretHeaderTests: XCTestCase {
    func testEveryHeaderIsShownAsItExpects() throws {
        let vectors = try Vectors.read("http").filter { $0.name.hasPrefix("credential/header/") }
        answerEvery(vectors) { vector in
            let input = vector.input
            try SecretVectorTests.only(["name", "value", "credential", "named"], input)
            let name = try input.string("name")
            var value = SecretText(try input.string("value"))
            if let credential = input["credential"]?.asText {
                value = value.appending(Secret(credential, named: input["named"]?.asText))
            }
            return .ok(.text(shownValue("\(SecretHeader(name, value))", name)))
        }
    }

    /// What `line` shows after the name of its header.
    private func shownValue(_ line: String, _ name: String) -> String {
        XCTAssertTrue(line.hasPrefix("\(name): "), line)
        return String(decoding: line.utf8.dropFirst(name.utf8.count + 2), as: UTF8.self)
    }

    func testEveryDrawnValueIsShownAsTheCrateShowsIt() throws {
        let vectors = try Vectors.read("http").filter { $0.name.hasPrefix("credential/drawn/") }
        answerEvery(vectors) { vector in
            try SecretVectorTests.only(["name", "texts"], vector.input)
            let name = try vector.input.string("name")
            let texts = try vector.input.strings("texts")
            return .ok(.texts(texts.map { shownValue("\(SecretHeader(name, SecretText($0)))", name) }))
        }
    }

    func testEveryNameOfAHeaderIsReadAsTheCrateReadsIt() throws {
        let vectors = try Vectors.read("http").filter { $0.name.hasPrefix("credential/names/") }
        answerEvery(vectors) { vector in
            try SecretVectorTests.only(["texts"], vector.input)
            return .ok(.list(try vector.input.strings("texts").map { .bool(withholdsValue(ofHeader: $0)) }))
        }
    }

    func testTheLinesOfAHeaderAreReadAsOneList() throws {
        let vectors = try Vectors.read("http").filter { $0.name.hasPrefix("credential/lines/") }
        answerEvery(vectors) { vector in
            try SecretVectorTests.only(["name", "lines"], vector.input)
            let name = try vector.input.string("name")
            let headers = try vector.input.strings("lines").map { SecretHeader(name, SecretText($0)) }
            return .ok(.texts(SecretHeader.shown(headers).map { shownValue($0, name) }))
        }
    }

    func testALongHeaderIsReadOnceWhateverItRepeats() throws {
        let headers = [
            ("Cookie", ""), ("Link", ""), ("Link", "<"), ("Link", "<a>;b="), ("Link", "<a>;b=\""), ("Location", ""),
            ("Refresh", "0;url="), ("Sec-WebSocket-Protocol", ""), ("X-Other", ""),
        ]
        for (name, opens) in headers {
            try SecretTimeTests.readsOnce { _ = SecretHeader(name, SecretText(opens + $0)).description }
        }
        try SecretTimeTests.readsOnce { _ = withholdsValue(ofHeader: $0) }
    }

    func testTheHeadersThatCarryACredentialAreTheCrates() throws {
        let withheld = try Vectors.tables("http").at("WITHHELD")
        XCTAssertEqual(credentialHeaders.sorted(), try withheld.strings("HEADERS"))
        XCTAssertEqual(namedHeaders.sorted(), try withheld.strings("NAMED"))
        XCTAssertEqual(addressHeaders.sorted(), try withheld.strings("ADDRESSES"))
        XCTAssertEqual(openKeys, try withheld.strings("OPEN_KEYS"))
        XCTAssertEqual(addressLastWords, try withheld.strings("ADDRESS_LAST_WORDS"))
        XCTAssertEqual(credentialHeaderWords, try withheld.strings("WORDS"))
        XCTAssertEqual(openWords, try withheld.strings("OPEN_WORDS"))
        XCTAssertEqual(openEnds, try withheld.strings("OPEN_ENDS"))
        XCTAssertEqual(authorizationSchemes, try withheld.strings("SCHEMES"))
        XCTAssertEqual(protocolNames, try withheld.strings("PROTOCOL_NAMES"))
        XCTAssertEqual(credentialEndings, try Vectors.tables("redact").strings("CREDENTIAL_ENDINGS"))
    }

    func testAMarkerStaysAndWhatOnlyLooksLikeOneGoes() {
        let token = Secret("hunter2", named: "API_TOKEN")
        XCTAssertEqual(
            "\(SecretHeader("Authorization", "Bearer \(token)"))", "Authorization: Bearer [REDACTED:API_TOKEN]")
        let longest = "[REDACTED:\(String(repeating: "A", count: longestMarkerName))]"
        for kept in ["[REDACTED]", "[REDACTED:A]", longest] {
            XCTAssertEqual("\(SecretHeader("x-api-key", SecretText(kept)))", "x-api-key: \(kept)")
        }
        let longer = "[REDACTED:\(String(repeating: "A", count: longestMarkerName + 1))]"
        for taken in ["[REDACTED:]", "[REDACTED:a b]", "[REDACTED:a]b]", "[REDACTED:a", "[REDACTED]a", longer] {
            XCTAssertEqual("\(SecretHeader("x-api-key", SecretText(taken)))", "x-api-key: [REDACTED]")
        }
    }
}

/// What the vectors leave out of how a line and an excerpt are withheld.
final class WithholderTests: XCTestCase {
    private let redacted = Secret.redacted

    func testAPassphraseUnderACredentialsNameInSmallLettersIsWithheldWhole() {
        XCTAssertEqual(Withholder.standard.withheld("password: correct horse battery staple"), "password: \(redacted)")
        XCTAssertEqual(Withholder.standard.withheld("passphrase=correct horse battery"), "passphrase= \(redacted)")
        XCTAssertEqual(Withholder.standard.withheld("tokens: two words"), "tokens: \(redacted)")
        for line in [
            "Password: the account is locked until tomorrow", "Secret: the vault answered nothing",
            "session: the cookie had expired", "passwordless: the link was sent",
        ] {
            XCTAssertEqual(Withholder.standard.withheld(line), line, "a sentence lost its words")
        }
    }

    func testAWordThatRunsPastWhatIsReadIsWithheldWhereTheExcerptReachesIt() throws {
        // A JWT is known by the `.` after its claims, which is past what is read.
        let token = "eyJhbGciOiJIUzI1NiJ9.eyJ\(String(repeating: "x", count: 1100)).c2lnbmF0dXJl"
        XCTAssertEqual(Withholder.standard.excerpt("refused \(token)", most: 256), "refused \(redacted)")
        XCTAssertEqual(Withholder.standard.excerpt("refused \(token)", most: 5), "refus")
        let word = String(repeating: "z", count: 2000)
        XCTAssertEqual(Withholder.standard.excerpt(word, most: 300), redacted)
        let worded = try XCTUnwrap(Withholder(marker: "(set, not shown)"))
        XCTAssertEqual(worded.excerpt(word, most: 300), "(set, not shown)")
    }

    func testAFrontOfAProjectsOwnMarkerIsAValue() throws {
        let hidden = try XCTUnwrap(Withholder(marker: "hidden"))
        XCTAssertEqual(hidden.withheld("password: hid"), "password: hidden")
        XCTAssertEqual(hidden.withheld("refused: api_key=h"), "refused: api_key=hidden")
        XCTAssertEqual(hidden.withheld("password: hidden"), "password: hidden")
    }

    func testWhatTheRulesWithholdAStrictReadingWithholdsToo() {
        let plain = Withholder.standard
        let strict = plain.strict()
        XCTAssertEqual([plain.isStrict, strict.isStrict, strict.strict().isStrict], [false, true, true])
        XCTAssertEqual(plain.pathWithoutCredentials("/rsskey/x"), "/rsskey/x")
        XCTAssertEqual(strict.pathWithoutCredentials("/rsskey/x"), "/rsskey/\(redacted)")
        let parts = ["monkey", "deploy-token", "token", "x", "commit", "", "4f3c2b1a4f3c2b1a4f3c"]
        for one in parts {
            for two in parts {
                for three in parts {
                    let path = "/\(one)/\(two)/\(three)/y"
                    let shown = plain.pathWithoutCredentials(path).components(separatedBy: "/")
                    let more = strict.pathWithoutCredentials(path).components(separatedBy: "/")
                    XCTAssertEqual(shown.count, more.count, path)
                    XCTAssertTrue(zip(shown, more).allSatisfy { $0 == $1 || $1 == redacted }, path)
                }
            }
        }
    }

    func testATextWhoseReadEndsInWhiteSpaceOrThatEndsThereKeepsItsLastWord() {
        for space in [" ", "\u{3000}"] {
            let read = "refused https://ana:\(String(repeating: "x", count: 986))@host.example and\(space)"
            XCTAssertEqual(read.unicodeScalars.count, 1024)
            // A line with a credential in it is written again without the space at its end.
            let shown = "refused https://\(redacted)@host.example and"
            XCTAssertEqual(Withholder.standard.excerpt("\(read)tail", most: 256), shown)
        }
        let ended = "refused https://ana:\(String(repeating: "x", count: 900))@host.example tail"
        XCTAssertEqual(Withholder.standard.excerpt(ended, most: 256), "refused https://\(redacted)@host.example tail")
    }
}

/// That nothing shows a secret.
final class SecretTests: XCTestCase {
    private static let value = "not-a-real-key-made-for-this-test"
    private let secret = Secret(SecretTests.value, named: "API_KEY")

    private func holds(_ value: Any, _ name: String) {
        for one in shown(value) { XCTAssertFalse(one.contains(SecretTests.value), "\(name) shows its secret") }
    }

    func testNothingThatHoldsASecretShowsIt() throws {
        let text: SecretText = "https://api.example/?key=\(secret)"
        let header = SecretHeader("authorization", SecretText(secret))
        let plain = SecretHeader("authorization", SecretText("Bearer \(SecretTests.value)"))
        var rules = RedactRules(known: [secret])
        rules.handed = [secret]
        rules.markerKey = secret
        let token = IDTokenRules(issuers: ["https://issuer.example"], audiences: ["app"])
            .held(toNonce: secret).held(toAccessToken: secret)
        let holders: [(String, Any)] = [
            ("a secret", secret), ("a secret expiring", secret.expiring(at: Date())), ("a text", text),
            ("its segments", text.segments), ("a header", header), ("a header of plain text", plain),
            ("a key", Key(secret, id: "2026")),
            ("a private key", Key(privatePEM: secret)), ("rules", rules), ("a token's rules", token),
            ("a redactor", try Redactor(rules)), ("a gate", try Gate([secret])),
            ("a handshake", Egress.Handshake(url: text, headers: [header])),
            ("a dial", Egress.Dial(host: "a.example", port: 465, isTLS: true, writes: [secret])),
            ("evidence", Check.Evidence("key", text)),
            (
                "a delivery",
                Delivery(body: Array(SecretTests.value.utf8), headers: [HeaderField("a", SecretTests.value)])
            ),
            (
                "an event",
                try Event(
                    EventAttributes(id: "1", source: "/a", type: "made", contentType: "text/plain"),
                    .text(SecretTests.value))
            ),
            ("a member", Problem.Member("key", .text(SecretTests.value))),
            ("an endpoint", try Endpoint.json(secretURL(), headers: [.init("x-api-key", secret)])),
        ]
        for (name, holder) in holders { holds(holder, name) }
        XCTAssertEqual("\(secret)", "[REDACTED:API_KEY]")
        XCTAssertEqual("\(text)", "https://api.example/?key=[REDACTED:API_KEY]")
    }

    private func secretURL() -> Secret { Secret("https://collector.example/\(SecretTests.value)") }

    func testTheValueLeavesThroughExposeAlone() {
        XCTAssertEqual(secret.expose(), SecretTests.value)
        XCTAssertEqual(("key=\(secret)" as SecretText).expose(), "key=\(SecretTests.value)")
    }

    func testASecretMatchesItsValueAndNothingElse() {
        XCTAssertTrue(secret.matches(SecretTests.value.utf8))
        XCTAssertFalse(secret.matches(SecretTests.value.dropLast().utf8))
        XCTAssertFalse(secret.matches("\(SecretTests.value)s".utf8))
        XCTAssertFalse(secret.matches([UInt8]()))
        let changed = "N\(SecretTests.value.dropFirst())"
        XCTAssertFalse(secret.matches(changed.utf8))
    }

    func testBindingsAreEqualWhereTheirHostsAre() throws {
        let one = try Bound(["api.example", "cdn.example"])
        XCTAssertEqual(one, try Bound(["CDN.example", "api.example"]))
        XCTAssertNotEqual(one, one.overPlain())
        XCTAssertNotEqual(one, try Bound(["api.example"]))
        XCTAssertEqual(Set([one, one.overPlain(), try Bound(["api.example", "cdn.example"])]).count, 2)
    }

    func testSecretsAreEqualWhereAllTheySayIs() throws {
        XCTAssertEqual(secret, Secret(SecretTests.value, named: "API_KEY"))
        XCTAssertNotEqual(secret, Secret(SecretTests.value))
        XCTAssertNotEqual(secret, secret.derived("another"))
        XCTAssertNotEqual(secret, secret.expiring(at: Date()))
        XCTAssertNotEqual(secret, try secret.only(to: "api.example"))
        // Two texts Swift holds to be one are two values.
        XCTAssertNotEqual(Secret("caf\u{E9}"), Secret("cafe\u{301}"))
    }

    func testARequestHeldBackIsSaidInTheWordsOfTheCratesCatalog() throws {
        let hostless =
            "a secret bound to hosts goes to no URL without a host that is a name or an address every reader finds"
        let unlisted = "a secret bound to hosts goes to no other, and evil.example is not one of them"
        let plain = "a secret bound to hosts goes over https alone, and the request to api.example is plain http"
        for (host, isSecure, said) in [
            (nil, true, hostless), ("evil.example", true, unlisted), ("api.example", false, plain),
        ] as [(String?, Bool, String)] {
            for (held, named) in [
                (Secret(SecretTests.value), said), (secret, "\(said), in the secret API_KEY"),
            ] {
                let bound = try held.only(to: "api.example")
                XCTAssertThrowsError(try bound.check(host: host, secure: isSecure)) {
                    XCTAssertEqual(($0 as? Misdirected)?.message, named)
                }
            }
        }
    }

    func testARequestHeldBackIsSaidByTheIdsOfTheCratesCatalog() throws {
        let bound = try secret.only(to: "api.example")
        XCTAssertThrowsError(try bound.check(host: "evil.example", secure: true)) {
            XCTAssertEqual(
                ($0 as? Misdirected)?.said?.written,
                #"{"id":"secret.misdirected.named","arguments":{"refusal":"#
                    + #"{"id":"secret.misdirected.unlisted","arguments":{"host":"evil.example"}},"name":"API_KEY"}}"#
            )
        }
        XCTAssertThrowsError(try Secret(SecretTests.value).only(to: "api.example").check(host: nil, secure: true)) {
            XCTAssertEqual(($0 as? Misdirected)?.said?.written, #"{"id":"secret.misdirected.hostless","arguments":{}}"#)
        }
    }

    func testATextIsHeldToWhatEverySecretInItLetsThrough() throws {
        let bound = try secret.only(to: "api.example")
        XCTAssertNoThrow(try bound.check(host: "api.example", secure: true))
        XCTAssertThrowsError(try bound.check(host: "api.example", secure: false)) {
            XCTAssertEqual(($0 as? Misdirected)?.secret, "API_KEY")
        }
        XCTAssertThrowsError(try bound.check(host: "evil.example", secure: true))
        XCTAssertThrowsError(try bound.only(to: "other.example").check(host: "other.example", secure: true))
    }
}
