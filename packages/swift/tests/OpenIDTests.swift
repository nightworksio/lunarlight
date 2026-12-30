import Foundation
import Lunarlight
import LunarlightOpenID
import LunarlightSecret
import XCTest

/// `vectors/openid`, answered by the module.
final class OpenIDTests: XCTestCase {
    func testEveryVectorIsAnsweredAsItExpects() throws {
        answerEvery(try Vectors.read("openid", hasSeams: true)) { try OpenIDTests.answer($0.input) }
    }

    private static func answer(_ input: JSON) throws -> JSON {
        do {
            let now = try moment(try input.string("now").uppercased())
            return .ok(["id": .text(try checked(input, clock: { now }).id)])
        } catch let refused as OpenIDRefusal {
            guard let timing = refused.timing else { return .error(refused.kind) }
            return ["error": .text(refused.kind), "timing": .text(timing.rawValue)]
        }
    }

    // MARK: What a vector describes

    private static func seconds(_ given: JSON?) -> Duration? { given?.asInt.map { .seconds($0) } }

    /// The rules a vector writes.
    static func rules(_ given: JSON) throws -> IDTokenRules {
        var rules = IDTokenRules(issuers: try given.strings("issuers"), audiences: try given.strings("audiences"))
        if let named = given["profile"]?.asText {
            guard let profile = IDTokenRules.Profile(rawValue: named) else { throw Unanswerable("no \(named)") }
            rules.profile = profile
        }
        if let party = given["party"]?.asText { rules = rules.held(toParty: party) }
        if let nonce = given["nonce"]?.asText { rules = rules.held(toNonce: Secret(nonce)) }
        if let token = given["access_token"]?.asText { rules = rules.held(toAccessToken: Secret(token)) }
        if let code = given["code"]?.asText { rules = rules.held(toCode: Secret(code)) }
        rules.requiresHashes = given["require_hashes"]?.asBool ?? false
        rules.algorithms = given["algorithms"]?.asTexts
        rules.leeway = seconds(given["leeway"])
        if let age = seconds(given["max_age"]) { rules = rules.held(toMaxAge: age) }
        if let lifetime = seconds(given["lifetime"]) { rules = rules.held(toLifetime: lifetime) }
        rules.fewestRSABits = given["fewest_rsa_bits"]?.asInt.map { UInt64($0) }
        for claim in given["claims"]?.members ?? [] {
            guard let pattern = claim.value.asText else { throw Unanswerable("a claim is held to a pattern") }
            rules = rules.held(toClaim: claim.name, pattern)
        }
        return rules
    }

    /// The token a vector writes, held to its rules at the instant `clock`
    /// tells: screened first, where it says so.
    static func checked(_ given: JSON, clock: LunarlightOpenID.Clock) throws -> IDToken {
        let rules = try OpenIDTests.rules(given)
        let token = Secret(try given.string("token"))
        if given["screen"]?.asBool == true { _ = try rules.screen(token, clock: clock) }
        let keys = given["jwks"].flatMap { $0 == JSON.null ? nil : $0.bytes }
        return try rules.check(token, jwks: keys, clock: clock)
    }

    // MARK: The crate's constants and words

    func testTheConstantsAreTheCrates() throws {
        let tables = try Vectors.tables("openid")
        func first(_ key: String) -> [String] { (tables[key]?.items ?? []).compactMap { $0.items?.first?.asText } }
        XCTAssertEqual(OpenIDRefusal.Reason.allCases.map(\.rawValue), first("REFUSALS"))
        XCTAssertEqual(OpenIDRefusal.Timing.allCases.map(\.rawValue), first("TIMINGS"))
        let algorithms = try tables.strings("ALGORITHMS")
        XCTAssertFalse(algorithms.isEmpty)
        for name in algorithms + ["HS256", "none", "rs256"] {
            XCTAssertEqual(try IDTokenRules.isAlgorithm(name), algorithms.contains(name), name)
        }
    }

    /// Each case of the enumeration `name` in the module's source, as its raw
    /// value and what its comment says.
    private static func documented(_ name: String) throws -> [[String]] {
        let source = String(decoding: try Vectors.bytes("packages/swift/openid/Component.swift"), as: UTF8.self)
        var isWithin = false
        var said: [String] = []
        var cases: [[String]] = []
        for line in source.split(separator: "\n") {
            let words = line.split(separator: " ").map(String.init)
            if words.contains("enum") {
                isWithin = words.contains("\(name):")
            } else if words.first == "///" {
                said += words.dropFirst()
                continue
            } else if words.first == "case", isWithin {
                let value = words.count > 2 ? words[3].trimmingCharacters(in: ["\""]) : words[1]
                cases.append([value, said.joined(separator: " ")])
            }
            said = []
        }
        return cases
    }

