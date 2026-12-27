import CLunarlight
import Foundation

/// The components the engine carries, each with its version, read once.
private let carried: Result<JSON, any Error> = Result {
    let frame = Frame()
    defer { frame.end() }
    try frame.done(lunarlight_versions(&frame.buffer, &frame.failure))
    return try frame.takeJSON()
}

/// The part of the engine a module calls: a component, by its name.
package struct Component: Sendable {
    package let name: String

    package init(_ name: String) { self.name = name }

    /// Refuses an engine that does not carry the component at this package's
    /// version: a module answers only with the engine it was released with.
    private func required() throws {
        guard let found = try carried.get().omissible(name, \.asText) else {
            throw EngineError.broken("the engine is built without \(name)")
        }
        guard found == version else {
            throw EngineError.broken("the engine carries \(name) \(found), and this package is \(version)")
        }
    }

    /// One operation of the component, lent `handles`: what `work` answers,
    /// with everything it was lent let go of whatever it throws.
    package func run<Answer>(_ handles: Handle..., work: (Frame) throws -> Answer) throws -> Answer {
        try required()
        let frame = Frame(handles)
        defer { frame.end() }
        return try work(frame)
    }

    /// What `call` answers as JSON.
    package func json(_ handles: Handle..., call: (Frame) throws -> LunarlightStatus) throws -> JSON {
        try answered(handles, call) { try $0.takeJSON() }
    }

    /// What `call` answers as a text.
    package func text(_ handles: Handle..., call: (Frame) throws -> LunarlightStatus) throws -> String {
        try answered(handles, call) { try $0.takeText() }
    }

    /// What `call` answers as a text, `nil` where it answers none.
    package func optional(_ handles: Handle..., call: (Frame) throws -> LunarlightStatus) throws -> String? {
        try answered(handles, call) { $0.takeOptional() }
    }

    /// What `call` answers as a flag.
    package func flag(_ handles: Handle..., call: (Frame) throws -> LunarlightStatus) throws -> Bool {
        try answered(handles, call) { $0.flag }
    }

    /// What `call` answers as a count.
    package func count(_ handles: Handle..., call: (Frame) throws -> LunarlightStatus) throws -> Int {
        try answered(handles, call) { $0.count }
    }

    /// What `call` answers as a name the library keeps.
    package func said(_ handles: Handle..., call: (Frame) throws -> LunarlightStatus) throws -> String {
        try answered(handles, call) { $0.takeSaid() }
    }

    /// Whether `call` was done, where it answers nothing.
    package func told(_ handles: Handle..., call: (Frame) throws -> LunarlightStatus) throws {
        try answered(handles, call) { _ in
            // That it was done is all there is to say.
        }
    }

    /// The handle `call` makes, which `free` frees.
    package func made(
        _ handles: Handle..., freedBy free: @escaping Free, call: (Frame) throws -> LunarlightStatus
    ) throws -> Handle {
        try answered(handles, call) { frame in
            guard let made = frame.takeHandle(free) else { throw EngineError.broken("the engine made no handle") }
            return made
        }
    }

    // MARK: One question of one handle

    /// What `function` writes of `handle`, as a text.
    package func text(of handle: Handle, _ function: WritesBuffer) throws -> String {
        try text(handle) { function($0.lend(handle), &$0.buffer, &$0.failure) }
    }

    /// What `function` writes of `handle`, `nil` where it writes nothing.
    package func optional(of handle: Handle, _ function: WritesBuffer) throws -> String? {
        try optional(handle) { function($0.lend(handle), &$0.buffer, &$0.failure) }
    }

    /// What `function` writes of `handle`, as JSON.
    package func json(of handle: Handle, _ function: WritesBuffer) throws -> JSON {
        try json(handle) { function($0.lend(handle), &$0.buffer, &$0.failure) }
    }

    /// The name `function` answers of `handle`.
    package func said(of handle: Handle, _ function: WritesSaid) throws -> String {
        try said(handle) { function($0.lend(handle), &$0.said, &$0.failure) }
    }

    /// The count `function` answers of `handle`.
    package func count(of handle: Handle, _ function: WritesCount) throws -> Int {
        try count(handle) { function($0.lend(handle), &$0.count, &$0.failure) }
    }

    /// The handle `function` makes of `handle`, which `free` frees.
    package func made(of handle: Handle, _ function: MakesHandle, freedBy free: @escaping Free) throws -> Handle {
        try made(handle, freedBy: free) { function($0.lend(handle), &$0.handle, &$0.failure) }
    }

    /// Whether `function` was done with `handle`.
    package func told(_ handle: Handle, _ function: Tells) throws {
        try told(handle) { function($0.lend(handle), &$0.failure) }
    }

    /// What `call`, which may ask the host, comes to first.
    package func step(_ handles: Handle..., call: (Frame) throws -> LunarlightStatus) throws -> Step {
        try required()
        let frame = Frame(handles)
        defer { frame.end() }
        return try frame.step(try call(frame))
    }

    private func answered<Answer>(
        _ handles: [Handle], _ call: (Frame) throws -> LunarlightStatus, _ take: (Frame) throws -> Answer
    ) throws -> Answer {
        try required()
        let frame = Frame(handles)
        defer { frame.end() }
        try frame.done(try call(frame))
        return try take(frame)
    }
}

extension Frame {
    /// The text a call answered, where it always answers one.
    package func takeText() throws -> String {
        guard let text = takeOptional() else {
            throw EngineError.broken("the engine answered nothing where it answers a text")
        }
        return text
    }

    /// The bytes a call answered, where it always answers some: none are an
    /// answer too, and an absent one is not.
    package func takeWhole() throws -> [UInt8] {
        guard let bytes = takeBytes() else {
            throw EngineError.broken("the engine answered nothing where it answers bytes")
        }
        return bytes
    }

    /// The JSON a call answered.
    package func takeJSON() throws -> JSON {
        var written = try takeWhole()
        defer { wipe(&written) }
        do {
            return try JSON(reading: written)
        } catch {
            throw EngineError.broken("the engine answered words that are not the JSON it writes")
        }
    }
}

extension Step {
    /// What the operation comes to, with each question answered by `ask` as
    /// it is asked. Nothing of the library is held while the host answers,
    /// so an answer may call this package again. What `ask` throws gives the
    /// operation up, and is thrown.
    package func answered(by ask: (JSON) async throws -> JSON) async throws -> JSON {
        var step = self
        while true {
            switch step {
            case .done(let answer): return answer
            case .asks(let asked): step = try asked.answered(try await ask(try asked.question()))
            }
        }
    }

    /// The same, for a host that answers without waiting.
    package func answeredAtOnce(by ask: (JSON) throws -> JSON) throws -> JSON {
        var step = self
        while true {
            switch step {
            case .done(let answer): return answer
            case .asks(let asked): step = try asked.answered(try ask(try asked.question()))
            }
        }
    }
}
