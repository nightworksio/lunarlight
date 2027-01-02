import Foundation
import Lunarlight
import LunarlightRedact
import LunarlightSecret
import LunarlightTrace
import XCTest

/// Random bytes a test says beforehand, handed out in their order.
private final class Drawn: @unchecked Sendable {
    private let lock = NSLock()
    private var left: [UInt8]

    init(_ bytes: [UInt8]) { self.left = bytes }

    func next(_ count: Int) -> [UInt8]? {
        lock.withLock {
            guard left.count >= count else { return nil }
            defer { left.removeFirst(count) }
            return Array(left.prefix(count))
        }
    }
}

/// `vectors/trace`, answered by the module.
final class TraceTests: XCTestCase {
    func testEveryVectorIsAnsweredAsItExpects() throws {
        answerEvery(try Vectors.read("trace")) { vector in
            do {
                return .ok(try TraceTests.answer(vector))
            } catch let refused as TraceparentError {
                return .error(refused.kind)
            } catch let refused as TraceStateError {
                return .error(refused.kind)
            } catch is Misdirected {
                return .error("misdirected")
            }
        }
    }

    private static let collector = Secret("https://collector.example/v1/")

    /// How many bytes a span is drawn from, whether or not it begins a trace.
    private static let drawnEach = 24

    private static func answer(_ vector: Vector) throws -> JSON {
        let input = vector.input
        switch vector.kind {
        case "traceparent":
            let read = try SpanContext(traceparent: try input.string("traceparent"))
            return [
                "trace_id": .text(read.traceID), "parent_id": .text(read.spanID), "sampled": .bool(read.isSampled),
                "written": .text(read.traceparent),
            ]
        case "tracestate":
            let state = try TraceState(reading: try input.strings("tracestate"))
            return ["members": members(state), "written": .text(state.header)]
        case "context":
            guard let read = try SpanContext.received(try input.at("headers").headers()) else { return .null }
            return [
                "trace_id": .text(read.traceID), "parent_id": .text(read.spanID), "sampled": .bool(read.isSampled),
                "tracestate": members(read.state),
            ]
        case "traces": return try traces(vector.name, input)
        case "metrics": return try metrics(vector.name, input)
        case "logs": return try logs(vector.name, input)
        case "answers": return .whole(try settled(input))
        case "endpoint": return ["host": .text(try collector(input).host)]
        default: throw Unanswerable("\(vector.name) is of no kind")
        }
    }

    private static func members(_ state: TraceState) -> JSON {
        .list(state.members.map { [.text($0.key), .text($0.value)] })
    }

    // MARK: What a vector describes

    /// The instant so many nanoseconds after 1970 are, to the millisecond.
    private static func moment(_ given: JSON, _ name: String) throws -> Date {
        guard let nanos = Int64(try given.string(name)) else { throw Unanswerable("\(name) is no instant") }
        return Date(timeIntervalSince1970: Double(nanos / 1_000_000) / 1000)
    }

    private static func double(_ given: JSON?) throws -> Double {
        guard case .number(let written)? = given, let number = Double(written.description) else {
            throw Unanswerable("no number")
        }
        return number
    }

    private static func each<Item>(_ given: JSON, _ read: (JSON) throws -> Item?) throws -> [Item] {
        try (given.items ?? []).map { one in
            guard let item = try read(one) else { throw Unanswerable("\(one.written) is of another type") }
            return item
        }
    }

    private static func attributes(_ given: JSON?) throws -> [Attribute] {
        try (given?.items ?? []).map { attribute in
            let kind = try attribute.asked(beside: ["key"])
            let said = attribute.at(kind)
            return Attribute(try attribute.string("key"), try value(kind, said))
        }
    }

    private static func value(_ kind: String, _ said: JSON) throws -> Attribute.Value {
        switch kind {
        case "text": return .text(try only(said.asText))
        case "int": return .int(Int64(try only(said.asInt)))
        case "bool": return .bool(try only(said.asBool))
        case "double": return .double(try double(said))
        case "texts": return .texts(try each(said) { $0.asText })
        case "ints": return .ints(try each(said) { $0.asInt.map { Int64($0) } })
        case "bools": return .bools(try each(said) { $0.asBool })
        case "doubles": return .doubles(try each(said) { try double($0) })
        default: throw Unanswerable("\(kind) is no type of an attribute")
        }
    }

