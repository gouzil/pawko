import AppKit

extension NSColor {
    convenience init(pawkoHex hex: UInt32, alpha: CGFloat = 1) {
        self.init(
            srgbRed: CGFloat((hex >> 16) & 0xff) / 255,
            green: CGFloat((hex >> 8) & 0xff) / 255,
            blue: CGFloat(hex & 0xff) / 255,
            alpha: alpha
        )
    }
}

enum PawkoTheme {
    static let paper = NSColor(pawkoHex: 0x202021)
    static let main = NSColor(pawkoHex: 0x242426)
    static let side = NSColor(pawkoHex: 0x19191b, alpha: 0xd9 / 255)
    static let panel = NSColor(pawkoHex: 0x1e1e20)
    static let ink = NSColor(pawkoHex: 0xf4f3f1)
    static let sub = NSColor(pawkoHex: 0xaaa9a8)
    static let line = NSColor(pawkoHex: 0xffffff, alpha: 0x14 / 255)
    static let sel = NSColor(pawkoHex: 0xff9949, alpha: 0x1f / 255)
    static let soft = NSColor(pawkoHex: 0xffffff, alpha: 0x0c / 255)
    static let hover = NSColor(pawkoHex: 0xffffff, alpha: 0x12 / 255)
    static let hot = NSColor(pawkoHex: 0xffae72)
    static let accent = NSColor(pawkoHex: 0xff9b55)
    static let key = NSColor(pawkoHex: 0x2b180b)
    static let green = NSColor(pawkoHex: 0x60d5a0)
    static let danger = NSColor(pawkoHex: 0xff837e)

    static let brandFont = NSFont.systemFont(ofSize: 19, weight: .bold)
    static let headingFont = NSFont.systemFont(ofSize: 15, weight: .semibold)
    static let navFont = NSFont.systemFont(ofSize: 13, weight: .medium)
    static let taskFont = NSFont.systemFont(ofSize: 13, weight: .semibold)
    static let photoFont = NSFont.systemFont(ofSize: 20, weight: .semibold)
    static let bodyFont = NSFont.systemFont(ofSize: 13, weight: .regular)
    static let buttonFont = NSFont.systemFont(ofSize: 12.5, weight: .medium)
    static let rowHeight: CGFloat = 53
    static let coverRadius: CGFloat = 11
    static let panelRadius: CGFloat = 15
}

func pawkoSymbol(_ name: String, size: CGFloat = 16, weight: NSFont.Weight = .regular) -> NSImage? {
    let configuration = NSImage.SymbolConfiguration(pointSize: size, weight: weight)
    let image = NSImage(systemSymbolName: name, accessibilityDescription: nil)?.withSymbolConfiguration(configuration)
    image?.isTemplate = true
    return image
}

class PawkoRoundedView: NSView {
    init(background: NSColor = .clear, radius: CGFloat = 0, border: NSColor? = nil) {
        super.init(frame: .zero)
        wantsLayer = true
        layer?.backgroundColor = background.cgColor
        layer?.cornerRadius = radius
        layer?.borderWidth = border == nil ? 0 : 1
        layer?.borderColor = border?.cgColor
        translatesAutoresizingMaskIntoConstraints = false
    }

    required init?(coder: NSCoder) { nil }
}

final class PawkoFlippedView: NSView {
    override var isFlipped: Bool { true }
}

final class PawkoIconView: NSView {
    let imageView = NSImageView()
    var tint: NSColor = PawkoTheme.sub { didSet { imageView.contentTintColor = tint } }

    init(symbol: String, size: CGFloat = 16, tint: NSColor = PawkoTheme.sub, weight: NSFont.Weight = .regular) {
        super.init(frame: .zero)
        translatesAutoresizingMaskIntoConstraints = false
        imageView.image = pawkoSymbol(symbol, size: size, weight: weight)
        imageView.imageScaling = .scaleProportionallyDown
        imageView.contentTintColor = tint
        imageView.translatesAutoresizingMaskIntoConstraints = false
        addSubview(imageView)
        NSLayoutConstraint.activate([
            widthAnchor.constraint(equalToConstant: size + 2),
            heightAnchor.constraint(equalToConstant: size + 2),
            imageView.centerXAnchor.constraint(equalTo: centerXAnchor),
            imageView.centerYAnchor.constraint(equalTo: centerYAnchor),
            imageView.widthAnchor.constraint(equalToConstant: size),
            imageView.heightAnchor.constraint(equalToConstant: size)
        ])
    }

