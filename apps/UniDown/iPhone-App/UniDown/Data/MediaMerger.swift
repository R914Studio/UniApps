import AVFoundation
import Foundation

/// Replaces the PC server's ffmpeg steps with AVFoundation:
///  * merge yt-dlp's separate video + audio streams into one MP4
///  * make sure the result is H.264/HEVC + AAC so Photos accepts it
enum MediaMerger {
    static func merge(video: URL, audio: URL, to output: URL) async throws {
        let videoAsset = AVURLAsset(url: video)
        let audioAsset = AVURLAsset(url: audio)
        guard let videoTrack = try await videoAsset.loadTracks(withMediaType: .video).first else {
            throw EngineError("No video track")
        }
        let composition = AVMutableComposition()
        let videoRange = try await videoTrack.load(.timeRange)
        guard let compVideo = composition.addMutableTrack(withMediaType: .video,
                                                          preferredTrackID: kCMPersistentTrackID_Invalid) else {
            throw EngineError("Couldn't create video track")
        }
        try compVideo.insertTimeRange(CMTimeRange(start: .zero, duration: videoRange.duration),
                                      of: videoTrack, at: .zero)
        compVideo.preferredTransform = try await videoTrack.load(.preferredTransform)

        if let audioTrack = try await audioAsset.loadTracks(withMediaType: .audio).first,
           let compAudio = composition.addMutableTrack(withMediaType: .audio,
                                                       preferredTrackID: kCMPersistentTrackID_Invalid) {
            let audioRange = try await audioTrack.load(.timeRange)
            let duration = CMTimeMinimum(audioRange.duration, videoRange.duration)
            try compAudio.insertTimeRange(CMTimeRange(start: .zero, duration: duration), of: audioTrack, at: .zero)
        }

        try? FileManager.default.removeItem(at: output)
        do {
            try await export(composition, preset: AVAssetExportPresetPassthrough, to: output)
        } catch {
            // Passthrough can't put some codecs into MP4: re-encode instead.
            try? FileManager.default.removeItem(at: output)
            try await export(composition, preset: AVAssetExportPresetHighestQuality, to: output)
        }
    }

    /// Returns a file Photos will accept: the original when it's already
    /// H.264/HEVC(hvc1) + AAC in MP4/MOV, otherwise a re-encoded copy. Falls back
    /// to the original if conversion isn't possible.
    static func makePhotosCompatible(_ url: URL) async -> URL {
        let asset = AVURLAsset(url: url)
        guard let track = try? await asset.loadTracks(withMediaType: .video).first,
              let descriptions = try? await track.load(.formatDescriptions),
              let format = descriptions.first
        else { return url }
        let codec = CMFormatDescriptionGetMediaSubType(format)
        var audioOK = true
        if let audio = try? await asset.loadTracks(withMediaType: .audio).first,
           let audioFormats = try? await audio.load(.formatDescriptions), let af = audioFormats.first {
            audioOK = CMFormatDescriptionGetMediaSubType(af) == kAudioFormatMPEG4AAC
        }
        let videoOK = codec == kCMVideoCodecType_H264 || codec == kCMVideoCodecType_HEVC
        let containerOK = ["mp4", "m4v", "mov"].contains(url.pathExtension.lowercased())
        if videoOK && audioOK && containerOK { return url }

        let out = url.deletingLastPathComponent()
            .appendingPathComponent(url.deletingPathExtension().lastPathComponent + "_ios.mp4")
        try? FileManager.default.removeItem(at: out)
        let preset = videoOK && audioOK ? AVAssetExportPresetPassthrough : AVAssetExportPresetHighestQuality
        do {
            try await export(asset, preset: preset, to: out)
            try? FileManager.default.removeItem(at: url)
            return out
        } catch {
            return url
        }
    }

    static func export(_ asset: AVAsset, preset: String, to output: URL) async throws {
        guard let session = AVAssetExportSession(asset: asset, presetName: preset) else {
            throw EngineError("Export unavailable")
        }
        session.outputURL = output
        session.outputFileType = .mp4
        session.shouldOptimizeForNetworkUse = true
        await session.export()
        if session.status != .completed {
            throw session.error ?? EngineError("Export failed")
        }
    }
}