    private static func only<Value>(_ value: Value?) throws -> Value {
        guard let value else { throw Unanswerable("a value is of another type") }
        return value
    }

    private static func context(_ told: JSON) throws -> SpanContext {
        let read = try SpanContext(traceparent: try told.string("traceparent"))
        guard let state = told["tracestate"]?.asText else { return read }
        return SpanContext(
            traceID: read.traceID, spanID: read.spanID, isSampled: read.isSampled, isRemote: read.isRemote,
            state: try TraceState(reading: [state]))
    }

    private static func endpoint(_ name: String) throws -> Endpoint {
        name.contains("/protobuf/") ? try .protobuf(collector) : try .json(collector)
    }

    /// The collector a vector describes, its address and its key bound as it
    /// says.
    private static func collector(_ input: JSON) throws -> Endpoint {
        let url = try input.at("url_bound").bound(try input.string("url"))
        let headers = [Endpoint.Header("authorization", try input.at("key_bound").bound("Bearer tok-4f9a"))]
        switch try input.string("encoding") {
        case "json": return try .json(url, headers: headers)
        case "protobuf": return try .protobuf(url, headers: headers)
        case "grpc":
            return try .grpc(url, try only(Signal(rawValue: try input.string("signal"))), headers: headers)
        default: throw Unanswerable("a collector of no encoding")
        }
    }

    private static func written(_ name: String, _ sent: Export?) throws -> JSON {
        guard let sent else { return .null }
        guard name.contains("/protobuf/") else { return try JSON(reading: sent.body) }
        return .text(sent.body.map { String($0 >> 4, radix: 16) + String($0 & 15, radix: 16) }.joined())
    }

    // MARK: Traces

    private static func unhexed(_ text: String) throws -> [UInt8] {
        let digits = Array(text)
        guard digits.count % 2 == 0 else { throw Unanswerable("\(text) is not hexadecimal") }
        return try stride(from: 0, to: digits.count, by: 2).map { at in
            guard let byte = UInt8(String(digits[at...(at + 1)]), radix: 16) else {
                throw Unanswerable("\(text) is not hexadecimal")
            }
            return byte
        }
    }

    /// The bytes that draw the ids the spans of a vector have.
    private static func drawn(_ spans: [JSON]) throws -> [UInt8] {
        try spans.flatMap { span -> [UInt8] in
            var bytes = span.at("parent") == .null ? try unhexed(try span.string("trace_id")) : []
            bytes += try unhexed(try span.string("span_id"))
            return bytes + Array(repeating: 0, count: max(0, drawnEach - bytes.count))
        }
    }

    private static func traces(_ name: String, _ input: JSON) throws -> JSON {
        let spans = input["spans"]?.items ?? []
        let told = Told()
        let random = Drawn(try drawn(spans))
        var options = TraceOptions()
        options.resource = try attributes(input["resource"])
        options.clock = { told.now }
        options.random = { random.next($0) }
        if let bytes = input["bytes"]?.asInt { options.limits.bytes = bytes }
        let tracer = try Tracer(
            try input.string("service"), to: try endpoint(name), redactedBy: try Redactor(), options)
        var begun: [SpanContext] = []
        for span in spans {
            var parent: SpanContext?
            if let above = span["parent"], above != JSON.null {
                parent = try above["span"]?.asInt.map { begun[$0] } ?? context(above)
            }
            told.now = try moment(span, "start")
            guard let kind = TraceSpan.Kind(rawValue: try span.string("kind")),
                let made = try tracer.begin(try span.string("name"), kind, parent: parent)
            else { throw Unanswerable("a span was not begun") }
            try made.set(try attributes(span["attributes"]))
            if let status = span["status"] {
                if let words = status["error"]?.asText {
                    try made.set(status: .error(words))
                } else {
                    try made.set(status: status.asText == "ok" ? .ok : .unset)
                }
            }
            begun.append(try made.context())
            told.now = try moment(span, "end")
            try made.end()
        }
        return try written(name, try tracer.take())
    }