    required init?(coder: NSCoder) { nil }
}

final class PawkoCatAvatarView: NSView {
    init(size: CGFloat = 30) {
        super.init(frame: .zero)
        translatesAutoresizingMaskIntoConstraints = false
        widthAnchor.constraint(equalToConstant: size).isActive = true
        heightAnchor.constraint(equalToConstant: size).isActive = true
        setAccessibilityLabel("Pawko")
    }

    required init?(coder: NSCoder) { nil }

    override func draw(_ dirtyRect: NSRect) {
        let rect = bounds.insetBy(dx: 0.5, dy: 0.5)
        let background = NSBezierPath(roundedRect: rect, xRadius: rect.width * 0.28, yRadius: rect.width * 0.28)
        NSGraphicsContext.saveGraphicsState()
        background.addClip()
        if let gradient = NSGradient(starting: PawkoTheme.hot, ending: PawkoTheme.accent) {
            gradient.draw(in: background, angle: -55)
        } else {
            PawkoTheme.hot.setFill()
            background.fill()
        }

        let earLeft = NSBezierPath()
        earLeft.move(to: NSPoint(x: rect.minX + rect.width * 0.18, y: rect.maxY - rect.height * 0.30))
        earLeft.line(to: NSPoint(x: rect.minX + rect.width * 0.28, y: rect.maxY - rect.height * 0.04))
        earLeft.line(to: NSPoint(x: rect.minX + rect.width * 0.43, y: rect.maxY - rect.height * 0.25))
        earLeft.close()
        let earRight = NSBezierPath()
        earRight.move(to: NSPoint(x: rect.maxX - rect.width * 0.18, y: rect.maxY - rect.height * 0.30))
        earRight.line(to: NSPoint(x: rect.maxX - rect.width * 0.28, y: rect.maxY - rect.height * 0.04))
        earRight.line(to: NSPoint(x: rect.maxX - rect.width * 0.43, y: rect.maxY - rect.height * 0.25))
        earRight.close()
        PawkoTheme.accent.setFill()
        earLeft.fill()
        earRight.fill()

        let innerEarLeft = NSBezierPath()
        innerEarLeft.move(to: NSPoint(x: rect.minX + rect.width * 0.24, y: rect.maxY - rect.height * 0.24))
        innerEarLeft.line(to: NSPoint(x: rect.minX + rect.width * 0.28, y: rect.maxY - rect.height * 0.11))
        innerEarLeft.line(to: NSPoint(x: rect.minX + rect.width * 0.36, y: rect.maxY - rect.height * 0.23))
        innerEarLeft.close()
        let innerEarRight = NSBezierPath()
        innerEarRight.move(to: NSPoint(x: rect.maxX - rect.width * 0.24, y: rect.maxY - rect.height * 0.24))
        innerEarRight.line(to: NSPoint(x: rect.maxX - rect.width * 0.28, y: rect.maxY - rect.height * 0.11))
        innerEarRight.line(to: NSPoint(x: rect.maxX - rect.width * 0.36, y: rect.maxY - rect.height * 0.23))
        innerEarRight.close()
        let innerEarColor = PawkoTheme.ink.blended(withFraction: 0.55, of: PawkoTheme.hot) ?? PawkoTheme.hot
        innerEarColor.setFill()
        innerEarLeft.fill()
        innerEarRight.fill()

        let faceRect = NSRect(x: rect.minX + rect.width * 0.19, y: rect.minY + rect.height * 0.14,
                              width: rect.width * 0.62, height: rect.height * 0.58)
        let face = NSBezierPath(ovalIn: faceRect)
        let faceColor = PawkoTheme.ink.blended(withFraction: 0.14, of: PawkoTheme.hot) ?? PawkoTheme.ink
        faceColor.setFill()
        face.fill()

        let eyeColor = PawkoTheme.key
        eyeColor.setFill()
        let eyeLeft = NSRect(x: faceRect.minX + faceRect.width * 0.23, y: faceRect.midY + faceRect.height * 0.04,
                             width: max(2, rect.width * 0.075), height: max(2.5, rect.height * 0.11))
        let eyeRight = NSRect(x: faceRect.maxX - faceRect.width * 0.30, y: faceRect.midY + faceRect.height * 0.04,
                              width: max(2, rect.width * 0.075), height: max(2.5, rect.height * 0.11))
        NSBezierPath(ovalIn: eyeLeft).fill()
        NSBezierPath(ovalIn: eyeRight).fill()
        NSColor.white.withAlphaComponent(0.85).setFill()
        NSBezierPath(ovalIn: NSRect(x: eyeLeft.minX + eyeLeft.width * 0.25, y: eyeLeft.minY + eyeLeft.height * 0.58,
                                    width: max(0.7, eyeLeft.width * 0.28), height: max(0.7, eyeLeft.height * 0.28))).fill()
        NSBezierPath(ovalIn: NSRect(x: eyeRight.minX + eyeRight.width * 0.25, y: eyeRight.minY + eyeRight.height * 0.58,
                                    width: max(0.7, eyeRight.width * 0.28), height: max(0.7, eyeRight.height * 0.28))).fill()

        let nose = NSBezierPath()
        nose.move(to: NSPoint(x: rect.midX - rect.width * 0.055, y: faceRect.midY - faceRect.height * 0.02))
        nose.line(to: NSPoint(x: rect.midX + rect.width * 0.055, y: faceRect.midY - faceRect.height * 0.02))
        nose.line(to: NSPoint(x: rect.midX, y: faceRect.midY - faceRect.height * 0.12))
        nose.close()
        PawkoTheme.danger.setFill()
        nose.fill()

        let whiskerColor = PawkoTheme.key.withAlphaComponent(0.72)
        let whisker = NSBezierPath()
        let leftBase = faceRect.minX + faceRect.width * 0.04
        let rightBase = faceRect.maxX - faceRect.width * 0.04
        let whiskerY = faceRect.midY - faceRect.height * 0.02
        for (index, offset) in [CGFloat(0.11), 0.02, -0.07].enumerated() {
            let outerY = whiskerY + offset
            let innerY = outerY + (index == 1 ? 0 : (index == 0 ? 0.05 : -0.04)) * faceRect.height
            whisker.move(to: NSPoint(x: leftBase, y: innerY))
            whisker.line(to: NSPoint(x: rect.minX + rect.width * 0.055, y: outerY))
            whisker.move(to: NSPoint(x: rightBase, y: innerY))
            whisker.line(to: NSPoint(x: rect.maxX - rect.width * 0.055, y: outerY))
        }
        whisker.lineWidth = max(0.8, rect.width * 0.025)
        whisker.lineCapStyle = .round
        whiskerColor.setStroke()
        whisker.stroke()

        let mouth = NSBezierPath()
        let mouthCenter = NSPoint(x: faceRect.midX, y: faceRect.midY - faceRect.height * 0.12)
        let leftCorner = NSPoint(x: faceRect.midX - faceRect.width * 0.16, y: faceRect.midY - faceRect.height * 0.05)
        let rightCorner = NSPoint(x: faceRect.midX + faceRect.width * 0.16, y: faceRect.midY - faceRect.height * 0.05)
        mouth.move(to: mouthCenter)
        mouth.curve(to: leftCorner,
                    controlPoint1: NSPoint(x: mouthCenter.x - faceRect.width * 0.04, y: mouthCenter.y - faceRect.height * 0.07),
                    controlPoint2: NSPoint(x: leftCorner.x + faceRect.width * 0.04, y: leftCorner.y - faceRect.height * 0.06))
        mouth.move(to: mouthCenter)
        mouth.curve(to: rightCorner,
                    controlPoint1: NSPoint(x: mouthCenter.x + faceRect.width * 0.04, y: mouthCenter.y - faceRect.height * 0.07),
                    controlPoint2: NSPoint(x: rightCorner.x - faceRect.width * 0.04, y: rightCorner.y - faceRect.height * 0.06))
        mouth.lineWidth = max(1.0, rect.width * 0.045)
        mouth.lineCapStyle = .round
        eyeColor.setStroke()
        mouth.stroke()
        NSGraphicsContext.restoreGraphicsState()
    }
}

