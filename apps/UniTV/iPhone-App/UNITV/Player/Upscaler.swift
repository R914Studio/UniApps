import CoreVideo
import Metal
#if canImport(MetalFX) && !targetEnvironment(simulator)
import MetalFX
#endif

// AI upscaling on iPhone: Apple's MetalFX spatial upscaler, on the graphics
// chip of Apple silicon (M1 and later, and recent A chips). It enlarges the
// picture mpv draws to the size the screen shows it, rebuilding edges and
// detail instead of just stretching. The iPhone version of the Windows app's
// NVIDIA RTX Video Super Resolution.
//
// Apps may not use the graphics chip in the background, so while UniTV is
// in the background (picture-in-picture) frames are shown as mpv draws them.

#if canImport(MetalFX) && !targetEnvironment(simulator)
final class Upscaler {
    private let device: MTLDevice
    private let queue: MTLCommandQueue
    private var cache: CVMetalTextureCache?
    private var scaler: MTLFXSpatialScaler?
    private var scalerSize = (0, 0, 0, 0)
    private var pool: CVPixelBufferPool?
    private var poolSize = (0, 0)

    /// Whether this iPhone can upscale with MetalFX.
    static let supported: Bool = {
        guard let device = MTLCreateSystemDefaultDevice() else { return false }
        return MTLFXSpatialScalerDescriptor.supportsDevice(device)
    }()

    init?() {
        guard Upscaler.supported, let device = MTLCreateSystemDefaultDevice(), let queue = device.makeCommandQueue() else { return nil }
        self.device = device
        self.queue = queue
        CVMetalTextureCacheCreate(nil, nil, device, nil, &cache)
        if cache == nil { return nil }
    }

    /// `input` (BGRA) enlarged to `w`×`h`, or nil if it couldn't be done.
    func upscale(_ input: CVPixelBuffer, to w: Int, _ h: Int) -> CVPixelBuffer? {
        let iw = CVPixelBufferGetWidth(input), ih = CVPixelBufferGetHeight(input)
        if scaler == nil || scalerSize != (iw, ih, w, h) {
            let d = MTLFXSpatialScalerDescriptor()
            d.inputWidth = iw
            d.inputHeight = ih
            d.outputWidth = w
            d.outputHeight = h
            d.colorTextureFormat = .bgra8Unorm
            d.outputTextureFormat = .bgra8Unorm
            // The picture is in ordinary (gamma-encoded) colour, not linear light.
            d.colorProcessingMode = .perceptual
            scaler = d.makeSpatialScaler(device: device)
            scalerSize = (iw, ih, w, h)
        }
        guard let scaler, let output = outputBuffer(w, h),
              let inTex = texture(input, iw, ih, usage: scaler.colorTextureUsage),
              let outTex = texture(output, w, h, usage: scaler.outputTextureUsage),
              let colour = CVMetalTextureGetTexture(inTex), let out = CVMetalTextureGetTexture(outTex),
              let commands = queue.makeCommandBuffer() else { return nil }
        scaler.colorTexture = colour
        scaler.outputTexture = out
        scaler.inputContentWidth = iw
        scaler.inputContentHeight = ih
        scaler.encode(commandBuffer: commands)
        commands.commit()
        commands.waitUntilCompleted()
        // inTex / outTex stay alive until here, while the chip uses them.
        withExtendedLifetime((inTex, outTex)) {}
        return commands.status == .completed ? output : nil
    }

    private func texture(_ buffer: CVPixelBuffer, _ w: Int, _ h: Int, usage: MTLTextureUsage) -> CVMetalTexture? {
        guard let cache else { return nil }
        let attrs = [kCVMetalTextureUsage as String: NSNumber(value: usage.rawValue)] as CFDictionary
        var tex: CVMetalTexture?
        CVMetalTextureCacheCreateTextureFromImage(nil, cache, buffer, attrs, .bgra8Unorm, w, h, 0, &tex)
        return tex
    }

    private func outputBuffer(_ w: Int, _ h: Int) -> CVPixelBuffer? {
        if pool == nil || poolSize != (w, h) {
            pool = nil
            CVPixelBufferPoolCreate(nil, nil, pixelBufferAttributes(w, h), &pool)
            poolSize = (w, h)
        }
        guard let pool else { return nil }
        var buffer: CVPixelBuffer?
        CVPixelBufferPoolCreatePixelBuffer(nil, pool, &buffer)
        return buffer
    }
}

#else
/// No MetalFX here (the simulator): no AI upscaling.
final class Upscaler {
    static let supported = false
    init?() { return nil }
    func upscale(_ input: CVPixelBuffer, to w: Int, _ h: Int) -> CVPixelBuffer? { nil }
}
#endif

/// BGRA pixel buffers the display layer, Metal and MetalFX can all use.
func pixelBufferAttributes(_ w: Int, _ h: Int) -> CFDictionary {
    [
        kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
        kCVPixelBufferWidthKey as String: w,
        kCVPixelBufferHeightKey as String: h,
        kCVPixelBufferIOSurfacePropertiesKey as String: [String: Any](),
        kCVPixelBufferMetalCompatibilityKey as String: true,
    ] as CFDictionary
}