    // MARK: Metrics

    private static func metrics(_ name: String, _ input: JSON) throws -> JSON {
        let told = Told(try moment(input, "start"))
        var options = TraceOptions()
        options.clock = { told.now }
        if let series = input["series"]?.asInt { options.limits.series = series }
        let temporality = Meter.Temporality(rawValue: input["temporality"]?.asText ?? "cumulative")
        let meter = try Meter(
            try input.string("service"), redactedBy: try Redactor(), try only(temporality), options)
        var counters: Set<String> = []
        for instrument in input["instruments"]?.items ?? [] {
            let named = try instrument.string("name")
            let description = instrument["description"]?.asText ?? ""
            let unit = instrument["unit"]?.asText ?? ""
            if try instrument.string("kind") == "counter" {
                counters.insert(named)
                _ = try meter.counter(named, description: description, unit: unit)
            } else {
                let bounds = try instrument["bounds"]?.items?.map { try double($0) }
                _ = try meter.histogram(named, description: description, unit: unit, bounds: bounds)
            }
        }
        let sending = try endpoint(name)
        var taken: [JSON] = []
        for step in input["steps"]?.items ?? [] {
            for record in step["record"]?.items ?? [] {
                let named = try record.string("instrument")
                let said = try attributes(record["attributes"])
                let value = try double(record["value"])
                if counters.contains(named) {
                    try meter.counter(named).add(UInt64(value), said)
                } else {
                    try meter.histogram(named).record(value, said)
                }
            }
            told.now = try moment(step, "time")
            if name.contains("/prometheus/") {
                taken.append(.text(try meter.prometheus()))
            } else {
                taken.append(try written(name, try meter.take(for: sending)))
            }
        }
        return .list(taken)
    }

    // MARK: Logs

    private static func logs(_ name: String, _ input: JSON) throws -> JSON {
        let told = Told()
        var options = TraceOptions()
        options.clock = { told.now }
        let logger = try TraceLogger(
            try input.string("service"), to: try endpoint(name), redactedBy: try Redactor(), options)
        for record in input["records"]?.items ?? [] {
            told.now = try moment(record, "time")
            var within: SpanContext?
            if let given = record["context"], given != JSON.null { within = try context(given) }
            let severity = try only(TraceLogger.Severity(rawValue: try record.string("severity")))
            try logger.emit(severity, try record.string("body"), try attributes(record["attributes"]), in: within)
        }
        return try written(name, try logger.take())
    }

    // MARK: What a collector answers

    /// How many of the records a vector sends the collector took.
    private static func settled(_ input: JSON) throws -> Int {
        guard let records = input["records"]?.asInt else { throw Unanswerable("no records") }
        let came: Result<Sent, any Error> = .success(
            Sent(
                status: 200, headers: [HeaderField("content-type", "application/json")],
                body: Array(try input.string("body").utf8)))
        let sending = try Endpoint.json(collector)
        var options = TraceOptions()
        options.clock = { Date(timeIntervalSince1970: 0) }
        options.random = { Array(repeating: 1, count: $0) }
        switch Signal(rawValue: try input.string("signal")) {
        case .traces?:
            let tracer = try Tracer("answered", to: sending, redactedBy: try Redactor(), options)
            for _ in 0..<records { try tracer.begin("sent")?.end() }
            return try tracer.settle(try only(try tracer.take()), came)
        case .metrics?:
            let meter = try Meter("answered", redactedBy: try Redactor(), .cumulative, options)
            for record in 0..<records {
                try meter.counter("sent").add(1, Attribute("record", .int(Int64(record))))
            }
            return try meter.settle(try only(try meter.take(for: sending)), came)
        case .logs?:
            let logger = try TraceLogger("answered", to: sending, redactedBy: try Redactor(), options)
            for _ in 0..<records { try logger.emit(.info, "sent") }
            return try logger.settle(try only(try logger.take()), came)
        case nil: throw Unanswerable("no signal")
        }
    }

    // MARK: Beside the vectors