    /// The engine words a refusal, and the source quotes it, each value of it
    /// as the property that has it.
    func testWhatAReasonSaysIsWhatTheCratesCatalogDoes() throws {
        let tables = try Vectors.tables("openid")
        for (name, key, before) in [("Reason", "REFUSALS", ""), ("Timing", "TIMINGS", "it ")] {
            let held = try (tables[key]?.items ?? []).map { row in
                guard let row = row.asTexts, row.count == 2 else {
                    throw Unanswerable("a reason is a name with what it says")
                }
                var said = "\(before)\(row[1])."
                for value in ["what", "timing"] {
                    said = said.replacingOccurrences(of: "{\(value)}", with: "``OpenIDRefusal/\(value)``")
                }
                return [row[0], said.prefix(1).uppercased() + said.dropFirst()]
            }
            XCTAssertFalse(held.isEmpty)
            XCTAssertEqual(try OpenIDTests.documented(name), held)
        }
    }
}

/// What the vectors do not say of the module.
final class IDTokenTests: XCTestCase {
    private static let at = Date(timeIntervalSince1970: 1_800_000_000)
    private static let issuer = "https://token.actions.example"

    /// The input of the vector of `check/` named `name`.
    private static func vector(_ name: String) throws -> JSON {
        guard let found = try Vectors.read("openid", hasSeams: true).first(where: { $0.name == "check/\(name)" })
        else { throw Unanswerable("no vector is named \(name)") }
        return found.input
    }

    private static func checked(_ name: String) throws -> IDToken {
        try OpenIDTests.checked(try vector(name), clock: { IDTokenTests.at })
    }

    func testATokenSaysWhatItIsAndUntilWhenItIsAccepted() throws {
        let token = try IDTokenTests.checked("accepted")
        XCTAssertEqual(token.issuer, IDTokenTests.issuer)
        XCTAssertEqual(token.subject, "repo:org/plugin:ref:refs/heads/main")
        XCTAssertEqual(token.id, "openid:68a985c3cb3ca2a142ea3a724c797251ff27b6da2a383fce3fb8e57ec95b64c6")
        XCTAssertEqual(token.until, IDTokenTests.at.addingTimeInterval(360))
        XCTAssertEqual(try token.claim("repository"), "org/plugin")
        XCTAssertEqual(try token.claim("repository_id"), "42")
        XCTAssertEqual(try token.claim("ref_protected"), "true")
        XCTAssertNil(try token.claim("nonce"))
        XCTAssertEqual("\(token)", "IDToken(issuer: \(IDTokenTests.issuer))")
    }

    func testATokenThatExpiresPastTheLastInstantIsAcceptedUntilThen() throws {
        let token = try IDTokenTests.checked("expires-past-the-year-9999")
        // The first instant of the year 9999.
        XCTAssertGreaterThanOrEqual(token.until.timeIntervalSince1970, 253_370_764_800)
    }

    func testABearerTokenMayNameNoSubject() throws {
        XCTAssertNil(try IDTokenTests.checked("jwt-without-a-subject-or-an-issue").subject)
    }

    func testTheScreenNamesTheIssuerAndTheKey() throws {
        for (name, key) in [("accepted", "rsa-one"), ("accepted-without-a-key-id", nil)] as [(String, String?)] {
            let given = try IDTokenTests.vector(name)
            let screened = try OpenIDTests.rules(given).screen(
                Secret(try given.string("token")), clock: { IDTokenTests.at })
            XCTAssertEqual(screened.issuer, IDTokenTests.issuer, name)
            XCTAssertEqual(screened.keyID, key, name)
        }
    }

    func testEveryCheckAsksItsClockOnce() throws {
        let rules = IDTokenRules(issuers: ["https://issuer.example"], audiences: ["app"])
        let asked = Asked()
        let clock: LunarlightOpenID.Clock = {
            asked.count()
            return IDTokenTests.at
        }
        for check in [
            { _ = try rules.check(Secret("not.a.token"), jwks: Array(#"{"keys":[]}"#.utf8), clock: clock) },
            { _ = try rules.screen(Secret("not.a.token"), clock: clock) },
        ] as [() throws -> Void] {
            XCTAssertThrowsError(try check()) { XCTAssertEqual(($0 as? OpenIDRefusal)?.reason, .malformed) }
        }
        XCTAssertEqual(asked.times, 2)
    }

    func testKeysThatAreNoneAreUnusable() throws {
        let given = try IDTokenTests.vector("accepted")
        let rules = try OpenIDTests.rules(given)
        let token = Secret(try given.string("token"))
        XCTAssertThrowsError(try rules.check(token, jwks: nil, clock: { IDTokenTests.at })) {
            XCTAssertEqual(($0 as? OpenIDRefusal)?.reason, .unusableKey)
        }
    }

    func testANonceThatIsEmptyIsStatedAllTheSame() throws {
        let rules = IDTokenRules(issuers: ["https://issuer.example"], audiences: ["app"])
        XCTAssertNil(rules.nonce)
        XCTAssertEqual(rules.held(toNonce: Secret("")).nonce, Secret(""))
        XCTAssertEqual(rules.held(toClaim: "a", "b").held(toClaim: "c", "d").claims, ["a": "b", "c": "d"])
        XCTAssertNil(rules.nonce)
    }
}

/// How often a clock was asked, from whichever thread asks it.
private final class Asked: @unchecked Sendable {
    private let lock = NSLock()
    private var held = 0

    func count() {
        lock.lock()
        defer { lock.unlock() }
        held += 1
    }

    var times: Int {
        lock.lock()
        defer { lock.unlock() }
        return held
    }
}
