import Foundation
import Lunarlight
import LunarlightCassette
import LunarlightRedact
import LunarlightSecret
import XCTest

/// `vectors/cassette`, answered by the module.
final class CassetteTests: XCTestCase {
    func testEveryVectorIsAnsweredAsItExpects() throws {
        let files = try Vectors.files("cassette")
        answerEvery(try Vectors.read("cassette")) { vector in
            do {
                return .ok(try CassetteTests.answer(vector, files))
            } catch let refused as CassetteError {
                guard let meant = refused.meant else { return .error(refused.kind) }
                return ["error": .text(refused.kind), "meant": .text(meant)]
            } catch let refused as any Refusal {
                return .error(refused.kind)
            }
        }
    }

    func testACassetteAScrubFindsACredentialInIsALeakByItsPlaces() throws {
        let token = "not-a-real-" + "one-of-this-test"
        let hex = token.utf8.map { String(format: "%02x", $0) }.joined()
        let text =
            #"{"version":1,"exchanges":[{"request":{"method":"GET","url":"https://api.example/"#
            + hex + #"","headers":[],"body":{"text":[]}},"failure":"broken"}]}"#
        var scrub = Scrub()
        scrub.knowing = [Secret(token)]
        do {
            _ = try Cassette(text).scrubbed(scrub)
            XCTFail("a cassette a credential is in is scrubbed")
        } catch let leak as Leak {
            XCTAssertEqual(leak.kind, "leak")
            XCTAssertEqual(leak.places, ["exchange 0, in the URL"])
            XCTAssertEqual(leak.said?["id"]?.asText, "cassette.refused.leak")
            XCTAssertFalse(leak.message.contains(token))
            let refusal: any Refusal = leak
            XCTAssertEqual(refusal.description, leak.message)
        }
    }

    private static func answer(_ vector: Vector, _ files: [String: [UInt8]]) throws -> JSON {
        let input = vector.input
        let text: String
        if let file = input["file"]?.asText {
            let name = file.hasPrefix("../") ? String(file.dropFirst(3)) : file
            guard let bytes = files[name] else { throw Unanswerable("\(name) is no file") }
            text = String(decoding: bytes, as: UTF8.self)
        } else {
            text = input.at("cassette").written
        }
        let cassette = try Cassette(text, atMost: input["limits"]?["bytes"]?.asInt.map { UInt64($0) })
        if input["file"] != nil, input["limits"] == nil {
            guard try cassette.written().utf8.elementsEqual(text.utf8) else {
                throw Unanswerable("the file is written again otherwise")
            }
        }
        if input["requests"] != nil { return try replayed(input, cassette) }
        if let given = input["scrub"] { return try cassette.scrubbed(try scrub(given)).exchanges() }
        return try cassette.exchanges()
    }

    private static func scrub(_ given: JSON) throws -> Scrub {
        var scrub = Scrub()
        scrub.shapes = try Shape.standard() + (given["shapes"]?.items ?? []).map(RedactTests.shape)
        scrub.knowing = (given["knowing"]?.asTexts ?? []).map { Secret($0) }
        scrub.replacing = (given["replacing"]?.items ?? []).compactMap { pair in
            guard let names = pair.asTexts, names.count == 2 else { return nil }
            return Scrub.Replacement(Secret(names[0]), with: names[1])
        }
        if let ids = given["renumbering"] {
            let fewest = try ids.needed("fewest", \.asInt)
            let most = try ids.needed("most", \.asInt)
            let first = UInt64(try ids.needed("first", \.asInt))
            scrub.renumbering = Scrub.Renumbering(digits: fewest...most, first: first)
        }
        scrub.keeping = given["keeping"]?.asTexts ?? []
        scrub.showing = given["showing"]?.asTexts ?? []
        scrub.atMost = given["at_most"]?.asInt.map { UInt64($0) }
        return scrub
    }

    private static func rules(_ input: JSON) -> ReplayRules {
        let matching = input.at("matching")
        var rules = ReplayRules()
        rules.paths = matching["paths"]?.asTexts ?? []
        rules.query = matching["query"]?.asTexts
        rules.headers = matching["headers"]?.asTexts ?? []
        rules.isRepeating = input["repeating"]?.asBool ?? false
        rules.isInOrder = input["in_order"]?.asBool ?? false
        return rules
    }

