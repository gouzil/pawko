import AppKit

// Test marker classification runs only after the OS selection and source identity checks.
struct WindowColors {
    let count: Int
    private(set) var blue = 0
    private(set) var neighbor = 0
    var valid: Bool { blue > count / 2 && neighbor == 0 }

    init?(_ image: CGImage) {
        count = image.width * image.height
        let pixels = NSBitmapImageRep(cgImage:image)
        for y in 0..<image.height {
            for x in 0..<image.width {
                guard let c = pixels.colorAt(x:x,y:y)?.usingColorSpace(.sRGB) else { return nil }
                let r = c.redComponent, g = c.greenComponent, b = c.blueComponent
                // Window tint can lift red above 0.30 while blue still dominates both channels.
                if b > 0.75 && b > 2 * max(r,g) { blue += 1 }
                if min(r,b) > 0.65 && min(r,b) > 2 * g { neighbor += 1 }
            }
        }
    }
}