    /// The names of an object of the tables in the order of their numbers.
    private func ordered(_ table: JSON?, _ field: String? = nil) -> [String] {
        (table?.members ?? [])
            .map { member in (member.name, (field.flatMap { member.value[$0] } ?? member.value).asInt ?? -1) }
            .sorted { $0.1 < $1.1 }
            .map(\.0)
    }

    func testTheNamesTheBoundsAndTheLimitsAreTheCrates() throws {
        let tables = try Vectors.tables("trace")
        let bounds = { (name: String) in try tables[name]?.items?.map { try TraceTests.double($0) } }
        XCTAssertEqual(Histogram.defaultBounds, try bounds("DEFAULT_BOUNDS"))
        XCTAssertEqual(Histogram.secondsBounds, try bounds("SECONDS_BOUNDS"))
        XCTAssertEqual(TraceNames.mostAnswerBytes, tables["MOST_ANSWER"]?.asInt)
        XCTAssertEqual(TraceNames.mostMembers, tables["MOST_MEMBERS"]?.asInt)
        XCTAssertEqual(TraceNames.overflow, tables["OVERFLOW"]?.asText)
        XCTAssertEqual(TraceNames.scope, tables["SCOPE"]?.asText)
        XCTAssertEqual(TraceNames.service, tables["SERVICE"]?.asText)
        XCTAssertEqual(TraceNames.traceparent, tables["TRACEPARENT"]?.asText)
        XCTAssertEqual(TraceNames.tracestate, tables["TRACESTATE"]?.asText)
        let limits = tables.at("LIMITS")
        let ours = TraceLimits()
        XCTAssertEqual(ours.records, limits["records"]?.asInt)
        XCTAssertEqual(ours.batch, limits["batch"]?.asInt)
        XCTAssertEqual(ours.attributes, limits["attributes"]?.asInt)
        XCTAssertEqual(ours.value, limits["value"]?.asInt)
        XCTAssertEqual(ours.series, limits["series"]?.asInt)
        XCTAssertEqual(ours.bytes, limits["bytes"]?.asInt)
        XCTAssertEqual(ours.wait.wholeMillis, limits["wait_ms"]?.asInt.map { Int64($0) })
    }

    func testEveryKindSeverityTemporalitySignalAndEncodingIsTheCrates() throws {
        let tables = try Vectors.tables("trace")
        XCTAssertEqual(TraceSpan.Kind.allCases.map(\.rawValue), ordered(tables["KINDS"]))
        XCTAssertEqual(TraceLogger.Severity.allCases.map(\.rawValue), ordered(tables["SEVERITIES"], "number"))
        XCTAssertEqual(Meter.Temporality.allCases.map(\.rawValue), ordered(tables["TEMPORALITIES"]))
        let signals = Set((tables["SIGNALS"]?.members ?? []).map(\.name))
        XCTAssertEqual(Set(Signal.allCases.map(\.rawValue)), signals)
        let encodings = Set((tables["ENCODINGS"]?.members ?? []).map(\.name))
        XCTAssertEqual(Set(Encoding.allCases.map(\.rawValue)), encodings)
    }

    func testASpanIsNotBegunWithoutRandomBytes() throws {
        var options = TraceOptions()
        options.random = { count in Array(repeating: 1, count: count - 1) }
        let tracer = try Tracer(
            "short", to: try .json(TraceTests.collector), redactedBy: try Redactor(), options)
        XCTAssertNil(try tracer.begin("drawn from too little"))
        XCTAssertEqual(try tracer.counts().undrawn, 1)
    }

    func testASpanLastsAsLongAsItsClockWentOn() throws {
        for (ended, end) in [
            (1, "1797238801000000000"), (0.0005, "1797238800000500000"), (-5, "1797238800000000000"),
        ] as [(Double, String)] {
            let began = Date(timeIntervalSince1970: 1_797_238_800)
            let told = Told(began)
            var options = TraceOptions()
            options.clock = { told.now }
            let tracer = try Tracer(
                "notes", to: try .json(TraceTests.collector), redactedBy: try Redactor(), options)
            let span = try XCTUnwrap(try tracer.begin("work"))
            told.now = began.addingTimeInterval(ended)
            try span.end()
            told.now = began
            let sent = String(decoding: try XCTUnwrap(try tracer.take()).body, as: UTF8.self)
            XCTAssertTrue(sent.contains("\"startTimeUnixNano\":\"1797238800000000000\""), sent)
            XCTAssertTrue(sent.contains("\"endTimeUnixNano\":\"\(end)\""), sent)
        }
    }

