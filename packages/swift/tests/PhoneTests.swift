import Foundation
import Lunarlight
import LunarlightHLS
import LunarlightHTTP
import LunarlightSchedule
import LunarlightSecret
import XCTest

/// `vectors/hls`, answered by the module.
final class HLSTests: XCTestCase {
    func testEveryVectorIsAnsweredAsItExpects() throws {
        answerEvery(try Vectors.read("hls")) { vector in
            do {
                return .ok(try HLSTests.answer(vector))
            } catch let refused as PlaylistError {
                return .error(refused.kind)
            }
        }
    }

    /// What a case is read with.
    private struct Given {
        let address: SecretText?
        let imported: [Playlist.Variable]?
        let limits: PlaylistLimits
    }

    private static func given(_ input: JSON) throws -> Given {
        let bounds = input.at("limits")
        let imported = try input["imported"].map { try $0.headers().map { Playlist.Variable($0.name, $0.value) } }
        // The address is lent as a secret whole, as one that is signed is.
        let address = input["address"]?.asText.map { SecretText(Secret($0)) }
        let limits = PlaylistLimits(
            bytes: bounds["bytes"]?.asInt, lines: bounds["lines"]?.asInt, expanded: bounds["expanded"]?.asInt)
        return Given(address: address, imported: imported, limits: limits)
    }

    private static func playlist(_ input: JSON, _ bytes: [UInt8]) throws -> Playlist {
        let with = try given(input)
        return try Playlist(bytes, from: with.address, importing: with.imported, limits: with.limits)
    }

    private static func written(_ addresses: [Playlist.Address]) -> JSON {
        .list(
            addresses.map { address -> JSON in
                [
                    "line": .whole(address.line), "role": .text(address.role.rawValue),
                    "tag": .optional(address.tag), "attribute": .optional(address.attribute),
                    "written": .text(address.written), "reference": .text(address.reference),
                    "resolved": .optional(address.resolved),
                ]
            })
    }

    private static func written(_ playlist: Playlist) -> JSON {
        let tags = playlist.tags.map { tag -> JSON in
            let attributes: [JSON] = tag.attributes.map { [.text($0.name), .text($0.value.written)] }
            return [
                "line": .whole(tag.line), "name": .text(tag.name), "value": .optional(tag.value),
                "attributes": .list(attributes),
            ]
        }
        let skipped = playlist.skipped.map { line -> JSON in
            ["line": .whole(line.line), "reason": .text(line.reason.rawValue)]
        }
        let variables: [JSON] = playlist.variables.map { [.text($0.name), .text($0.value)] }
        return [
            "kind": .text(playlist.kind.rawValue), "version": .optional(playlist.version.map { String($0) }),
            "tags": .list(tags), "addresses": written(playlist.addresses), "skipped": .list(skipped),
            "variables": .list(variables),
        ]
    }

    private static func answer(_ vector: Vector) throws -> JSON {
        let input = vector.input
        switch vector.kind {
        case "value":
            let value = AttributeValue(try input.string("value"))
            let read = try value.writtenReadings()
            try agrees(try value.readings(), read)
            return read
        case "read": return written(try playlist(input, try input.body("playlist")))
        case "rewrite":
            let before = try playlist(input, try input.body("playlist"))
            let new = { (address: Playlist.Address) in input["replace"]?[address.reference]?.asText }
            let text = try before.rewritten { new($0).map { SecretText($0) } }
            let after = try playlist(input, Array(text.utf8))
            XCTAssertEqual(after.addresses.map(\.written), before.addresses.map { new($0) ?? $0.written }, vector.name)
            XCTAssertEqual(after.addresses.map(\.role), before.addresses.map(\.role), vector.name)
            XCTAssertEqual(after.skipped, before.skipped, vector.name)
            return .text(text)
        case "every":
            let with = try given(input)
            let every = try EveryAddress(
                try input.body("playlist"), from: with.address, importing: with.imported, limits: with.limits)
            let text = try every.rewritten { input["replace"]?[$0.reference]?.asText.map { SecretText($0) } }
            return ["addresses": written(every.addresses), "written": .text(text)]
        default: throw Unanswerable("\(vector.name) is of no kind")
        }
    }

