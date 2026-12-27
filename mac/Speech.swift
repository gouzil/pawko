import AVFoundation

// Synthesize once, in memory. The client receives the same waveform that will be played.
final class Output: NSObject, AVSpeechSynthesizerDelegate {
    lazy var engine = AVAudioEngine()
    lazy var player = AVAudioPlayerNode()
    private var samples = [Float]()
    private var rate = 0.0

    func append(_ buffer: AVAudioBuffer) {
        guard let b = buffer as? AVAudioPCMBuffer, b.frameLength > 0 else { return }
        guard let channel = b.floatChannelData, b.format.channelCount == 1,
              samples.count + Int(b.frameLength) <= 4_000_000,
              rate == 0 || rate == b.format.sampleRate else { exit(2) }
        rate = b.format.sampleRate
        samples.append(contentsOf: UnsafeBufferPointer(start: channel[0], count: Int(b.frameLength)))
    }

    func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didFinish utterance: AVSpeechUtterance) {
        guard rate >= 16000, !samples.isEmpty,
              let format = AVAudioFormat(standardFormatWithSampleRate: rate, channels: 1),
              let pcm = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(samples.count)) else { exit(3) }
        pcm.frameLength = pcm.frameCapacity
        pcm.floatChannelData![0].update(from: samples, count: samples.count)
        // Reference for a 16 kHz input. Keep the native rate for the actual output.
        let ref = (0..<Int(Double(samples.count) * 16000 / rate)).map { i -> Int16 in
            let index = Double(i) * rate / 16000
            let a = Int(index), b = min(a + 1, samples.count - 1)
            let value = samples[a] + (samples[b] - samples[a]) * Float(index - Double(a))
            return Int16(clamping: Int(value * 32767)).littleEndian
        }
        let out = FileHandle.standardOutput
        var size = UInt32(ref.count * 2).bigEndian
        withUnsafeBytes(of: &size) { out.write(Data($0)) }
        ref.withUnsafeBytes { out.write(Data($0)) }
        out.closeFile()
        let mode = Array(CommandLine.arguments.dropFirst())
        let offline = mode == ["--offline"]
        let silentCheck = mode == ["--check-output"]
        if mode == ["--render"] { exit(0) }
        guard offline || silentCheck || mode == ["--play"] else { exit(12) }
        guard readLine() == "ready" else { exit(4) }
        engine.attach(player)
        engine.connect(player, to: engine.mainMixerNode, format: format)
        if offline {
            do { try engine.enableManualRenderingMode(.offline, format: format, maximumFrameCount: 1024) }
            catch { exit(7) }
        }
        do { try engine.start() } catch { exit(5) }
        if offline {
            player.scheduleBuffer(pcm)
            player.play()
            guard let chunk = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 1024) else { exit(7) }
            var played = 0
            while played < samples.count {
                let frames = AVAudioFrameCount(min(1024, samples.count - played))
                guard (try? engine.renderOffline(frames, to: chunk)) == .success, chunk.frameLength == frames,
                      let data = chunk.floatChannelData else { exit(8) }
                for i in 0..<Int(frames) where abs(data[0][i] - samples[played+i]) > 0.001 { exit(9) }
                played += Int(frames)
            }
            exit(0)
        }
        if silentCheck {
            // Only a separate, verified zero buffer may reach the system output during this check.
            let count = AVAudioFrameCount(rate / 10)
            guard let zeros = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: count),
                  let channel = zeros.floatChannelData else { exit(11) }
            zeros.frameLength = count
            channel[0].update(repeating: 0, count: Int(count))
            guard UnsafeBufferPointer(start: channel[0], count: Int(count)).allSatisfy({ $0 == 0 }) else { exit(11) }
            player.scheduleBuffer(zeros, completionCallbackType: .dataPlayedBack) { _ in exit(0) }
        } else {
            player.scheduleBuffer(pcm, completionCallbackType: .dataPlayedBack) { _ in exit(0) }
        }
        player.play()
    }
}

guard let message = readLine(), !message.isEmpty, message.utf8.count <= 32768 else { exit(1) }
// The system display name changes with the app locale (Tingting / 婷婷).
guard let voice = AVSpeechSynthesisVoice.speechVoices().first(where: {
    $0.language == "zh-CN" && $0.identifier.hasSuffix(".Tingting")
}) else { exit(10) }
let synth = AVSpeechSynthesizer()
let output = Output()
synth.delegate = output
let utterance = AVSpeechUtterance(string: message)
utterance.voice = voice
synth.write(utterance, toBufferCallback: output.append)
DispatchQueue.main.asyncAfter(deadline: .now() + 200) { exit(6) }
RunLoop.main.run()