    func testAClockPastTheLastInstantIsRefused() throws {
        let told = Told(Date(timeIntervalSince1970: 0))
        var options = TraceOptions()
        options.clock = { told.now }
        let endpoint = try Endpoint.json(TraceTests.collector)
        let meter = try Meter("notes", redactedBy: try Redactor(), .cumulative, options)
        let logger = try TraceLogger("notes", to: endpoint, redactedBy: try Redactor(), options)
        let tracer = try Tracer("notes", to: endpoint, redactedBy: try Redactor(), options)
        told.now = .distantFuture.addingTimeInterval(1e12)
        for ask in [
            { _ = try tracer.begin("work") }, { _ = try tracer.isDue() }, { _ = try meter.take(for: endpoint) },
            { _ = try meter.prometheus() }, { try logger.emit(.info, "sent") }, { _ = try logger.isDue() },
        ] as [() throws -> Void] {
            XCTAssertThrowsError(try ask()) { XCTAssertEqual(($0 as? EngineError)?.kind, EngineError.request) }
        }
    }

    func testAnExportHandsItsSecretsOverAsTheyWereBound() throws {
        let hosts = try Bound(["collector.example", "cdn.example"]).overPlain()
        let url = Secret("https://collector.example/v1/hush", named: "COLLECTOR_URL").bound(to: hosts)
        let key = try Secret("Bearer tok-4f9a", named: "COLLECTOR_KEY").only(to: "collector.example")
        let free = Secret("unbound")
        let tracer = try Tracer(
            "notes", to: try .json(url, headers: [.init("authorization", key), .init("x-free", free)]),
            redactedBy: try Redactor())
        try tracer.begin("work")?.end()
        let export = try XCTUnwrap(try tracer.take())
        XCTAssertEqual(export.url, url)
        func value(_ name: String) -> Secret? { export.headers.first { $0.name == name }?.value.secrets.first }
        XCTAssertEqual(value("authorization"), key)
        XCTAssertEqual(value("x-free")?.expose(), "unbound")
        XCTAssertNil(value("x-free")?.bound)
        XCTAssertThrowsError(try value("authorization")?.check(host: "evil.example", secure: true)) {
            XCTAssertEqual(($0 as? Misdirected)?.secret, "COLLECTOR_KEY")
        }
    }

    func testATracerHoldsNoMoreBytesThanItIsTold() throws {
        // A span of a name of one letter counts for 257.
        for (bytes, held) in [(257, 1), (256, 0)] {
            var options = TraceOptions()
            options.limits.bytes = bytes
            let tracer = try Tracer(
                "notes", to: try .json(TraceTests.collector), redactedBy: try Redactor(), options)
            try tracer.begin("a")?.end()
            XCTAssertEqual(try tracer.pending(), held)
        }
    }

    func testAFlushSendsEveryBatchAndCountsWhatWentUnanswered() async throws {
        var options = TraceOptions()
        options.limits.batch = 2
        let logger = try TraceLogger(
            "flushed", to: try .json(TraceTests.collector), redactedBy: try Redactor(), options)
        for _ in 0..<5 { try logger.emit(.info, "sent") }
        let took = try await logger.flush { export in
            Sent(
                status: export.method == "POST" ? 200 : 405,
                headers: [HeaderField("content-type", "application/json")], body: Array("{}".utf8))
        }
        XCTAssertEqual(took, 5)
        XCTAssertEqual(try logger.pending(), 0)
        try logger.emit(.info, "lost")
        do {
            _ = try await logger.flush { _ in throw Unanswered(.unconnected) }
            XCTFail("a flush that nobody answered is counted as taken")
        } catch let refused as ExportError {
            XCTAssertEqual(refused.records, 1)
        }
        XCTAssertEqual(try logger.counts().sent, 5)
        XCTAssertEqual(try logger.counts().failed, 1)
    }
}
