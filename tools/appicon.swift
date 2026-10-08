// Renders the MacCare app icon into an .iconset directory.
//
// Usage: swift tools/appicon.swift <brand.svg> <out.iconset>
//
// Development-time only: the app never reads these files at runtime. The icon
// reuses the same vector source the UI embeds, so the Dock tile and the sidebar
// mark cannot drift apart.
import AppKit

let arguments = CommandLine.arguments
guard arguments.count >= 3 else {
    FileHandle.standardError.write("usage: appicon <brand.svg> <out.iconset>\n".data(using: .utf8)!)
    exit(2)
}
let source = arguments[1]
let iconset = URL(fileURLWithPath: arguments[2], isDirectory: true)
guard let glyph = NSImage(contentsOfFile: source) else {
    FileHandle.standardError.write("cannot load SVG: \(source)\n".data(using: .utf8)!)
    exit(1)
}

// macOS icon grid: the artwork floats on a rounded plate inset from the canvas,
// and the glyph occupies the middle of the plate.
let insetRatio: CGFloat = 0.09
let cornerRatio: CGFloat = 0.2237
let glyphRatio: CGFloat = 0.62

func render(size: Int) -> Data? {
    let side = CGFloat(size)
    guard
        let bitmap = NSBitmapImageRep(
            bitmapDataPlanes: nil,
            pixelsWide: size,
            pixelsHigh: size,
            bitsPerSample: 8,
            samplesPerPixel: 4,
            hasAlpha: true,
            isPlanar: false,
            colorSpaceName: .deviceRGB,
            bytesPerRow: 0,
            bitsPerPixel: 0
        )
    else { return nil }
    NSGraphicsContext.saveGraphicsState()
    defer { NSGraphicsContext.restoreGraphicsState() }
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    NSColor.clear.set()
    NSRect(x: 0, y: 0, width: side, height: side).fill()

    let margin = side * insetRatio
    let plate = NSRect(x: margin, y: margin, width: side - 2 * margin, height: side - 2 * margin)
    let corner = plate.width * cornerRatio
    let platePath = NSBezierPath(roundedRect: plate, xRadius: corner, yRadius: corner)
    // A vertical accent gradient keeps the tile from reading as flat paint.
    let gradient = NSGradient(
        starting: NSColor(srgbRed: 0.22, green: 0.45, blue: 0.82, alpha: 1),
        ending: NSColor(srgbRed: 24 / 255, green: 91 / 255, blue: 178 / 255, alpha: 1))
    gradient?.draw(in: platePath, angle: 270)

    let glyphSide = plate.width * glyphRatio
    let box = NSRect(
        x: plate.midX - glyphSide / 2,
        y: plate.midY - glyphSide / 2,
        width: glyphSide,
        height: glyphSide)
    glyph.draw(in: box, from: .zero, operation: .sourceOver, fraction: 1)
    return bitmap.representation(using: .png, properties: [:])
}

// The exact set of names `iconutil` expects for a valid .icns.
let variants: [(String, Int)] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
    ("icon_512x512@2x.png", 1024),
]
for (name, size) in variants {
    guard let png = render(size: size) else {
        FileHandle.standardError.write("cannot render \(size)px icon\n".data(using: .utf8)!)
        exit(1)
    }
    do {
        try png.write(to: iconset.appendingPathComponent(name))
    } catch {
        FileHandle.standardError.write("cannot write \(name): \(error)\n".data(using: .utf8)!)
        exit(1)
    }
}
print("wrote \(variants.count) images to \(iconset.path)")
