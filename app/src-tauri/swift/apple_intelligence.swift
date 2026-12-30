import Dispatch
import Foundation
import FoundationModels

@available(macOS 26.0, *)
@Generable
private struct CleanedTranscript: Sendable {
    let cleanedText: String
}

/// Asked for field by field: told to write the whole layout itself, the
/// small model on the Mac mixes the sections up.
@available(macOS 26.0, *)
@Generable
private struct RecordingSummary: Sendable {
    @Generable
    struct Step: Sendable {
        @Guide(description: "Who does it: Me, or a name")
        let who: String
        @Guide(description: "What they will do")
        let what: String
        @Guide(description: "When it is due, or empty")
        let due: String
    }

    @Guide(description: "A title of two to six words")
    let title: String
    @Guide(description: "Two or three sentences on what it was about")
    let overview: String
    @Guide(description: "The most important facts, one short sentence each")
    let keyPoints: [String]
    @Guide(description: "What was decided. Empty if nothing was")
    let decisions: [String]
    @Guide(description: "Tasks somebody took on. Empty if there are none")
    let nextSteps: [Step]

    var markdown: String {
        var parts = ["# \(title)", overview]
        func section(_ name: String, _ lines: [String]) {
            if !lines.isEmpty {
                parts.append(([name] + lines).joined(separator: "\n"))
            }
        }
        section("## Key points", keyPoints.map { "- \($0)" })
        section("## Decisions", decisions.map { "- \($0)" })
        section("## Next steps", nextSteps.map { step in
            let who = step.who.isEmpty ? "" : "\(step.who): "
            let due = step.due.isEmpty ? "" : ", \(step.due)"
            return "- [ ] \(who)\(step.what)\(due)"
        })
        return parts.joined(separator: "\n\n")
    }
}

// MARK: - Swift implementation for Apple LLM integration
// This file is compiled via Cargo build script for Apple Silicon targets

private typealias ResponsePointer = UnsafeMutablePointer<AppleLLMResponse>

private func duplicateCString(_ text: String) -> UnsafeMutablePointer<CChar>? {
    return text.withCString { basePointer in
        guard let duplicated = strdup(basePointer) else {
            return nil
        }
        return duplicated
    }
}

private func truncatedText(_ text: String, limit: Int) -> String {
    guard limit > 0 else { return text }
    let words = text.split(
        maxSplits: .max,
        omittingEmptySubsequences: true,
        whereSeparator: { $0.isWhitespace || $0.isNewline }
    )
    if words.count <= limit {
        return text
    }
    return words.prefix(limit).joined(separator: " ")
}

@_cdecl("is_apple_intelligence_available")
public func isAppleIntelligenceAvailable() -> Int32 {
    guard #available(macOS 26.0, *) else {
        return 0
    }

    let model = SystemLanguageModel.default
    switch model.availability {
    case .available:
        return 1
    case .unavailable:
        return 0
    }
}

@_cdecl("process_text_with_system_prompt_apple")
public func processTextWithSystemPrompt(
    _ systemPrompt: UnsafePointer<CChar>,
    _ userContent: UnsafePointer<CChar>,
    maxTokens: Int32,
    shape: Int32
) -> UnsafeMutablePointer<AppleLLMResponse> {
    let swiftSystemPrompt = String(cString: systemPrompt)
    let swiftUserContent = String(cString: userContent)
    let responsePtr = ResponsePointer.allocate(capacity: 1)
    responsePtr.initialize(to: AppleLLMResponse(response: nil, success: 0, error_message: nil))

    guard #available(macOS 26.0, *) else {
        responsePtr.pointee.error_message = duplicateCString(
            "Apple Intelligence requires macOS 26 or newer."
        )
        return responsePtr
    }

    let model = SystemLanguageModel.default
    guard model.availability == .available else {
        responsePtr.pointee.error_message = duplicateCString(
            "Apple Intelligence is not currently available on this device."
        )
        return responsePtr
    }

    let tokenLimit = max(0, Int(maxTokens))
    let semaphore = DispatchSemaphore(value: 0)

    // Thread-safe container to pass results from async task back to calling thread
    final class ResultBox: @unchecked Sendable {
        var response: String?
        var error: String?
    }
    let box = ResultBox()

    Task.detached(priority: .userInitiated) {
        defer { semaphore.signal() }
        do {
            let session = LanguageModelSession(
                model: model,
                instructions: swiftSystemPrompt
            )
            var output: String

            switch shape {
            case 3:
                // It only rewords what the user said, so it may be about
                // anything, and the same words should give the same answer.
                let session = LanguageModelSession(
                    model: SystemLanguageModel(guardrails: .permissiveContentTransformations),
                    instructions: swiftSystemPrompt
                )
                output = try await session.respond(
                    to: swiftUserContent,
                    options: GenerationOptions(sampling: .greedy)
                ).content
            case 1:
                output = try await session.respond(to: swiftUserContent).content
            case 2:
                output = try await session.respond(
                    to: swiftUserContent,
                    generating: RecordingSummary.self
                ).content.markdown
            default: do {
                let structured = try await session.respond(
                    to: swiftUserContent,
                    generating: CleanedTranscript.self
                )
                output = structured.content.cleanedText
            } catch {
                let fallbackGeneration = try await session.respond(to: swiftUserContent)
                output = fallbackGeneration.content
            }
            }

            if tokenLimit > 0 {
                output = truncatedText(output, limit: tokenLimit)
            }
            box.response = output
        } catch {
            box.error = error.localizedDescription
        }
    }

    semaphore.wait()

    // Write to responsePtr on the calling thread after task completes
    if let response = box.response {
        responsePtr.pointee.response = duplicateCString(response)
        responsePtr.pointee.success = 1
    } else {
        responsePtr.pointee.error_message = duplicateCString(box.error ?? "Unknown error")
    }

    return responsePtr
}

@_cdecl("free_apple_llm_response")
public func freeAppleLLMResponse(_ response: UnsafeMutablePointer<AppleLLMResponse>?) {
    guard let response = response else { return }

    if let responseStr = response.pointee.response {
        free(UnsafeMutablePointer(mutating: responseStr))
    }

    if let errorStr = response.pointee.error_message {
        free(UnsafeMutablePointer(mutating: errorStr))
    }

    response.deallocate()
}