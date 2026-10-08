// Rasterizes an SVG icon to a square PNG with transparency.
//
// Usage: swift tools/svgtopng.swift <input.svg> <output.png> [size]
//
// The icon assets are generated once at development time (see docs/validation.md);
// the app itself only embeds the resulting PNGs.
import AppKit

let arguments = CommandLine.arguments
guard arguments.count >= 3 else {
    FileHandle.standardError.write("usage: svgtopng <in.svg> <out.png> [size]\n".data(using: .utf8)!)
    exit(2)
}
let size = arguments.count > 3 ? (Double(arguments[3]) ?? 96) : 96
guard let image = NSImage(contentsOfFile: arguments[1]) else {
    FileHandle.standardError.write("cannot load SVG: \(arguments[1])\n".data(using: .utf8)!)
    exit(1)
}
guard let bitmap = NSBitmapImageRep(
    bitmapDataPlanes: nil,
    pixelsWide: Int(size),
    pixelsHigh: Int(size),
    bitsPerSample: 8,
    samplesPerPixel: 4,
    hasAlpha: true,
    isPlanar: false,
    colorSpaceName: .deviceRGB,
    bytesPerRow: 0,
    bitsPerPixel: 0
) else {
    FileHandle.standardError.write("cannot allocate bitmap\n".data(using: .utf8)!)
    exit(1)
}
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
NSColor.clear.set()
NSRect(x: 0, y: 0, width: size, height: size).fill()
image.draw(in: NSRect(x: 0, y: 0, width: size, height: size))
NSGraphicsContext.restoreGraphicsState()
guard let png = bitmap.representation(using: .png, properties: [:]) else {
    FileHandle.standardError.write("cannot encode PNG\n".data(using: .utf8)!)
    exit(1)
}
do {
    try png.write(to: URL(fileURLWithPath: arguments[2]))
} catch {
    FileHandle.standardError.write("cannot write \(arguments[2]): \(error)\n".data(using: .utf8)!)
    exit(1)
}
print("wrote \(arguments[2]) at \(Int(size))px")
