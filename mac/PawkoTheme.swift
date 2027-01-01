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
    static let primaryHover = NSColor(pawkoHex: 0xffa45a)
    static let primaryPressed = NSColor(pawkoHex: 0xff8a42)
    static let brand = NSColor(pawkoHex: 0xef6e2d)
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

private struct PawkoSVGPathParser {
    private let chars: [Character]
    private var index = 0
    private var current = CGPoint.zero
    private var subpathStart = CGPoint.zero
    private var lastControl: CGPoint?
    private var lastCommand: Character?

    init(_ d: String) {
        chars = Array(d)
    }

    mutating func path() -> NSBezierPath {
        let path = NSBezierPath()
        path.lineCapStyle = .round
        path.lineJoinStyle = .round
        var command: Character?
        while true {
            skipSeparators()
            guard index < chars.count else { break }
            if chars[index].isLetter {
                command = chars[index]
                index += 1
            }
            guard let cmd = command else { break }
            switch cmd {
            case "M", "m":
                guard let x = readNumber(), let y = readNumber() else { return path }
                let point = makePoint(x, y, relative: cmd == "m")
                path.move(to: point)
                current = point
                subpathStart = point
                lastControl = nil
                lastCommand = cmd
                command = cmd == "m" ? "l" : "L"
            case "L", "l":
                guard let x = readNumber(), let y = readNumber() else { return path }
                let point = makePoint(x, y, relative: cmd == "l")
                path.line(to: point)
                current = point
                lastControl = nil
                lastCommand = cmd
            case "C", "c":
                guard let x1 = readNumber(), let y1 = readNumber(),
                      let x2 = readNumber(), let y2 = readNumber(),
                      let x = readNumber(), let y = readNumber() else { return path }
                let first = makePoint(x1, y1, relative: cmd == "c")
                let second = makePoint(x2, y2, relative: cmd == "c")
                let point = makePoint(x, y, relative: cmd == "c")
                path.curve(to: point, controlPoint1: first, controlPoint2: second)
                current = point
                lastControl = second
                lastCommand = cmd
            case "Q", "q":
                guard let cx = readNumber(), let cy = readNumber(),
                      let x = readNumber(), let y = readNumber() else { return path }
                let control = makePoint(cx, cy, relative: cmd == "q")
                let point = makePoint(x, y, relative: cmd == "q")
                addQuadratic(to: point, control: control, in: path)
                lastControl = control
                lastCommand = cmd
            case "T", "t":
                guard let x = readNumber(), let y = readNumber() else { return path }
                let control: CGPoint
                if let last = lastControl, let previous = lastCommand, "QqTt".contains(previous) {
                    control = CGPoint(x: 2 * current.x - last.x, y: 2 * current.y - last.y)
                } else {
                    control = current
                }
                let point = makePoint(x, y, relative: cmd == "t")
                addQuadratic(to: point, control: control, in: path)
                lastControl = control
                lastCommand = cmd
            case "Z", "z":
                path.close()
                current = subpathStart
                lastControl = nil
                lastCommand = cmd
                command = nil
            default:
                return path
            }
        }
        return path
    }

    private mutating func skipSeparators() {
        while index < chars.count, chars[index] == " " || chars[index] == "," || chars[index] == "\n" || chars[index] == "\t" || chars[index] == "\r" {
            index += 1
        }
    }

    private mutating func readNumber() -> CGFloat? {
        skipSeparators()
        guard index < chars.count else { return nil }
        let start = index
        if chars[index] == "+" || chars[index] == "-" {
            index += 1
        }
        var sawDigit = false
        while index < chars.count, chars[index].isNumber {
            sawDigit = true
            index += 1
        }
        if index < chars.count, chars[index] == "." {
            index += 1
            while index < chars.count, chars[index].isNumber {
                sawDigit = true
                index += 1
            }
        }
        guard sawDigit else { return nil }
        return CGFloat(Double(String(chars[start..<index])) ?? 0)
    }

    private func makePoint(_ x: CGFloat, _ y: CGFloat, relative: Bool) -> CGPoint {
        relative ? CGPoint(x: current.x + x, y: current.y + y) : CGPoint(x: x, y: y)
    }

