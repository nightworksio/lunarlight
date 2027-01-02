import Foundation
import Lunarlight
import LunarlightEgress
import LunarlightSecret
import XCTest

/// `vectors/egress`, answered by the module: where a connection may be made.
final class EgressTests: XCTestCase {
    /// The kinds a host that dials for itself asks, and every one read: a
    /// proxy's URL and a list of pins are marked as the bridge's to pass
    /// over, and a tunnel and a request as the crate's alone.
    private static let kinds: Set<String> = ["dial", "handshake", "ranges"]

    func testEveryDialHandshakeAndRangeIsAnsweredAsItExpects() async throws {
        let vectors = try Vectors.read("egress")
        XCTAssertEqual(Set(vectors.map(\.kind)), EgressTests.kinds)
        await answerEvery(
            vectors,
            awaiting: { vector in
                do {
                    return .ok(try await EgressTests.answer(vector.kind, vector.input))
                } catch let refused as EgressRefusal {
                    guard let why = refused.misdirected else { return .error(refused.kind) }
                    XCTAssertEqual(why.secret, vector.input.at("bound")["name"]?.asText, vector.name)
                    return ["error": .text(refused.kind), "reason": .text(why.kind)]
                } catch let said as EngineError where said.kind == EngineError.request {
                    return .error(said.kind)
                }
            })
    }

    private static func policy(_ given: JSON) throws -> EgressPolicy {
        var policy = EgressPolicy()
        if let named = given["outward"]?.asText {
            guard let outward = EgressPolicy.Outward(rawValue: named) else { throw Unanswerable("no \(named)") }
            policy.outward = outward
        }
        if let named = given["special_use"]?.asText {
            guard let special = EgressPolicy.SpecialUse(rawValue: named) else { throw Unanswerable("no \(named)") }
            policy.specialUse = special
        }
        if let hosts = given["hosts"]?.asTexts { policy.hosts = .only(hosts) }
        policy.oneLabel = given["one_label"]?.asTexts ?? []
        policy.own = given["own"]?.asTexts ?? []
        return policy
    }

    /// A resolver of the names a vector describes: one it does not hold stands
    /// for nothing, and one it fails throws.
    private static func resolver(_ names: JSON) -> Resolver {
        { host in
            let found = names.members?.first { $0.name.lowercased() == host.lowercased() }?.value
            if let failure = found?.asText { throw Unanswerable(failure) }
            return found?.asTexts ?? []
        }
    }

    private static func answer(_ kind: String, _ input: JSON) async throws -> JSON {
        if kind == "ranges" { return .texts(try Egress.internalRanges()) }
        let judge = try Egress(try policy(input.at("policy")))
        let resolve = resolver(input.at("names"))
        let held = input["held"]?.asTexts
        let token = try input.at("bound").bound("tok-4f9a")
        let allowsCleartext = input["cleartext"]?.asBool ?? false
        func addresses(_ addresses: [String]?) -> JSON { addresses.map { JSON.texts($0) } ?? JSON.null }
        if kind == "dial" {
            guard let port = input["port"]?.asInt else { throw Unanswerable("a dial has a port") }
            let dial = Egress.Dial(
                host: try input.string("host"), port: UInt16(port), isTLS: input["tls"]?.asBool ?? false, held: held,
                writes: [token], allowsCleartext: allowsCleartext)
            let passed = try await judge.dialing(dial, resolve: resolve)
            return ["host": .text(passed.host), "addresses": addresses(passed.addresses)]
        }
        var headers: [SecretHeader] = []
        if input["signed"]?.asBool == true {
            headers.append(SecretHeader("authorization", SecretText(token)))
        }
        let handshake = Egress.Handshake(
            url: SecretText(try input.string("url")), headers: headers,
            allowsCleartext: allowsCleartext, held: held)
        let passed = try await judge.opening(handshake, resolve: resolve)
        return ["url": .text(passed.url.expose()), "addresses": addresses(passed.addresses)]
    }

    func testTheNamesOfAPolicyAreTheCrates() throws {
        let tables = try Vectors.tables("egress")
        XCTAssertEqual(EgressPolicy.Outward.allCases.map(\.rawValue), try tables.strings("OUTWARD"))
        XCTAssertEqual(EgressPolicy.SpecialUse.allCases.map(\.rawValue), try tables.strings("SPECIAL_USE"))
    }

