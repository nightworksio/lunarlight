import Foundation
import Lunarlight
import LunarlightSecret
import LunarlightWebhook
import XCTest

/// A store of the deliveries that were accepted.
private actor Store: Seen {
    private var held: Set<String>
    private(set) var released: [String] = []
    private let failure: Unanswerable?

    init(_ held: Set<String> = [], failing failure: Unanswerable? = nil) {
        self.held = held
        self.failure = failure
    }

    func insert(_ id: String, until moment: Date) async throws -> Bool {
        if let failure { throw failure }
        return held.insert(id).inserted
    }

    func release(_ id: String) async throws {
        if let failure { throw failure }
        released.append(id)
        held.remove(id)
    }
}

/// `vectors/webhook`, answered by the module.
final class WebhookTests: XCTestCase {
    func testEveryVectorIsAnsweredAsItExpects() async throws {
        await answerEvery(
            try Vectors.read("webhook", hasSeams: true), awaiting: { try await WebhookTests.answer($0.input) })
    }

    private static func answer(_ input: JSON) async throws -> JSON {
        if let given = input["endorsement"] { return try endorsement(given) }
        if let given = input["sign"] {
            do {
                let headers = try signature(given, try key(given.at("key")), try moment(try given.string("at")))
                return .ok(.headers(headers))
            } catch let refused as SigningRefusal {
                return .error(refused.kind)
            }
        }
        do {
            let verified = try await delivered(input)
            let named = input["vendor"]?.asText ?? input["scheme"]?["header"]?.asText ?? "openid"
            guard verified.scheme == named else {
                throw Unanswerable("the delivery is of \(named), and was checked under \(verified.scheme)")
            }
            return .ok([
                "proof": .text(verified.proof.rawValue), "id": .optional(verified.id),
                "key": .optional(verified.key), "digest": .optional(verified.digest),
            ])
        } catch let refused as WebhookRefusal {
            guard let timing = refused.timing else { return .error(refused.kind) }
            return ["error": .text(refused.kind), "timing": .text(timing.rawValue)]
        }
    }

    // MARK: What a vector describes

    private static func scheme(_ input: JSON) throws -> Scheme {
        if let vendor = input["vendor"]?.asText { return .vendor(vendor) }
        let given = input.at("scheme")
        let header = try given.string("header")
        switch try given.string("kind") {
        case "body":
            guard let hash = Scheme.Hash(rawValue: try given.string("hash")),
                let encoding = Scheme.Encoding(rawValue: try given.string("encoding"))
            else { throw Unanswerable("a scheme of a hash or an encoding there is not") }
            return .body(header: header, prefix: given["prefix"]?.asText ?? "", hash: hash, encoding: encoding)
        case "stamped":
            guard let label = given["label"]?.asText else { return .stamped(header: header) }
            return .stamped(header: header, label: label)
        case "token": return .token(header: header)
        case let kind: throw Unanswerable("\(kind) is no scheme")
        }
    }

    private static func key(_ given: JSON) throws -> Key {
        let id = given["id"]?.asText
        if let pem = given["pem"]?.asText { return Key(privatePEM: Secret(pem), id: id) }
        return Key(Secret(try given.string("secret")), id: id)
    }

    private static func jwks(_ given: JSON) -> [UInt8]? {
        guard let keys = given["jwks"], keys != JSON.null else { return nil }
        return keys.bytes
    }

    /// The instant a vector writes, in small letters too.
    private static func now(_ input: JSON) throws -> Date { try moment(try input.string("now").uppercased()) }

    private static func seconds(_ given: JSON?) -> Duration? { given?.asInt.map { .seconds($0) } }

    /// The whole number nearest zero from the one written, or the greatest an
    /// `Int64` holds.
    private static func clamped(_ given: JSON?) -> Int64? {
        guard case .number(let written)? = given, let number = Double(written.description) else { return nil }
        if abs(number) >= 9e18 { return number < 0 ? .min : .max }
        return Int64(number)
    }

    private static func limits(_ input: JSON) -> Delivery.Limits {
        Delivery.Limits(
            tolerance: clamped(input["tolerance"]).map { .seconds($0) },
            signatures: clamped(input["most_signatures"]).map { Int($0) })
    }