    private static func request(_ asked: JSON) throws -> Request {
        let headers = try asked.at("headers").headers().map { SecretHeader($0.name, SecretText($0.value)) }
        return Request(
            try asked.string("method"), SecretText(try asked.string("url")), headers: headers,
            body: Array((asked["body"]?.asText ?? "").utf8))
    }

    /// What the replay was asked that its cassette does not hold, and what it
    /// holds that was not asked for.
    private static func strayed(_ replay: Replay) throws -> (unmatched: Int, unused: [Int]) {
        do {
            try replay.finish()
            return (0, [])
        } catch let strayed as Strayed {
            return (strayed.unmatched.count, strayed.unused.map(\.place))
        }
    }

    private static func replayed(_ input: JSON, _ cassette: Cassette) throws -> JSON {
        let replay = try Replay(cassette, rules(input))
        var answers: [JSON] = []
        var before = 0
        for asked in input["requests"]?.items ?? [] {
            do {
                let response = try replay.send(try request(asked))
                let body = response.body.map { JSON.text(String(decoding: $0, as: UTF8.self)) } ?? JSON.null
                answers.append(
                    ["status": .whole(response.status), "headers": .headers(response.headers), "body": body])
            } catch let went as Unanswered {
                // A request the cassette does not hold is refused too, and is
                // told from one that was recorded so by being counted.
                let now = try strayed(replay).unmatched
                answers.append(now > before ? JSON.null : ["failure": .text(went.kind)])
                before = now
            }
        }
        let unused = try strayed(replay).unused.map { JSON.whole($0) }
        return ["answers": .list(answers), "unmatched": .whole(before), "unused": .list(unused)]
    }
}

/// What the vectors do not say of the recorder.
final class RecorderTests: XCTestCase {
    /// A credential a recorder sends and must not hand over.
    private static let bearer = "not-a-real-token-made-for-this-test"

    private let signed = Request(
        "GET", "https://api.example/v1/notes",
        headers: [SecretHeader("authorization", "Bearer \(Secret(RecorderTests.bearer, named: "API_TOKEN"))")])

    func testARecorderSendsThroughTheClientAndHandsOverNoCredential() async throws {
        var options = Recorder.Options()
        options.namesSecrets = true
        let recorder = try Recorder(options, clock: { Date(timeIntervalSince1970: 1_797_238_800) }) { request in
            guard request.headers[0].value.expose() == "Bearer \(RecorderTests.bearer)" else {
                throw Unanswerable("the client is handed another credential")
            }
            return Response(status: 200, headers: [HeaderField("content-type", "text/plain")], body: Array("ok".utf8))
        }
        let response = try await recorder.send(signed)
        XCTAssertEqual(response.status, 200)
        XCTAssertEqual(response.body, Array("ok".utf8))
        let written = try recorder.cassette().written()
        XCTAssertFalse(written.contains(RecorderTests.bearer))
        XCTAssertTrue(written.contains("[REDACTED:API_TOKEN]"), written)
        XCTAssertTrue(written.contains("2026-12-14T09:00:00Z"), written)
    }

    func testARequestIsShownWithoutItsQuery() {
        let request = Request("GET", "https://api.example/v1?token=hunter2")
        for one in shown(request) { XCTAssertFalse(one.contains("hunter2"), one) }
        XCTAssertEqual("\(request)", "Request(GET https://api.example/v1?[REDACTED])")
    }

    func testARequestTheClientLeavesUnansweredIsRecordedSo() async throws {
        let recorder = try Recorder { _ in throw Unanswered(.timedOut) }
        do {
            _ = try await recorder.send(signed)
            XCTFail("a request that went unanswered is answered")
        } catch let went as Unanswered {
            XCTAssertEqual(went.way, .timedOut)
        }
        let failure = try recorder.cassette().exchanges()["exchanges"]?.items?.first?["failure"]?.asText
        XCTAssertEqual(failure, "timed_out")
    }

    func testAClientsOwnErrorGivesTheSendUp() async throws {
        let recorder = try Recorder { _ in throw Unanswerable("the client broke") }
        do {
            _ = try await recorder.send(signed)
            XCTFail("a send that broke is answered")
        } catch let broke as Unanswerable {
            XCTAssertEqual(broke.description, "the client broke")
        }
    }
}
