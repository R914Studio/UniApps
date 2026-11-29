import Foundation

// Picture settings, like the Windows app's Picture panel. What needs an
// NVIDIA graphics card there (RTX upscaling, RTX HDR, smooth motion) is done
// differently or left out on iPhone:
//   - AI upscaling: Apple's MetalFX upscaler on the iPhone's graphics chip
//     (see Upscaler.swift), up to the screen's resolution.
//   - Deinterlace, deband, sharpness and brightness / contrast / saturation /
//     gamma: FFmpeg filters mpv runs on the iPhone's processor (bwdif, gradfun,
//     cas, eq), so they also work in picture-in-picture.
//   - Sharper scaling: mpv's higher-quality (slower) colour conversion and scaling.

/// One set for everything that plays. Sliders run from -50 to 50
/// (0 = unchanged), sharpness 0 to 100. Same keys as the Windows app.
struct Picture: Codable, Equatable {
    var aiUpscale = true
    var deinterlace = true
    var deband = true
    var hqScaling = true
    var sharpness = 0.0
    var brightness = 0.0
    var contrast = 0.0
    var saturation = 0.0
    var gamma = 0.0

    enum CodingKeys: String, CodingKey {
        case deinterlace, deband, sharpness, brightness, contrast, saturation, gamma
        case aiUpscale = "ai_upscale"
        case hqScaling = "hq_scaling"
    }

    init() {}

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let d = Picture()
        aiUpscale = try c.decodeIfPresent(Bool.self, forKey: .aiUpscale) ?? d.aiUpscale
        deinterlace = try c.decodeIfPresent(Bool.self, forKey: .deinterlace) ?? d.deinterlace
        deband = try c.decodeIfPresent(Bool.self, forKey: .deband) ?? d.deband
        hqScaling = try c.decodeIfPresent(Bool.self, forKey: .hqScaling) ?? d.hqScaling
        sharpness = try c.decodeIfPresent(Double.self, forKey: .sharpness) ?? 0
        brightness = try c.decodeIfPresent(Double.self, forKey: .brightness) ?? 0
        contrast = try c.decodeIfPresent(Double.self, forKey: .contrast) ?? 0
        saturation = try c.decodeIfPresent(Double.self, forKey: .saturation) ?? 0
        gamma = try c.decodeIfPresent(Double.self, forKey: .gamma) ?? 0
    }

    /// Any of the four colour sliders moved.
    var hasColour: Bool { [brightness, contrast, saturation, gamma].contains { $0.rounded() != 0 } }
    var hasSharpness: Bool { sharpness.rounded() > 0 }

    /// FFmpeg's eq settings for the colour sliders (mpv's own scale: ±100
    /// would be the extremes; the sliders stop at ±50).
    var eqValues: [(String, String)] {
        [
            ("brightness", num(brightness / 100)),
            ("contrast", num(1 + contrast / 100)),
            ("saturation", num(1 + saturation / 100)),
            ("gamma", num(pow(8, gamma / 100))),
        ]
    }

    var casStrength: String { num(min(max(sharpness, 0), 100) / 100) }

    /// mpv's video filter chain for these settings ("" = none).
    var mpvFilters: String {
        var parts: [String] = []
        // Only interlaced pictures are touched; each field becomes a frame
        // (50 smooth frames a second from a 25-frame interlaced channel).
        if deinterlace { parts.append("@udeint:lavfi-bwdif=mode=send_field:deint=interlaced") }
        if deband { parts.append("@udeband:lavfi-gradfun=strength=1.2:radius=16") }
        if hasColour { parts.append("@ueq:lavfi-eq=" + eqValues.map { "\($0.0)=\($0.1)" }.joined(separator: ":")) }
        if hasSharpness { parts.append("@ucas:lavfi-cas=strength=\(casStrength)") }
        return parts.joined(separator: ",")
    }

    /// The same filters are in the chain, only their numbers differ: those
    /// can be changed while playing without restarting the chain.
    func sameFilters(as other: Picture) -> Bool {
        (deinterlace, deband, hasColour, hasSharpness) == (other.deinterlace, other.deband, other.hasColour, other.hasSharpness)
    }
}

private func num(_ v: Double) -> String { String(format: "%.3f", v) }

/// "1080p", "720p", "4K"…, from the decoded picture size.
func resolutionLabel(width w: Int, height h: Int) -> String? {
    guard w > 0, h > 0 else { return nil }
    if w >= 3800 || h >= 2100 { return "4K" }
    if w >= 2500 || h >= 1400 { return "1440p" }
    if w >= 1900 || h >= 1000 { return "1080p" }
    if w >= 1270 || h >= 700 { return "720p" }
    if h >= 560 { return "576p" }
    if h >= 470 { return "480p" }
    return "\(h)p"
}