    private static func rules(_ given: JSON) throws -> IDTokenRules {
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

    private static func once(_ input: JSON, _ verified: Verified) async throws -> Verified {
        guard let seen = input["seen"]?.asTexts else { return verified }
        return try await verified.once(Store(Set(seen)), until: try now(input))
    }

    private static func delivered(_ input: JSON) async throws -> Verified {
        let now = try WebhookTests.now(input)
        let clock: LunarlightWebhook.Clock = { now }
        let headers = try input.at("headers").headers()
        if let given = input["openid"] {
            let token = PushedToken(audience: try given.string("audience"), email: try given.string("email"))
            return try token.verified(headers, jwks: jwks(given) ?? Array("null".utf8), clock: clock)
        }
        if let given = input["id_token"] {
            let rules = try WebhookTests.rules(given)
            let token = Secret(try given.string("token"))
            if given["screen"]?.asBool == true { _ = try rules.screen(token, clock: clock) }
            let checked = try rules.check(token, jwks: jwks(given), clock: clock)
            return try await once(input, try checked.verified())
        }
        if let given = input["bot_framework"] {
            var bot = Bot(appID: try given.string("app_id"))
            if let named = given["cloud"]?.asText {
                guard let cloud = Bot.Cloud(rawValue: named) else { throw Unanswerable("no cloud \(named)") }
                bot.cloud = cloud
            }
            let checked = try bot.check(
                headers, channel: try given.string("channel"), jwks: jwks(given), clock: clock)
            return try await once(input, try checked.verified())
        }
        let delivery = Delivery(
            body: try input.body("body"), headers: headers, method: input["method"]?.asText,
            url: input["url"]?.asText)
        let verified = try delivery.verified(
            by: try scheme(input), keys: try (input["keys"]?.items ?? []).map(key), limits: limits(input),
            clock: clock)
        return try await once(input, verified)
    }

    private static func endorsement(_ given: JSON) throws -> JSON {
        do {
            let sorted = try Bot.endorsement(
                of: jwks(given) ?? Array("null".utf8), for: try given.string("channel"))
            for id in sorted.endorsed.compactMap({ $0 }) where sorted.passesOver(id) {
                throw Unanswerable("the key \(id) is endorsed and passed over")
            }
            return .ok([
                "endorsed": .list(sorted.endorsed.map { JSON.optional($0) }), "passed_over": .texts(sorted.passedOver),
            ])
        } catch let refused as WebhookRefusal {
            return .error(refused.kind)
        }
    }

    private static func signature(_ given: JSON, _ key: Key, _ moment: Date) throws -> [HeaderField] {
        try Delivery.signature(
            of: try given.body("body"), by: try scheme(given), key: key, at: moment, id: given["id"]?.asText,
            method: given["method"]?.asText, url: given["url"]?.asText)
    }

    // MARK: Signing what was signed

    /// The public half of the key of RFC 8037, appendix A.
    private static let publicKey = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a"

    /// The vendors that sign with Ed25519, whose private keys no vector has.
    private static let asymmetric: Set<String> = ["discord", "standard_webhooks_asymmetric"]

    /// The instant a delivery says it was signed, in seconds or milliseconds
    /// from 1970.
    private static func signedAt(_ headers: [HeaderField]) -> Date? {
        for header in headers {
            var written: [Substring] = []
            if header.name.lowercased().contains("timestamp") {
                written = [header.value[...]]
            } else {
                written = header.value.split(separator: ",").compactMap { entry in
                    let entry = entry.drop { $0 == " " }
                    return entry.hasPrefix("t=") ? entry.dropFirst(2) : nil
                }
                if let end = header.value.firstIndex(of: ";") { written.append(header.value[..<end]) }
            }
            for digits in written where digits.allSatisfy({ ("0"..."9").contains($0) }) {
                guard let stamp = Double(digits) else { continue }
                return Date(timeIntervalSince1970: stamp > 100_000_000_000 ? stamp / 1000 : stamp)
            }
        }
        return nil
    }

    /// The headers each key of `input` signs its delivery with, and the keys
    /// that check them.
    private static func signedAgain(_ input: JSON) throws -> [(headers: [HeaderField], keys: JSON)] {
        let carried = try input.at("headers").headers()
        let moment = try signedAt(carried) ?? now(input)
        var given = (input.members ?? []).filter { $0.name != "id" }
        if let id = carried.first(where: { $0.name.lowercased() == "webhook-id" }) {
            given.append(JSON.Member("id", .text(id.value)))
        }
        let keys = input["keys"]?.items ?? []
        let vendor = input["vendor"]?.asText ?? ""
        if asymmetric.contains(vendor) {
            let fixture = try Vectors.bytes("crates/lunarlight-crypto/fixtures/rfc8037-a-pkcs8.b64")
            let body = String(decoding: fixture, as: UTF8.self)
            let pem = "-----BEGIN PRIVATE KEY-----\n\(body)-----END PRIVATE KEY-----\n"
            let id = keys.compactMap { $0["id"]?.asText }.first
            let headers = try signature(.object(given), Key(privatePEM: Secret(pem), id: id), moment)
            var verifying = publicKey
            if vendor != "discord" {
                let digits = Array(publicKey)
                let raw = stride(from: 0, to: digits.count, by: 2).compactMap {
                    UInt8(String(digits[$0...($0 + 1)]), radix: 16)
                }
                verifying = "whpk_" + Data(raw).base64EncodedString()
            }
            return [(headers, [["secret": .text(verifying), "id": .optional(id)]])]
        }
        var again: [(headers: [HeaderField], keys: JSON)] = []
        for one in keys {
            do {
                again.append((try signature(.object(given), try key(one), moment), .list(keys)))
            } catch let refused as SigningRefusal where refused.kind == "unusable_key" {
                continue
            }
        }
        return again
    }

    func testEverySignedDeliveryIsSignedAgainToTheSameAnswer() async throws {
        let others = ["openid", "id_token", "bot_framework", "sign", "endorsement"]
        var signed: Set<String> = []
        var reproduced: Set<String> = []
        for vector in try Vectors.read("webhook", hasSeams: true) {
            let input = vector.input
            if others.contains(where: { input[$0] != nil }) { continue }
            guard vector.expect["ok"]?["proof"]?.asText == "signed" else { continue }
            let vendor = input["vendor"]?.asText ?? "own"
            let carried = try input.at("headers").headers()
            let again = try WebhookTests.signedAgain(input)
            XCTAssertFalse(again.isEmpty, "\(vector.name): no key signs it")
            for (headers, keys) in again {
                var sent = (input.members ?? []).filter { $0.name != "headers" && $0.name != "keys" }
                sent.append(JSON.Member("headers", .headers(headers)))
                sent.append(JSON.Member("keys", keys))
                let answered = try await WebhookTests.answer(.object(sent))
                // The keys it is signed again with are the test's own, so the
                // key that held is not the vector's to say.
                XCTAssertTrue(
                    Vectors.same(WebhookTests.keyless(vector.expect), WebhookTests.keyless(answered)),
                    "\(vector.name): \(answered.written)"
                )
                signed.insert(vendor)
                let isCarried = headers.allSatisfy { header in
                    carried.contains { $0.name.lowercased() == header.name.lowercased() && $0.value == header.value }
                }
                if isCarried { reproduced.insert(vendor) }
            }
        }
        for vendor in Scheme.vendors where !WebhookTests.isPresented(vendor) {
            XCTAssertTrue(signed.contains(vendor), "\(vendor) is signed by no vector")
            if !WebhookTests.asymmetric.contains(vendor) {
                XCTAssertTrue(reproduced.contains(vendor), "\(vendor) is signed as no vector carries it")
            }
        }
    }

    /// `answer` with no key named: a delivery signed again is signed with the
    /// test's own keys, so the key that held is not the vector's to say.
    private static func keyless(_ answer: JSON) -> JSON {
        guard let members = answer.members else { return answer }
        return .object(members.map { member in
            guard member.name == "ok", let proven = member.value.members else { return member }
            return JSON.Member("ok", .object(proven.filter { $0.name != "key" }))
        })
    }

    private static func isPresented(_ vendor: String) -> Bool {
        do {
            _ = try Delivery.signature(
                of: [], by: .vendor(vendor), key: Key(Secret("x")), at: Date(timeIntervalSince1970: 0))
            return false
        } catch {
            return (error as? SigningRefusal)?.kind == "presented"
        }
    }

    func testTheConstantsAreTheCrates() throws {
        let tables = try Vectors.tables("webhook")
        func first(_ key: String) -> [String] { (tables[key]?.items ?? []).compactMap { $0.items?.first?.asText } }
        XCTAssertEqual(Scheme.vendors, try tables.strings("VENDORS"))
        XCTAssertEqual(WebhookRefusal.Reason.allCases.map(\.rawValue), first("REFUSALS"))
        XCTAssertEqual(WebhookRefusal.Timing.allCases.map(\.rawValue), first("TIMINGS"))
        XCTAssertEqual(Delivery.mostSignatures, tables["MOST_SIGNATURES"]?.asInt)
        XCTAssertEqual(Delivery.mostTolerance, tables["MOST_TOLERANCE"]?.asInt.map { Duration.seconds($0) })
    }

    /// Each case of the enumeration `name` in the module's source, as its raw
    /// value and what its comment says.
    private static func documented(_ name: String) throws -> [[String]] {
        let source = String(decoding: try Vectors.bytes("packages/swift/webhook/Component.swift"), as: UTF8.self)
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
        let tables = try Vectors.tables("webhook")
        for (name, key, before) in [("Reason", "REFUSALS", ""), ("Timing", "TIMINGS", "it ")] {
            let held = try (tables[key]?.items ?? []).map { row in
                guard let row = row.asTexts, row.count == 2 else {
                    throw Unanswerable("a reason is a name with what it says")
                }
                var said = "\(before)\(row[1])."
                for (value, property) in [("what", "what"), ("timing", "timing"), ("reason", "cause")] {
                    said = said.replacingOccurrences(of: "{\(value)}", with: "``WebhookRefusal/\(property)``")
                }
                return [row[0], said.prefix(1).uppercased() + said.dropFirst()]
            }
            XCTAssertFalse(held.isEmpty)
            XCTAssertEqual(try WebhookTests.documented(name), held)
        }
    }
}

/// What the vectors do not say of the module.
final class DeliveryTests: XCTestCase {
    private static let at = Date(timeIntervalSince1970: 1_800_000_000)
    private static let key = Key(
        Secret("whsec_" + Data("not a real key, made for these tests".utf8).base64EncodedString()))
    private static let body = Array(#"{"event":"order.paid"}"#.utf8)

    private func delivery(at moment: Date, id: String = "msg_1") throws -> Delivery {
        let headers = try Delivery.signature(
            of: DeliveryTests.body, by: .vendor("standard_webhooks"), key: DeliveryTests.key, at: moment, id: id)
        return Delivery(body: DeliveryTests.body, headers: headers)
    }

    private func verified(_ delivery: Delivery, _ clock: LunarlightWebhook.Clock) throws -> Verified {
        try delivery.verified(by: .vendor("standard_webhooks"), keys: [DeliveryTests.key], clock: clock)
    }

    private func refusal(_ work: () async throws -> Void) async -> WebhookRefusal? {
        do {
            try await work()
            return nil
        } catch {
            return error as? WebhookRefusal
        }
    }

    func testADeliveryIsJudgedAtTheTimeItsClockTells() async throws {
        let at = DeliveryTests.at
        let sent = try delivery(at: at)
        XCTAssertNoThrow(try verified(sent, { at }))
        for (moment, timing) in [
            (at.addingTimeInterval(86_400), WebhookRefusal.Timing.expired),
            (at.addingTimeInterval(-86_400), WebhookRefusal.Timing.issuedAhead),
        ] {
            let refused = await refusal { _ = try self.verified(sent, { moment }) }
            XCTAssertEqual(refused?.reason, .outsideTolerance)
            XCTAssertEqual(refused?.timing, timing)
        }
        let fresh = try delivery(at: Date())
        XCTAssertNoThrow(
            try fresh.verified(by: .vendor("standard_webhooks"), keys: [DeliveryTests.key]))
    }

    func testAReleasedDeliveryIsAcceptedAgain() async throws {
        let at = DeliveryTests.at
        let verified = try self.verified(try delivery(at: at), { at })
        let store = Store()
        _ = try await verified.once(store, until: at)
        let refused = await refusal { _ = try await verified.once(store, until: at) }
        XCTAssertEqual(refused?.reason, .replayed)
        try await verified.release(from: store)
        let released = await store.released
        XCTAssertEqual(released, [verified.id ?? "none"])
        _ = try await verified.once(store, until: at)
    }

    func testWhatAStoreThrewIsTheRefusalsCauseAndIsNotQuoted() async throws {
        let at = DeliveryTests.at
        let verified = try self.verified(try delivery(at: at), { at })
        let store = Store(failing: Unanswerable("unreachable"))
        let kept = await refusal { _ = try await verified.once(store, until: at) }
        let forgotten = await refusal { try await verified.release(from: store) }
        for refused in [kept, forgotten] {
            XCTAssertEqual(refused?.reason, .unkept)
            XCTAssertEqual((refused?.cause as? Unanswerable)?.description, "unreachable")
            XCTAssertEqual(refused?.message.contains("unreachable"), false)
        }
    }

    func testADeliveryThatNamesNoIDAsksTheStoreNothing() async throws {
        let token = "a-token-made-for-this-test"
        let sent = Delivery(body: Array("{}".utf8), headers: [HeaderField("X-Gitlab-Token", token)])
        let verified = try sent.verified(by: .vendor("gitlab_token"), keys: [Key(Secret(token))])
        XCTAssertNil(verified.id)
        XCTAssertEqual(verified.proof, .presented)
        try await verified.release(from: Store(failing: Unanswerable("unreachable")))
    }

    func testANonceThatIsEmptyIsStatedAllTheSame() throws {
        let rules = IDTokenRules(issuers: ["https://issuer.example"], audiences: ["app"])
        XCTAssertNil(rules.nonce)
        XCTAssertEqual(rules.held(toNonce: Secret("")).nonce, Secret(""))
        XCTAssertEqual(rules.held(toClaim: "a", "b").held(toClaim: "c", "d").claims, ["a": "b", "c": "d"])
        XCTAssertNil(rules.nonce)
    }

    func testAnAlgorithmIsNamedAsJWSNamesIt() throws {
        XCTAssertTrue(try IDTokenRules.isAlgorithm("RS256"))
        XCTAssertFalse(try IDTokenRules.isAlgorithm("none"))
        XCTAssertThrowsError(try checkKeys(Array("[]".utf8)))
        XCTAssertNoThrow(try checkKeys(Array(#"{"keys":[]}"#.utf8)))
    }
}