    /// Holds the types of Swift a value reads as to what the engine wrote.
    private static func agrees(_ readings: AttributeValue.Readings?, _ read: JSON) throws {
        guard let readings else { return XCTAssertEqual(read, .null) }
        XCTAssertEqual(readings.quoted, read["quoted"]?.asText)
        XCTAssertEqual(readings.list, read["list"]?.asTexts)
        XCTAssertEqual(readings.enumerated, read["enumerated"]?.asText)
        XCTAssertEqual(readings.integer.map { String($0) }, read["integer"]?.asText)
        XCTAssertEqual(readings.hex, read["hex"]?.asText)
        let hex = readings.hexBytes?.map { String($0 >> 4, radix: 16) + String($0 & 15, radix: 16) }.joined()
        XCTAssertEqual(hex, read["hex_bytes"]?.asText)
        XCTAssertEqual(readings.float == nil, read["float"]?.asText == nil)
        XCTAssertEqual(readings.signedFloat == nil, read["signed_float"]?.asText == nil)
        let sides = readings.resolution.map { [String($0.width), String($0.height)] }
        XCTAssertEqual(sides, read["resolution"]?.asTexts)
    }

    func testAFloatIsReadAsAPlaylistWritesIt() throws {
        for (written, value) in [("1.5", 1.5), (".5", 0.5), ("2.", 2), ("6", 6)] {
            XCTAssertEqual(try AttributeValue(written).readings()?.float, value, written)
        }
        XCTAssertEqual(try AttributeValue("-.5").readings()?.signedFloat, -0.5)
        XCTAssertNil(try AttributeValue("-.5").readings()?.float)
        XCTAssertEqual(AttributeValue(#""a,b""#).text, "a,b")
        XCTAssertEqual(AttributeValue("AES-128").text, "AES-128")
    }

    func testARefusalSaysWhereAndAnAddressIsNotShown() throws {
        let text = "#EXTM3U\n#EXTINF:6,\nseg.ts?token=hush\n"
        let playlist = try Playlist(Array(text.utf8), from: "https://media.example/a/main.m3u8")
        XCTAssertEqual(playlist.addresses.first?.resolved, "https://media.example/a/seg.ts?token=hush")
        XCTAssertFalse("\(playlist) \(playlist.addresses)".contains("hush"))
        XCTAssertThrowsError(try playlist.rewritten { _ in "#gone" }) {
            let refused = $0 as? PlaylistError
            XCTAssertEqual(refused?.kind, "bad_replacement")
            XCTAssertEqual(refused?.line, 3)
            XCTAssertEqual(refused?.offset, 19)
        }
        let kept = try playlist.rewritten { _ in nil }
        XCTAssertEqual(kept, text)
        let every = try EveryAddress(Array("seg.ts?token=hush".utf8))
        XCTAssertEqual("\(every)", "EveryAddress(1 addresses)")
    }
}

/// `vectors/http/range`, answered by the module.
final class RangeTests: XCTestCase {
    func testEveryRangeIsAnsweredAsItExpects() throws {
        let vectors = try Vectors.read("http").filter { $0.kind == "range" }
        answerEvery(vectors) { vector in
            do {
                return .ok(try RangeTests.answer(vector))
            } catch let refused as ByteRangeError {
                return ["error": .text(refused.kind), "at": .whole(refused.offset)]
            } catch let refused as PartError {
                return .error(refused.kind)
            }
        }
    }

    private static func digits(_ position: UInt64?) -> JSON { .optional(position.map { String($0) }) }

    private static func content(_ range: ContentRange) -> JSON {
        [
            "first": digits(range.part?.lowerBound), "last": digits(range.part?.upperBound),
            "complete": digits(range.complete), "written": .text(range.description),
        ]
    }

    private static func shown(_ range: ByteRange) -> JSON {
        switch range {
        case .from(let first): return ["first": digits(first), "last": .null, "suffix": .null]
        case .bytes(let span):
            return ["first": digits(span.lowerBound), "last": digits(span.upperBound), "suffix": .null]
        case .last(let length): return ["first": .null, "last": .null, "suffix": digits(length)]
        }
    }

    private static func answer(_ vector: Vector) throws -> JSON {
        let input = vector.input
        switch vector.name.split(separator: "/")[1] {
        case "read":
            let ranges = try ByteRange.read(try input.string("field"))
            // The last 0 bytes are read, as a server may be asked for them,
            // and never written.
            let written = ranges == [.last(0)] ? "bytes=-0" : try ByteRange.header(ranges)
            return ["ranges": .list(ranges.map(shown)), "written": .text(written)]
        case "content": return content(try ContentRange(try input.string("field")))
        case "answer":
            guard let length = UInt64(try input.string("length")) else { throw Unanswerable("no length") }
            let answer = try RangeAnswer(
                method: try input.string("method"), headers: try input.at("headers").headers(), length: length)
            var part = JSON.null
            if let held = answer.part {
                part = [
                    "first": digits(held.lowerBound), "last": digits(held.upperBound),
                    "length": digits(held.upperBound - held.lowerBound + 1),
                ]
            }
            return ["status": .whole(answer.status), "content_range": .optional(answer.contentRange), "part": part]
        case "received":
            guard let status = input["status"]?.asInt else { throw Unanswerable("no status") }
            let asked = try input["asked"]?.asText.map { try ByteRange.read("bytes=\($0)")[0] }
            let received = try ContentRange.received(
                asked, status: UInt16(status), headers: try input.at("headers").headers())
            return received.map(content) ?? "whole"
        default: throw Unanswerable("\(vector.name) is of no kind")
        }
    }

    func testARangeThatAsksForNothingIsNotWritten() throws {
        XCTAssertEqual(try ByteRange.bytes(100...149).header(), "bytes=100-149")
        XCTAssertThrowsError(try ByteRange.last(0).header())
        XCTAssertThrowsError(try ByteRange.header([]))
        XCTAssertNoThrow(try ByteRange.header(Array(repeating: .from(1), count: ByteRange.most)))
        XCTAssertThrowsError(try ByteRange.header(Array(repeating: .from(1), count: ByteRange.most + 1)))
        XCTAssertEqual(try Vectors.tables("http")["RANGE"]?["MOST_RANGES"]?.asInt, ByteRange.most)
    }
}

/// `vectors/schedule`, answered by the module.
final class ScheduleTests: XCTestCase {
    func testEveryVectorIsAnsweredAsItExpects() throws {
        answerEvery(try Vectors.read("schedule")) { vector in
            do {
                return .ok(try ScheduleTests.answer(vector))
            } catch let refused as ScheduleError {
                guard let field = refused.field else { return .error(refused.kind) }
                return ["error": .text(refused.kind), "field": .text(field)]
            }
        }
    }

    private static func instants(_ dates: [Date]) -> JSON { .texts(dates.map(Instant.written)) }

    private static func stretches(_ hours: QuietHours, _ input: JSON) throws -> JSON {
        let moments = try input.strings("at").map(moment)
        return .list(
            try hours.stretches(at: moments).enumerated().map { place, stretch -> JSON in
                XCTAssertEqual(try hours.hold(moments[place]), stretch?.isHeld ?? false)
                XCTAssertEqual(try hours.end(at: moments[place]), stretch.flatMap { $0.isHeld ? $0.end : nil })
                return [
                    "holds": .bool(stretch?.isHeld ?? false),
                    "start": .optional(stretch.map { Instant.written($0.start) }),
                    "end": .optional(stretch.map { Instant.written($0.end) }),
                ]
            })
    }

    private static func answer(_ vector: Vector) throws -> JSON {
        let input = vector.input
        if vector.kind == "cron" {
            let cron = try Cron(try input.string("text"))
            func numbers(_ numbers: [Int]) -> JSON { .list(numbers.map { JSON.whole($0) }) }
            return [
                "minute": numbers(cron.minutes), "hour": numbers(cron.hours), "day": numbers(cron.days),
                "month": numbers(cron.months), "weekday": numbers(cron.weekdays),
                "either_day": .bool(cron.takesEitherDay),
            ]
        }
        if vector.kind == "interval" {
            guard let minutes = input["minutes"]?.asInt else { throw Unanswerable("no minutes") }
            let every = try Interval(minutes: minutes)
            let after = try moment(try input.string("after"))
            let fires = try every.fires(after: after, count: input["count"]?.asInt ?? 0)
            XCTAssertEqual(try every.next(after: after), fires.first, vector.name)
            return instants(fires)
        }
        let zone = try Zone(named: try input.string("zone"))
        switch vector.kind {
        case "fires":
            let schedule = Schedule(try Cron(try input.string("cron")), in: zone)
            let after = try moment(try input.string("after"))
            let fires = try schedule.fires(after: after, count: input["count"]?.asInt ?? 0)
            XCTAssertEqual(try schedule.next(after: after), fires.first, vector.name)
            return instants(fires)
        case "quiet": return try stretches(try QuietHours(try input.string("window"), in: zone), input)
        case "weekly":
            let hours = try QuietHours(weekly: try input.string("window"), in: zone)
            return ["written": .text(hours.description), "stretches": try stretches(hours, input)]
        case "instant":
            guard let gap = Zone.Gap(rawValue: try input.string("gap")) else { throw Unanswerable("no gap") }
            return .optional(try zone.instant(at: try input.string("wall"), gap).map(Instant.written))
        default: throw Unanswerable("\(vector.name) is of no kind")
        }
    }

    func testAZoneIsNamedByTheDatabaseAndTakesNoOther() throws {
        XCTAssertThrowsError(try Zone(named: "Europe/Nowhere")) {
            XCTAssertEqual(($0 as? EngineError)?.kind, EngineError.request)
        }
        XCTAssertThrowsError(try Zone(tzif: Array("Europe/Amsterdam".utf8)))
        guard let amsterdam = TimeZone(identifier: "Europe/Amsterdam") else {
            return XCTFail("the system has no zones")
        }
        let noon = try Zone(amsterdam).instant(at: "2026-07-01T12:00:00")
        XCTAssertEqual(noon, try moment("2026-07-01T10:00:00Z"))
    }

    func testATimeOnAWallClockNamesNoZoneOfItsOwn() throws {
        let zone = try Zone(named: "UTC")
        for wall in ["2026-01-01T00:00:00+05:00", "2026-01-01", "2026-01-01T00:00:60"] {
            XCTAssertThrowsError(try zone.instant(at: wall), wall) {
                XCTAssertEqual(($0 as? EngineError)?.kind, EngineError.request)
            }
        }
    }

    func testAScheduleAnswersNoMoreThanTheMost() throws {
        let schedule = Schedule(try Cron("* * * * *"), in: try Zone(named: "UTC"))
        let start = Date(timeIntervalSince1970: 0)
        XCTAssertEqual(try schedule.fires(after: start, count: Schedule.most).count, Schedule.most)
        XCTAssertThrowsError(try schedule.fires(after: start, count: Schedule.most + 1))
    }

    func testAnIntervalIsAMinuteToAYear() throws {
        XCTAssertEqual(try Vectors.tables("schedule")["MOST_MINUTES"]?.asInt, Interval.mostMinutes)
        let year = try Interval(minutes: Interval.mostMinutes)
        XCTAssertEqual("\(year)", "Interval(525600 minutes)")
        for minutes in [Int.min, -1, 0, Interval.mostMinutes + 1, Int.max] {
            XCTAssertThrowsError(try Interval(minutes: minutes), "\(minutes)") {
                XCTAssertEqual(($0 as? ScheduleError)?.kind, "interval")
            }
        }
        let start = Date(timeIntervalSince1970: 0)
        let minute = try Interval(minutes: 1)
        XCTAssertEqual(try minute.fires(after: start, count: Schedule.most).count, Schedule.most)
        XCTAssertThrowsError(try minute.fires(after: start, count: Schedule.most + 1)) {
            XCTAssertEqual(($0 as? EngineError)?.kind, EngineError.request)
        }
    }
}
