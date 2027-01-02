import Foundation
import Lunarlight
import LunarlightCloudEvents
import XCTest

/// `vectors/cloudevents`, answered by the module.
final class CloudEventsTests: XCTestCase {
    func testEveryVectorIsAnsweredAsItExpects() throws {
        answerEvery(try Vectors.read("cloudevents")) { vector in
            do {
                return .ok(try CloudEventsTests.answer(vector))
            } catch let refused as EventError {
                return CloudEventsTests.told(refused)
            }
        }
    }

    private static func told(_ refused: EventError) -> JSON {
        var members: [JSON.Member] = [JSON.Member("error", .text(refused.kind))]
        if let attribute = refused.attribute { members.append(JSON.Member("attribute", .text(attribute))) }
        if let event = refused.event { members.append(JSON.Member("event", .whole(event))) }
        return .object(members)
    }

    private static func limits(_ input: JSON) -> EventLimits {
        var limits = EventLimits()
        let given = input.at("limits")
        if let most = given["bytes"]?.asInt { limits.bytes = most }
        if let most = given["depth"]?.asInt { limits.depth = most }
        if let most = given["extensions"]?.asInt { limits.extensions = most }
        if let most = given["events"]?.asInt { limits.events = most }
        return limits
    }

    private static func event(_ given: JSON) throws -> Event {
        var attributes = EventAttributes(
            id: try given.string("id"), source: try given.string("source"), type: try given.string("type"),
            contentType: given["datacontenttype"]?.asText, schema: given["dataschema"]?.asText,
            subject: given["subject"]?.asText, time: given["time"]?.asText)
        for member in given["extensions"]?.members ?? [] {
            if let flag = member.value.asBool {
                attributes.extensions[member.name] = .bool(flag)
            } else if let whole = member.value.asInt {
                attributes.extensions[member.name] = .integer(whole)
            } else if let text = member.value.asText {
                attributes.extensions[member.name] = .text(text)
            } else {
                throw Unanswerable("an extension is a flag, a whole number or a text")
            }
        }
        var data: EventData?
        if let held = given["data"] {
            if let json = held["json"]?.asText {
                data = .json(json)
            } else if let text = held["text"]?.asText {
                data = .text(text)
            } else if let encoded = held["base64"]?.asText, let bytes = Data(base64Encoded: encoded) {
                data = .bytes([UInt8](bytes))
            }
        }
        return try Event(attributes, data)
    }

    private static func written(_ event: Event) -> JSON {
        let said = event.attributes
        var members: [JSON.Member] = [
            JSON.Member("id", .text(said.id)), JSON.Member("source", .text(said.source)),
            JSON.Member("type", .text(said.type)),
        ]
        let optional = [
            ("datacontenttype", said.contentType), ("dataschema", said.schema), ("subject", said.subject),
            ("time", said.time),
        ]
        for (name, text) in optional {
            if let text { members.append(JSON.Member(name, .text(text))) }
        }
        if !said.extensions.isEmpty {
            let extensions = said.extensions.map { name, value -> JSON.Member in
                switch value {
                case .bool(let flag): return JSON.Member(name, .bool(flag))
                case .integer(let whole): return JSON.Member(name, .whole(whole))
                case .text(let text): return JSON.Member(name, .text(text))
                }
            }
            members.append(JSON.Member("extensions", .object(extensions)))
        }
        switch event.data {
        case .json(let text)?: members.append(JSON.Member("data", ["json": .text(text)]))
        case .text(let text)?: members.append(JSON.Member("data", ["text": .text(text)]))
        case .bytes(let bytes)?:
            members.append(JSON.Member("data", ["base64": .text(Data(bytes).base64EncodedString())]))
        case nil: break
        }
        return .object(members)
    }

    private static func answer(_ vector: Vector) throws -> JSON {
        let (name, input) = (vector.name, vector.input)
        if name.hasPrefix("json/read/") {
            return written(try Event(json: try input.body("document"), within: limits(input)))
        }
        if name.hasPrefix("json/batch/") {
            return .list(try Event.batch(json: try input.body("document"), within: limits(input)).map(written))
        }
        if name.hasPrefix("json/each/") {
            let read = try Event.each(ofBatch: try input.body("document"), within: limits(input))
            return .list(
                read.map { one -> JSON in
                    switch one {
                    case .success(let event): return ["ok": written(event)]
                    case .failure(let refused): return told(refused)
                    }
                })
        }
        if name.hasPrefix("json/write/") {
            return .text(String(decoding: try event(input.at("event")).json(), as: UTF8.self))
        }
        if name.hasPrefix("http/read/") {
            let message = EventMessage(headers: try input.at("headers").headers(), body: try input.body("body"))
            let read = try message.events(within: limits(input))
            return ["mode": .text(read.mode.rawValue), "events": .list(read.events.map(written))]
        }
        guard name.hasPrefix("http/write/") else { throw Unanswerable("\(name) is of no kind") }
        let events = try (input["events"]?.items ?? []).map(event)
        let message: EventMessage
        switch (try input.string("mode"), events.count) {
        case ("batched", _): message = try EventMessage(batch: events)
        case ("binary", 1): message = try EventMessage(events[0])
        case ("structured", 1): message = try EventMessage(events[0], isBinary: false)
        case (let mode, let count): throw Unanswerable("no message \(mode) of \(count) events")
        }
        let text = String(decoding: message.body, as: UTF8.self)
        let headers = JSON.headers(message.headers)
        if text.utf8.elementsEqual(message.body) { return ["headers": headers, "body": .text(text)] }
        return ["headers": headers, "body_base64": .text(Data(message.body).base64EncodedString())]
    }

    func testAHeaderThatIsNoneOfAnEventsIsPassedOver() throws {
        let event = try Event(
            EventAttributes(id: "1", source: "/a", type: "made", contentType: "text/plain"), .text("hush"))
        var message = try EventMessage(event)
        message.headers.append(HeaderField("Authorization", "Bearer hush"))
        let read = try message.events()
        XCTAssertEqual(read.mode, .binary)
        XCTAssertEqual(read.events.map(\.attributes), [event.attributes])
        // A body of no media type of JSON's is its bytes.
        XCTAssertEqual(read.events.first?.data, .bytes(Array("hush".utf8)))
    }
}