    func testARefusalKeepsWhatTheResolverThrew() async throws {
        let dial = Egress.Dial(host: "api.example", port: 443, isTLS: true)
        let egress = try Egress(EgressPolicy(specialUse: .lookedUp))
        do {
            _ = try await egress.dialing(dial) { _ in throw Unanswerable("offline") }
            XCTFail("a name that is not looked up is refused")
        } catch let refused as EgressRefusal {
            XCTAssertEqual(refused.kind, "unresolved")
            XCTAssertEqual((refused.cause as? Unanswerable)?.description, "offline")
            XCTAssertFalse(refused.message.contains("offline"))
        }
    }

    func testAURLComesBackWithTheSecretItHad() async throws {
        let handshake = Egress.Handshake(url: "wss://192.88.99.10/?token=\(Secret("hush"))")
        let policy = EgressPolicy(outward: .internalAllowed)
        let passed = try await Egress(policy).opening(handshake) { _ in [] }
        XCTAssertEqual(passed.url.expose(), "wss://192.88.99.10/?token=hush")
        XCTAssertFalse("\(passed)".contains("hush"))
    }

    func testAHandshakeIsShownWithoutItsQuery() async throws {
        let handshake = Egress.Handshake(url: "wss://192.88.99.10/live?token=hunter2")
        for one in shown(handshake) { XCTAssertFalse(one.contains("hunter2"), one) }
        XCTAssertEqual("\(handshake)", "Handshake(wss://192.88.99.10/live?[REDACTED])")
        let passed = try await Egress().opening(handshake) { _ in [] }
        XCTAssertEqual(passed.url.expose(), "wss://192.88.99.10/live?token=hunter2")
        for one in shown(passed) { XCTAssertFalse(one.contains("hunter2"), one) }
        XCTAssertEqual("\(passed)", "PassedHandshake(wss://192.88.99.10/live?[REDACTED])")
    }

    func testABoundSecretIsTakenNowhereElse() async throws {
        let judge = try Egress(EgressPolicy(outward: .internalAllowed))
        let password = try Secret("hunter2", named: "SMTP_PASSWORD").only(to: "192.0.2.1")
        func refused(_ dial: Egress.Dial) async throws -> EgressRefusal? {
            do {
                _ = try await judge.dialing(dial) { _ in [] }
                return nil
            } catch let refused as EgressRefusal { return refused }
        }
        let there = Egress.Dial(host: "192.0.2.2", port: 465, isTLS: true, writes: [password])
        let why = try await refused(there)
        XCTAssertEqual(why?.kind, "misdirected")
        XCTAssertEqual(why?.misdirected?.reason, .unlisted)
        XCTAssertEqual(why?.misdirected?.secret, "SMTP_PASSWORD")
        XCTAssertEqual(why?.misdirected?.host, "192.0.2.2")
        XCTAssertFalse("\(there) \(String(describing: why))".contains("hunter2"))
        XCTAssertEqual("\(there)", "Dial(192.0.2.2:465)")

        var here = Egress.Dial(host: "192.0.2.1", port: 25, isTLS: false, writes: [password])
        let secured = try await refused(here)
        XCTAssertNil(secured, "it is written once the connection is secured")
        here.allowsCleartext = true
        let clear = try await refused(here)
        XCTAssertEqual(clear?.misdirected?.reason, .plain)
        // One bound to no host goes nowhere, and one that is good for a time
        // is bound all the same.
        here.allowsCleartext = false
        here.writes = [password.bound(to: try Bound([]))]
        let nowhere = try await refused(here)
        XCTAssertEqual(nowhere?.misdirected?.reason, .unlisted)
        var timed = there
        timed.writes = [password.expiring(at: Date(timeIntervalSince1970: 4_000_000_000))]
        let expiring = try await refused(timed)
        XCTAssertEqual(expiring?.misdirected, why?.misdirected)
    }

    func testAnEmptyListLetsNoHostThrough() async throws {
        let judge = try Egress(EgressPolicy(outward: .internalAllowed, hosts: .only([])))
        do {
            _ = try await judge.dialing(.init(host: "192.0.2.1", port: 443, isTLS: true)) { _ in [] }
            XCTFail("a connection was let through")
        } catch let refused as EgressRefusal {
            XCTAssertNil(refused.cause)
        }
    }
}