    private mutating func addQuadratic(to point: CGPoint, control: CGPoint, in path: NSBezierPath) {
        let first = CGPoint(x: current.x + 2 * (control.x - current.x) / 3,
                            y: current.y + 2 * (control.y - current.y) / 3)
        let second = CGPoint(x: point.x + 2 * (control.x - point.x) / 3,
                             y: point.y + 2 * (control.y - point.y) / 3)
        path.curve(to: point, controlPoint1: first, controlPoint2: second)
        current = point
    }
}

private enum PawkoCatArt {
    static let tail = "M262 305C308 288 268 232 314 215c22-8 29 18 12 26-14 7 6 50-28 74"
    static let tailMarks = "m294 255 23 3m-23 12 21 5"
    static let body = "M131 346C126 299 147 241 205 241 265 243 297 279 287 348"
    static let belly = "M165 343q4-68 44-64t49 64"
    static let scarfLeft = "M162 269q-36 5-58 25l14-1-3 14q38-13 53-31"
    static let scarf = "M142 245q55 28 126-4l-4 23q-39 30-113 4Z"
    static let scarfStitch = "m172 265 6 5m55-2 6-6"
    static let head = "M129 205c1-15-1-48 9-55 8-6 30 11 43 23q23-6 49 0c17-19 35-31 43-27 9 5 11 40 10 59 20 44-18 63-74 64-66 2-99-20-80-64Z"
    static let innerEars = "m140 187 1-22q2-5 21 13m86 0q17-20 20-18l4 25"
    static let forehead = "M190 174q7 17 13 0m6 0q8 21 16 1"
    static let innerWhiskers = "M124 221l16 7m-13 5 14 4m146-17-15 7m12 6-13 3"
    static let muzzle = "M142 248c8-18 34-10 48-22q17-12 30 0c18 14 36 0 50 21-19 26-100 28-128 1"
    static let nose = "M200 221q6-5 12 0l-6 6Z"
    static let mouth = "M205 226q-7 12-14 3m14-3q9 12 15 2"
    static let outerWhiskers = "m135 228-22-6m21 14-24 4m170-13 21-8m-21 16 23 4"
    static let arm = "M153 286q-5 21-23 8c-13-6-30-26-33-43-4-24 30-24 33-3l3 11"
    static let pawPad = "M98 256c-6-22 9-23 16-23 10-1 16 7 16 17-1 14-29 14-32 6"
    static let pawOutline = "M98 254c-4-22 11-22 16-22 10 0 16 8 16 17"
    static let bodyLine = "M243 289q-3 18 22 19"
    static let blush = NSColor(pawkoHex: 0xf0794b)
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
        guard let context = NSGraphicsContext.current else { return }
        let cg = context.cgContext
        let outline = NSColor(pawkoHex: 0x452a1e)
        let ink = NSColor(pawkoHex: 0x3b291e)
        cg.saveGState()
        cg.translateBy(x: 0, y: bounds.height)
        cg.scaleBy(x: bounds.width / 35, y: -bounds.height / 35)

        let background = NSBezierPath(roundedRect: NSRect(x: 0, y: 0, width: 35, height: 35), xRadius: 13, yRadius: 13)
        NSColor(pawkoHex: 0xffdda5).setFill()
        background.fill()
        background.addClip()

        let scale: CGFloat = 35 / 206
        cg.translateBy(x: 0, y: (35 - 165 * scale) / 2)
        cg.scaleBy(x: scale, y: scale)
        cg.translateBy(x: -112, y: -151)
        cg.translateBy(x: 13, y: 20)

        func makePath(_ d: String) -> NSBezierPath {
            var parser = PawkoSVGPathParser(d)
            return parser.path()
        }
        func fill(_ d: String, _ color: NSColor) {
            color.setFill()
            makePath(d).fill()
        }
        func stroke(_ d: String, _ color: NSColor, _ width: CGFloat) {
            let path = makePath(d)
            path.lineWidth = width
            color.setStroke()
            path.stroke()
        }
        func paint(_ d: String, _ color: NSColor, _ width: CGFloat = 3.4) {
            let path = makePath(d)
            path.lineWidth = width
            color.setFill()
            path.fill()
            outline.setStroke()
            path.stroke()
        }

