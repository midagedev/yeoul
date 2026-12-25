import CoreGraphics
import CYeoul
import Foundation
import ImageIO

/// The pictures that programs show. The engine knows where they are and has their bytes; those in view are decoded here.
final class Pictures {
    /// The most bytes of them that a terminal keeps.
    static let limit: UInt32 = 64 << 20
    /// A picture whose header says more pixels isn't decoded.
    private static let mostPixels = 40_000_000
    /// Longer sides are made this small, which saves memory and is more than most windows have.
    private static let longest = 4096

    private var places: [yeoul_place] = []
    /// Nil for one that can't be decoded. Its place stays empty.
    private var decoded: [UInt32: CGImage?] = [:]
    /// Another number for each row that shows something else.
    private var sums: [Int] = []

    /// Forgets which rows are drawn, but no picture.
    func again() { sums = [] }

    /// Looks where they are now, and gives the rows of the view on which that is different.
    func look(_ terminal: OpaquePointer, rows: Int) -> [Int] {
        var out: UnsafePointer<yeoul_place>?
        let count = yeoul_pictures(terminal, &out)
        places = Array(UnsafeBufferPointer(start: out, count: out == nil ? 0 : Int(count)))
        guard !places.isEmpty || !sums.isEmpty else { return [] }
        let used = Set(places.map(\.picture))
        decoded = decoded.filter { used.contains($0.key) }
        for place in places where decoded[place.picture] == nil {
            decoded[place.picture] = .some(Pictures.decode(place, of: terminal))
        }
        var now = [Int](repeating: 0, count: rows)
        for place in places {
            var hasher = Hasher()
            withUnsafeBytes(of: place) { hasher.combine(bytes: $0) }
            let sum = hasher.finalize()
            for row in Pictures.rows(of: place, in: rows) { now[row] = now[row] &* 31 &+ sum }
        }
        let before = sums
        sums = places.isEmpty ? [] : now
        return (0..<rows).filter { now[$0] != ($0 < before.count ? before[$0] : 0) }
    }

    private static func rows(of place: yeoul_place, in rows: Int) -> Range<Int> {
        let from = min(max(Int(place.row), 0), rows)
        return from..<min(max(Int(place.row) + Int(place.rows), from), rows)
    }

    /// Draws the part of them that is on a row at the origin of a flipped context, which is clipped to the row: those behind the text, or
    /// those before it.
    func draw(on row: Int, behind: Bool, cell: CGSize, in context: CGContext) {
        for place in places where (place.z < 0) == behind && row >= Int(place.row) && row < Int(place.row) + Int(place.rows) {
            guard case .some(.some(let image)) = decoded[place.picture], place.source_width > 0, place.source_height > 0 else { continue }
            let part = CGRect(
                x: (CGFloat(place.col) + CGFloat(place.x)) * cell.width, y: (CGFloat(Int(place.row) - row) + CGFloat(place.y)) * cell.height,
                width: CGFloat(place.across) * cell.width, height: CGFloat(place.down) * cell.height)
            // All of the picture, so large that the part to show is in its place, and the rest is cut off.
            let (across, down) = (part.width / CGFloat(place.source_width), part.height / CGFloat(place.source_height))
            let all = CGRect(
                x: part.minX - CGFloat(place.source_x) * across, y: part.minY - CGFloat(place.source_y) * down,
                width: CGFloat(place.width) * across, height: CGFloat(place.height) * down)
            context.saveGState()
            context.clip(to: part)
            // Pictures go up, unlike the rows.
            context.translateBy(x: 0, y: all.maxY)
            context.scaleBy(x: 1, y: -1)
            context.interpolationQuality = .medium
            context.draw(image, in: CGRect(x: all.minX, y: 0, width: all.width, height: all.height))
            context.restoreGState()
        }
    }

    private static func decode(_ place: yeoul_place, of terminal: OpaquePointer) -> CGImage? {
        var text = yeoul_text()
        let (width, height) = (Int(place.width), Int(place.height))
        guard width > 0, height > 0, width.multipliedReportingOverflow(by: height).partialValue <= mostPixels,
            yeoul_picture(terminal, place.picture, &text) != 0, text.length > 0
        else { return nil }
        // A copy, as the engine's can go.
        let data = Data(bytes: text.bytes, count: text.length)
        if place.format <= 1 {
            let size = place.format == 0 ? 3 : 4
            guard data.count >= width * height * size, let provider = CGDataProvider(data: data as CFData) else { return nil }
            return CGImage(
                width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 8 * size, bytesPerRow: width * size,
                space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGBitmapInfo(rawValue: (size == 3 ? CGImageAlphaInfo.none : .last).rawValue),
                provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent)
        }
        // It has to be of the size that the engine read, which is what the limit was for.
        guard let source = CGImageSourceCreateWithData(data as CFData, nil),
            let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
            properties[kCGImagePropertyPixelWidth] as? Int == width, properties[kCGImagePropertyPixelHeight] as? Int == height
        else { return nil }
        if max(width, height) > longest {
            let smaller: [CFString: Any] = [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceThumbnailMaxPixelSize: longest]
            return CGImageSourceCreateThumbnailAtIndex(source, 0, smaller as CFDictionary)
        }
        return CGImageSourceCreateImageAtIndex(source, 0, [kCGImageSourceShouldCacheImmediately: true] as CFDictionary)
    }
}