final class PawkoWaveformView: NSView {
    var active = false { didSet { needsDisplay = true } }
    private let heights: [CGFloat] = [4, 9, 14, 7, 12, 8, 5]

    init() {
        super.init(frame: .zero)
        translatesAutoresizingMaskIntoConstraints = false
        widthAnchor.constraint(equalToConstant: 20).isActive = true
        heightAnchor.constraint(equalToConstant: 16).isActive = true
    }

    required init?(coder: NSCoder) { nil }

    override func draw(_ dirtyRect: NSRect) {
        let barWidth: CGFloat = 2
        let spacing = (bounds.width - barWidth) / CGFloat(max(1, heights.count - 1))
        (active ? PawkoTheme.accent : PawkoTheme.sub).setFill()
        for (index, height) in heights.enumerated() {
            let scaled = active ? height : 4
            let rect = NSRect(x: CGFloat(index) * spacing, y: (bounds.height - scaled) / 2,
                              width: barWidth, height: scaled)
            NSBezierPath(roundedRect: rect, xRadius: 1, yRadius: 1).fill()
        }
    }
}

enum PawkoButtonStyle {
    case plain
    case soft
    case primary
    case selected
    case danger
}

final class PawkoButton: NSButton {
    var style: PawkoButtonStyle {
        didSet { refresh() }
    }
    var tintOverride: NSColor? {
        didSet { refresh() }
    }
    var horizontalPadding: CGFloat = 10
    private var hovering = false
    private var pressed = false
    private var tracking: NSTrackingArea?

