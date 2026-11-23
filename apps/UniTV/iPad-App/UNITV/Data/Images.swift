import SwiftUI
import UIKit

// Channel logos, posters and backdrops: downloaded once to a disk cache,
// scaled down, and kept in memory while they are being shown.

actor ImageStore {
    static let shared = ImageStore()

    private let memory: NSCache<NSString, UIImage> = {
        let c = NSCache<NSString, UIImage>()
        c.countLimit = 400
        return c
    }()
    private var loading: [String: Task<UIImage?, Never>] = [:]

    private var folder: URL {
        let dir = cacheRoot().appendingPathComponent("images")
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir
    }

    /// The picture at `url`, at most `maxSide` pixels on its longest side.
    func image(_ url: String, maxSide: CGFloat) async -> UIImage? {
        guard url.hasPrefix("http://") || url.hasPrefix("https://"), let remote = URL(string: url) else { return nil }
        let key = "\(url)#\(Int(maxSide))"
        if let hit = memory.object(forKey: key as NSString) { return hit }
        if let task = loading[key] { return await task.value }
        let file = folder.appendingPathComponent(String(format: "%016llx", fnv64(url)))
        let task = Task<UIImage?, Never>.detached(priority: .utility) {
            var data = try? Data(contentsOf: file)
            if data == nil || data!.isEmpty {
                data = try? await download(remote)
                if let data { try? data.write(to: file) }
            }
            guard let data, let image = UIImage(data: data) else { return nil }
            return image.preparingThumbnail(of: fitted(image.size, maxSide: maxSide)) ?? image
        }
        loading[key] = task
        let image = await task.value
        loading[key] = nil
        if let image { memory.setObject(image, forKey: key as NSString) }
        return image
    }
}

private func fitted(_ size: CGSize, maxSide: CGFloat) -> CGSize {
    let scale = min(1, maxSide / max(size.width, size.height, 1))
    return CGSize(width: size.width * scale, height: size.height * scale)
}

/// How big a picture is kept (longest side in pixels).
enum PictureSize: CGFloat {
    case logo = 200
    case poster = 520
    case backdrop = 1400
}

/// A picture from the web filling its frame (cropped), or `placeholder`
/// until it has loaded.
struct RemoteImage<Placeholder: View>: View {
    let url: String
    var size: PictureSize = .poster
    var fit = false
    @ViewBuilder var placeholder: () -> Placeholder
    @State private var image: UIImage?

    var body: some View {
        ZStack {
            if let image {
                if fit {
                    Image(uiImage: image).resizable().scaledToFit()
                } else {
                    Image(uiImage: image).resizable().scaledToFill()
                }
            } else {
                placeholder()
            }
        }
        .task(id: url) {
            image = await ImageStore.shared.image(url, maxSide: size.rawValue)
        }
    }
}
