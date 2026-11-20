import Photos
import UIKit

/// Saves downloads straight into Photos (the web app did this through the
/// iOS share sheet's "Save Image/Video"). Falls back to the share sheet.
enum PhotoSaver {
    static func save(_ files: [DownloadedFile]) async throws {
        let status = await PHPhotoLibrary.requestAuthorization(for: .addOnly)
        guard status == .authorized || status == .limited else {
            throw EngineError("Photos access is off. Allow it in Settings › UNIDOWN › Photos.")
        }
        try await PHPhotoLibrary.shared().performChanges {
            for file in files {
                let request = PHAssetCreationRequest.forAsset()
                let options = PHAssetResourceCreationOptions()
                options.originalFilename = file.url.lastPathComponent
                request.addResource(with: file.kind == .video ? .video : .photo, fileURL: file.url, options: options)
            }
        }
    }
}

enum ShareSheet {
    /// Presents the system share sheet (Save to Files, AirDrop, …) for the given files.
    @MainActor
    static func present(_ urls: [URL]) {
        guard let root = UIApplication.shared.connectedScenes
            .compactMap({ ($0 as? UIWindowScene)?.keyWindow })
            .first?.rootViewController else { return }
        var top = root
        while let presented = top.presentedViewController { top = presented }
        let controller = UIActivityViewController(activityItems: urls, applicationActivities: nil)
        if let popover = controller.popoverPresentationController {
            popover.sourceView = top.view
            popover.sourceRect = CGRect(x: top.view.bounds.midX, y: top.view.bounds.midY, width: 1, height: 1)
            popover.permittedArrowDirections = []
        }
        top.present(controller, animated: true)
    }
}

/// Loads thumbnails with the headers the extractor asked for (some CDNs need them).
actor ThumbnailLoader {
    static let shared = ThumbnailLoader()
    private let cache = NSCache<NSString, UIImage>()

    func image(for preview: Preview) async -> UIImage? {
        let key = preview.url as NSString
        if let cached = cache.object(forKey: key) { return cached }
        guard let url = URL(string: preview.url), url.scheme == "https" || url.scheme == "http" else { return nil }
        var request = URLRequest(url: url, timeoutInterval: 30)
        for (k, v) in preview.headers { request.setValue(v, forHTTPHeaderField: k) }
        guard let (data, response) = try? await URLSession.shared.data(for: request),
              (response as? HTTPURLResponse).map({ $0.statusCode < 400 }) ?? true,
              let image = UIImage(data: data)
        else { return nil }
        let thumb = image.preparingThumbnail(of: CGSize(width: 600, height: 600 * image.size.height / max(image.size.width, 1))) ?? image
        cache.setObject(thumb, forKey: key)
        return thumb
    }
}