    init(title: String = "", image: NSImage? = nil, style: PawkoButtonStyle = .plain,
         target: AnyObject? = nil, action: Selector? = nil) {
        self.style = style
        super.init(frame: .zero)
        self.title = title
        self.image = image
        self.target = target
        self.action = action
        isBordered = false
        bezelStyle = .regularSquare
        setButtonType(.momentaryChange)
        imagePosition = image == nil ? .noImage : .imageLeading
        imageHugsTitle = true
        imageScaling = .scaleProportionallyDown
        font = PawkoTheme.buttonFont
        wantsLayer = true
        layer?.cornerRadius = 8
        translatesAutoresizingMaskIntoConstraints = false
        refresh()
    }

    required init?(coder: NSCoder) { nil }

    override var intrinsicContentSize: NSSize {
        let size = super.intrinsicContentSize
        return NSSize(width: size.width + horizontalPadding * 2, height: max(29, size.height))
    }

    func refresh() {
        let textColor: NSColor
        let background: NSColor?
        switch style {
        case .plain:
            textColor = pressed ? PawkoTheme.hot : (hovering ? PawkoTheme.ink : PawkoTheme.sub)
            background = pressed ? PawkoTheme.sel : (hovering ? PawkoTheme.hover : nil)
        case .soft:
            textColor = pressed ? PawkoTheme.hot : PawkoTheme.ink
            background = pressed ? PawkoTheme.sel : (hovering ? PawkoTheme.hover : PawkoTheme.soft)
        case .primary:
            textColor = PawkoTheme.key
            background = pressed ? NSColor(pawkoHex: 0xff8a42) : (hovering ? NSColor(pawkoHex: 0xffad67) : PawkoTheme.accent)
        case .selected:
            textColor = PawkoTheme.hot
            background = pressed ? PawkoTheme.hover : PawkoTheme.sel
        case .danger:
            textColor = PawkoTheme.danger
            background = pressed ? PawkoTheme.sel : (hovering ? PawkoTheme.hover : nil)
        }
        contentTintColor = tintOverride ?? textColor
        layer?.backgroundColor = background?.cgColor
        attributedTitle = NSAttributedString(
            string: title,
            attributes: [.font: font ?? PawkoTheme.buttonFont, .foregroundColor: tintOverride ?? textColor]
        )
        alphaValue = isEnabled ? 1 : 0.42
    }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let tracking { removeTrackingArea(tracking) }
        let area = NSTrackingArea(rect: .zero, options: [.inVisibleRect, .activeInKeyWindow, .mouseEnteredAndExited],
                                  owner: self, userInfo: nil)
        addTrackingArea(area)
        tracking = area
    }

    override func mouseEntered(with event: NSEvent) {
        hovering = true
        refresh()
    }

    override func mouseExited(with event: NSEvent) {
        hovering = false
        refresh()
    }

    override func highlight(_ flag: Bool) {
        pressed = flag
        super.highlight(flag)
        refresh()
    }

    #if PAWKO_TESTING
    func setHoveringForTesting(_ value: Bool) {
        hovering = value
        refresh()
    }
    #endif
}
