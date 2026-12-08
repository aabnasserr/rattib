import AppKit

// Renders the app icon (1024px) and the macOS menu-bar template icon from the Rattib brand mark.
// usage: swift scripts/make_icons.swift <out-dir>
let outDir = URL(fileURLWithPath: CommandLine.arguments[1])

func png(_ px: Int, _ draw: (CGFloat) -> Void) -> Data {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: px, pixelsHigh: px, bitsPerSample: 8,
                               samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                               bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    draw(CGFloat(px))
    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])!
}

func rgb(_ hex: UInt32, _ a: CGFloat = 1) -> NSColor {
    NSColor(srgbRed: CGFloat((hex >> 16) & 0xFF) / 255, green: CGFloat((hex >> 8) & 0xFF) / 255,
            blue: CGFloat(hex & 0xFF) / 255, alpha: a)
}

/// The brand mark: a rounded rectangle with three lines (24-unit grid, y flipped for AppKit).
func drawMark(in box: NSRect, color: NSColor, stroke: CGFloat) {
    let u = box.width / 24
    func p(_ x: CGFloat, _ y: CGFloat) -> NSPoint { NSPoint(x: box.minX + x * u, y: box.maxY - y * u) }
    color.setStroke()
    let frame = NSBezierPath(roundedRect: NSRect(x: box.minX + 3 * u, y: box.maxY - 20 * u, width: 18 * u, height: 16 * u),
                             xRadius: 4 * u, yRadius: 4 * u)
    frame.lineWidth = stroke * u
    frame.stroke()
    for (x1, y, x2) in [(7.0, 9.0, 13.0), (7.0, 13.0, 17.0), (7.0, 17.0, 15.0)] {
        let line = NSBezierPath()
        line.move(to: p(x1, y))
        line.line(to: p(x2, y))
        line.lineWidth = stroke * u
        line.lineCapStyle = .round
        line.stroke()
    }
}

let icon = png(1024) { s in
    let tile = NSRect(x: s * 0.09, y: s * 0.09, width: s * 0.82, height: s * 0.82)
    let shape = NSBezierPath(roundedRect: tile, xRadius: s * 0.19, yRadius: s * 0.19)
    rgb(0x151124).setFill()
    shape.fill()
    NSGraphicsContext.current?.saveGraphicsState()
    shape.addClip()
    // Same warm glow as the hero card: radial-gradient(circle at 12% 110%, rgba(228,167,83,.18), transparent 55%)
    NSGradient(colors: [rgb(0xE4A753, 0.30), rgb(0xE4A753, 0)])!
        .draw(fromCenter: NSPoint(x: tile.minX + tile.width * 0.12, y: tile.minY - tile.height * 0.10), radius: 0,
              toCenter: NSPoint(x: tile.minX + tile.width * 0.12, y: tile.minY - tile.height * 0.10), radius: tile.width * 0.95,
              options: [])
    NSGraphicsContext.current?.restoreGraphicsState()
    drawMark(in: tile.insetBy(dx: s * 0.13, dy: s * 0.13), color: .white, stroke: 1.75)
}
try icon.write(to: outDir.appendingPathComponent("app-icon.png"))

// Menu-bar icon: black on transparent, used as a template image so macOS tints it.
let tray = png(44) { s in drawMark(in: NSRect(x: 0, y: 0, width: s, height: s), color: .black, stroke: 2.1) }
try tray.write(to: outDir.appendingPathComponent("tray.png"))