        paint(PawkoCatArt.tail, NSColor(pawkoHex: 0xf38a37))
        stroke(PawkoCatArt.tailMarks, NSColor(pawkoHex: 0xb34c23), 6)
        paint(PawkoCatArt.body, NSColor(pawkoHex: 0xf99238))
        fill(PawkoCatArt.belly, NSColor(pawkoHex: 0xffeccc))
        paint(PawkoCatArt.scarfLeft, NSColor(pawkoHex: 0x5a8bb9))
        paint(PawkoCatArt.scarf, NSColor(pawkoHex: 0x538ac0))
        stroke(PawkoCatArt.scarfStitch, NSColor(pawkoHex: 0xf6e8c9), 4)

        cg.saveGState()
        cg.translateBy(x: 206, y: 217)
        cg.rotate(by: -6 * CGFloat.pi / 180)
        cg.translateBy(x: -206, y: -217)
        paint(PawkoCatArt.head, NSColor(pawkoHex: 0xff9a41))
        paint(PawkoCatArt.innerEars, NSColor(pawkoHex: 0xffba88), 2.3)
        fill(PawkoCatArt.forehead, NSColor(pawkoHex: 0xcb5e2c))
        stroke(PawkoCatArt.innerWhiskers, NSColor(pawkoHex: 0xb85625), 4.5)
        fill(PawkoCatArt.muzzle, NSColor(pawkoHex: 0xfff1cd))
        ink.setFill()
        NSBezierPath(ovalIn: NSRect(x: 168 - 5.2, y: 216 - 7.8, width: 10.4, height: 15.6)).fill()
        NSBezierPath(ovalIn: NSRect(x: 243 - 5.2, y: 216 - 7.8, width: 10.4, height: 15.6)).fill()
        fill(PawkoCatArt.nose, ink)
        stroke(PawkoCatArt.mouth, outline, 2.5)
        PawkoCatArt.blush.setFill()
        NSBezierPath(ovalIn: NSRect(x: 158 - 10.5, y: 231 - 5.5, width: 21, height: 11)).fill()
        NSBezierPath(ovalIn: NSRect(x: 251 - 10.5, y: 231 - 5.5, width: 21, height: 11)).fill()
        stroke(PawkoCatArt.outerWhiskers, outline, 2.3)
        cg.restoreGState()

        paint(PawkoCatArt.arm, NSColor(pawkoHex: 0xff9942))
        fill(PawkoCatArt.pawPad, NSColor(pawkoHex: 0xffe9c2))
        stroke(PawkoCatArt.pawOutline, outline, 3.4)
        NSColor(pawkoHex: 0xe77d54).setFill()
        NSBezierPath(ovalIn: NSRect(x: 107 - 2.5, y: 244 - 2.5, width: 5, height: 5)).fill()
        NSBezierPath(ovalIn: NSRect(x: 114 - 2.7, y: 241 - 2.7, width: 5.4, height: 5.4)).fill()
        NSBezierPath(ovalIn: NSRect(x: 121 - 2.5, y: 244 - 2.5, width: 5, height: 5)).fill()
        NSBezierPath(ovalIn: NSRect(x: 115 - 6, y: 251 - 5, width: 12, height: 10)).fill()
        stroke(PawkoCatArt.bodyLine, outline, 3.4)
        cg.restoreGState()
    }
}

final class PawkoUserAvatarView: NSView {
    init(size: CGFloat = 26) {
        super.init(frame: .zero)
        translatesAutoresizingMaskIntoConstraints = false
        wantsLayer = true
        layer?.backgroundColor = PawkoTheme.hover.cgColor
        layer?.borderWidth = 1
        layer?.borderColor = PawkoTheme.line.cgColor
        layer?.cornerRadius = size / 2
        layer?.masksToBounds = true
        let icon = PawkoIconView(symbol: "person.fill", size: size * 0.52, tint: PawkoTheme.sub)
        addSubview(icon)
        NSLayoutConstraint.activate([
            widthAnchor.constraint(equalToConstant: size),
            heightAnchor.constraint(equalToConstant: size),
            icon.centerXAnchor.constraint(equalTo: centerXAnchor),
            icon.centerYAnchor.constraint(equalTo: centerYAnchor)
        ])
        setAccessibilityLabel("用户头像占位")
    }

    required init?(coder: NSCoder) { nil }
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
    var ignoresAlignmentInsets = false
    override var alignmentRectInsets: NSEdgeInsets {
        ignoresAlignmentInsets ? NSEdgeInsets() : super.alignmentRectInsets
    }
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
            background = pressed ? PawkoTheme.primaryPressed : (hovering ? PawkoTheme.primaryHover : PawkoTheme.accent)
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
