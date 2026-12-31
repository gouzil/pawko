import AppKit

enum PawkoVoiceMode: String {
    case off
    case listening
    case speaking
    case muted
}

struct PawkoVoiceState {
    var mode: PawkoVoiceMode = .listening
    var elapsed = "01:23"
    var waiting = 2
    var controlsEnabled = true
}

private func pawkoLabel(_ text: String, font: NSFont, color: NSColor) -> NSTextField {
    let label = NSTextField(labelWithString: text)
    label.font = font
    label.textColor = color
    label.lineBreakMode = .byTruncatingTail
    label.translatesAutoresizingMaskIntoConstraints = false
    return label
}

private func pawkoIconButton(_ symbol: String, target: AnyObject?, action: Selector?,
                             tint: NSColor = PawkoTheme.sub, size: CGFloat = 29) -> PawkoButton {
    let button = PawkoButton(image: pawkoSymbol(symbol, size: 15), style: .plain, target: target, action: action)
    button.horizontalPadding = 6
    button.tintOverride = tint
    button.widthAnchor.constraint(equalToConstant: size).isActive = true
    button.heightAnchor.constraint(equalToConstant: size).isActive = true
    return button
}

final class PawkoVoiceBar: NSView {
    var onOpenChat: (() -> Void)?
    var onInterrupt: (() -> Void)?
    var onMute: (() -> Void)?
    var onEnd: (() -> Void)?
    var onEnable: (() -> Void)?

    private let statusArea = PawkoRoundedView(background: PawkoTheme.soft, radius: 9)
    private let waveform = PawkoWaveformView()
    private let statusLabel = pawkoLabel("正在听", font: .systemFont(ofSize: 12, weight: .medium), color: PawkoTheme.ink)
    private let timerLabel = pawkoLabel("01:23", font: .systemFont(ofSize: 11, weight: .regular), color: PawkoTheme.sub)
    private let divider = NSView()
    private let interrupt = PawkoButton(title: "打断", style: .plain)
    private let mute = pawkoIconButton("mic.slash", target: nil, action: nil)
    private let end = pawkoIconButton("stop.fill", target: nil, action: nil, tint: PawkoTheme.danger)
    private let enable = PawkoButton(title: "开启语音", image: pawkoSymbol("mic", size: 14), style: .soft)
    private(set) var currentState = PawkoVoiceState()

    init() {
        super.init(frame: .zero)
        translatesAutoresizingMaskIntoConstraints = false

        statusArea.translatesAutoresizingMaskIntoConstraints = false
        statusArea.widthAnchor.constraint(equalToConstant: 132).isActive = true
        statusArea.heightAnchor.constraint(equalToConstant: 33).isActive = true
        waveform.translatesAutoresizingMaskIntoConstraints = false
        let statusStack = NSStackView(views: [waveform, statusLabel, timerLabel])
        statusStack.orientation = .horizontal
        statusStack.alignment = .centerY
        statusStack.spacing = 6
        statusStack.edgeInsets = NSEdgeInsets(top: 0, left: 7, bottom: 0, right: 7)
        statusStack.translatesAutoresizingMaskIntoConstraints = false
        statusArea.addSubview(statusStack)
        NSLayoutConstraint.activate([
            statusStack.leadingAnchor.constraint(equalTo: statusArea.leadingAnchor),
            statusStack.trailingAnchor.constraint(equalTo: statusArea.trailingAnchor),
            statusStack.topAnchor.constraint(equalTo: statusArea.topAnchor),
            statusStack.bottomAnchor.constraint(equalTo: statusArea.bottomAnchor)
        ])
        let statusButton = NSButton(title: "", target: self, action: #selector(openChat))
        statusButton.isBordered = false
        statusButton.isTransparent = true
        statusButton.translatesAutoresizingMaskIntoConstraints = false
        statusArea.addSubview(statusButton)
        NSLayoutConstraint.activate([
            statusButton.leadingAnchor.constraint(equalTo: statusArea.leadingAnchor),
            statusButton.trailingAnchor.constraint(equalTo: statusArea.trailingAnchor),
            statusButton.topAnchor.constraint(equalTo: statusArea.topAnchor),
            statusButton.bottomAnchor.constraint(equalTo: statusArea.bottomAnchor)
        ])

        divider.wantsLayer = true
        divider.layer?.backgroundColor = PawkoTheme.line.cgColor
        divider.translatesAutoresizingMaskIntoConstraints = false
        divider.widthAnchor.constraint(equalToConstant: 1).isActive = true
        divider.heightAnchor.constraint(equalToConstant: 18).isActive = true

        interrupt.target = self
        interrupt.action = #selector(interruptVoice)
        interrupt.setAccessibilityLabel("打断播报")
        interrupt.horizontalPadding = 7
        interrupt.heightAnchor.constraint(equalToConstant: 29).isActive = true
        mute.target = self
        mute.action = #selector(toggleMute)
        mute.setAccessibilityLabel("静音语音")
        end.target = self
        end.action = #selector(endVoice)
        end.setAccessibilityLabel("结束语音")
        enable.target = self
        enable.action = #selector(enableVoice)
        enable.setAccessibilityLabel("开启语音")
        enable.horizontalPadding = 10
        enable.heightAnchor.constraint(equalToConstant: 29).isActive = true

        let spacer = NSView()
        spacer.setContentHuggingPriority(.defaultLow, for: .horizontal)
        let stack = NSStackView(views: [statusArea, divider, spacer, interrupt, mute, end, enable])
        stack.orientation = .horizontal
        stack.alignment = .centerY
        stack.spacing = 6
        stack.translatesAutoresizingMaskIntoConstraints = false
        addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: trailingAnchor),
            stack.topAnchor.constraint(equalTo: topAnchor),
            stack.bottomAnchor.constraint(equalTo: bottomAnchor)
        ])
        apply(currentState)
    }

    required init?(coder: NSCoder) { nil }

    func apply(_ value: PawkoVoiceState) {
        currentState = value
        let active = value.mode != .off
        statusArea.isHidden = !active
        divider.isHidden = !active
        interrupt.isHidden = !(value.mode == .speaking)
        mute.isHidden = !active
        end.isHidden = !active
        enable.isHidden = active
        waveform.active = value.mode == .listening || value.mode == .speaking
        statusLabel.stringValue = value.mode == .muted ? "已静音" : (value.mode == .speaking ? "播报中" : "正在听")
        timerLabel.stringValue = value.elapsed
        mute.image = pawkoSymbol(value.mode == .muted ? "mic" : "mic.slash", size: 15)
        mute.refresh()
        mute.tintOverride = value.mode == .muted ? PawkoTheme.hot : PawkoTheme.sub
        mute.setAccessibilityLabel(value.mode == .muted ? "继续语音" : "静音语音")
        interrupt.isEnabled = value.controlsEnabled
        mute.isEnabled = value.controlsEnabled
        end.isEnabled = value.controlsEnabled
        enable.isEnabled = value.controlsEnabled
    }

    @objc private func openChat() { onOpenChat?() }
    @objc private func interruptVoice() { onInterrupt?() }
    @objc private func toggleMute() { onMute?() }
    @objc private func endVoice() { onEnd?() }
    @objc private func enableVoice() { onEnable?() }
}

final class PawkoNavRow: NSView {
    private let icon = PawkoIconView(symbol: "house", size: 16)
    private let label: NSTextField
    private let badge = NSTextField(labelWithString: "")
    private let badgeBackground = PawkoRoundedView(background: PawkoTheme.soft, radius: 6)
    let button = NSButton(title: "", target: nil, action: nil)
    let page: Int

    init(symbol: String, title: String, page: Int, target: AnyObject? = nil, action: Selector? = nil) {
        self.page = page
        self.label = pawkoLabel(title, font: PawkoTheme.navFont, color: PawkoTheme.sub)
        super.init(frame: .zero)
        translatesAutoresizingMaskIntoConstraints = false
        wantsLayer = true
        layer?.cornerRadius = 8
        heightAnchor.constraint(equalToConstant: 36).isActive = true

        icon.tint = PawkoTheme.sub
        icon.imageView.image = pawkoSymbol(symbol, size: 16)
        addSubview(icon)
        addSubview(label)
        badge.font = .systemFont(ofSize: 11, weight: .medium)
        badge.alignment = .center
        badge.textColor = PawkoTheme.sub
        badge.translatesAutoresizingMaskIntoConstraints = false
        badgeBackground.translatesAutoresizingMaskIntoConstraints = false
        badgeBackground.isHidden = true
        badgeBackground.addSubview(badge)
        addSubview(badgeBackground)
        NSLayoutConstraint.activate([
            icon.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 11),
            icon.centerYAnchor.constraint(equalTo: centerYAnchor),
            label.leadingAnchor.constraint(equalTo: icon.trailingAnchor, constant: 10),
            label.centerYAnchor.constraint(equalTo: centerYAnchor),
            badge.centerXAnchor.constraint(equalTo: badgeBackground.centerXAnchor),
            badge.centerYAnchor.constraint(equalTo: badgeBackground.centerYAnchor),
            badgeBackground.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -10),
            badgeBackground.centerYAnchor.constraint(equalTo: centerYAnchor),
            badgeBackground.widthAnchor.constraint(greaterThanOrEqualToConstant: 18),
            badgeBackground.heightAnchor.constraint(equalToConstant: 18)
        ])
        button.isBordered = false
        button.isTransparent = true
        button.target = target
        button.action = action
        button.tag = page
        button.translatesAutoresizingMaskIntoConstraints = false
        addSubview(button)
        NSLayoutConstraint.activate([
            button.leadingAnchor.constraint(equalTo: leadingAnchor),
            button.trailingAnchor.constraint(equalTo: trailingAnchor),
            button.topAnchor.constraint(equalTo: topAnchor),
            button.bottomAnchor.constraint(equalTo: bottomAnchor)
        ])
        setAccessibilityLabel(title)
    }

    required init?(coder: NSCoder) { nil }

    func setSelected(_ selected: Bool) {
        layer?.backgroundColor = selected ? PawkoTheme.sel.cgColor : NSColor.clear.cgColor
        badgeBackground.layer?.backgroundColor = (selected ? PawkoTheme.sel : PawkoTheme.soft).cgColor
        label.textColor = selected ? PawkoTheme.hot : PawkoTheme.sub
        label.font = .systemFont(ofSize: 13, weight: selected ? .semibold : .medium)
        icon.tint = selected ? PawkoTheme.hot : PawkoTheme.sub
    }

    func setBadge(_ count: Int) {
        badgeBackground.isHidden = count == 0
        badge.stringValue = String(count)
        badge.textColor = layer?.backgroundColor == PawkoTheme.sel.cgColor ? PawkoTheme.hot : PawkoTheme.sub
    }
}

final class PawkoDeviceRow: NSView {
    init(symbol: String, name: String, online: Bool) {
        super.init(frame: .zero)
        translatesAutoresizingMaskIntoConstraints = false
        heightAnchor.constraint(equalToConstant: 28).isActive = true
        let icon = PawkoIconView(symbol: symbol, size: 15, tint: PawkoTheme.sub)
        let label = pawkoLabel(name, font: .systemFont(ofSize: 11.7), color: PawkoTheme.sub)
        let dot = NSView()
        dot.wantsLayer = true
        dot.layer?.backgroundColor = (online ? PawkoTheme.green : PawkoTheme.third).cgColor
        dot.layer?.cornerRadius = 3
        dot.translatesAutoresizingMaskIntoConstraints = false
        dot.widthAnchor.constraint(equalToConstant: 6).isActive = true
        dot.heightAnchor.constraint(equalToConstant: 6).isActive = true
        addSubview(icon)
        addSubview(label)
        addSubview(dot)
        NSLayoutConstraint.activate([
            icon.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 7),
            icon.centerYAnchor.constraint(equalTo: centerYAnchor),
            label.leadingAnchor.constraint(equalTo: icon.trailingAnchor, constant: 7),
            label.centerYAnchor.constraint(equalTo: centerYAnchor),
            label.trailingAnchor.constraint(lessThanOrEqualTo: dot.leadingAnchor, constant: -7),
            dot.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -7),
            dot.centerYAnchor.constraint(equalTo: centerYAnchor)
        ])
    }

    required init?(coder: NSCoder) { nil }
}

final class PawkoNavView: NSView {
    var onSelect: ((Int) -> Void)?
    var onProfile: (() -> Void)?
    private var rows: [PawkoNavRow] = []
    private let homeRow: PawkoNavRow

    init() {
        let home = PawkoNavRow(symbol: "house", title: "首页", page: 0, target: nil, action: nil)
        homeRow = home
        super.init(frame: .zero)
        translatesAutoresizingMaskIntoConstraints = false
        wantsLayer = true
        layer?.backgroundColor = PawkoTheme.side.cgColor
        layer?.borderWidth = 1
        layer?.borderColor = PawkoTheme.line.cgColor
        widthAnchor.constraint(equalToConstant: 196).isActive = true

        let stack = NSStackView()
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 4
        stack.edgeInsets = NSEdgeInsets(top: 0, left: 11, bottom: 13, right: 11)
        stack.translatesAutoresizingMaskIntoConstraints = false
        addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: trailingAnchor),
            stack.topAnchor.constraint(equalTo: topAnchor),
            stack.bottomAnchor.constraint(equalTo: bottomAnchor)
        ])

        let topSpacer = NSView()
        topSpacer.translatesAutoresizingMaskIntoConstraints = false
        topSpacer.heightAnchor.constraint(equalToConstant: 39).isActive = true
        stack.addArrangedSubview(topSpacer)

        let brand = NSStackView(views: [PawkoCatAvatarView(size: 30),
                                        pawkoLabel("Pawko", font: PawkoTheme.brandFont, color: PawkoTheme.ink)])
        brand.orientation = .horizontal
        brand.alignment = .centerY
        brand.spacing = 8
        brand.edgeInsets = NSEdgeInsets(top: 0, left: 6, bottom: 0, right: 0)
        brand.translatesAutoresizingMaskIntoConstraints = false
        brand.heightAnchor.constraint(equalToConstant: 42).isActive = true
        stack.addArrangedSubview(brand)

        let items: [(String, String, Int)] = [
            ("house", "首页", 0),
            ("bubble.left", "主对话", 1),
            ("clock.arrow.circlepath", "任务记录", 2),
            ("desktopcomputer", "设备", 4),
            ("square.stack.3d.up", "自动化", 5),
            ("person.crop.circle", "我的", 6)
        ]
        for (symbol, title, page) in items {
            let row = page == 0 ? home : PawkoNavRow(symbol: symbol, title: title, page: page, target: nil, action: nil)
            row.translatesAutoresizingMaskIntoConstraints = false
            row.widthAnchor.constraint(equalToConstant: 174).isActive = true
            row.button.target = self
            row.button.action = #selector(selectPage(_:))
            rows.append(row)
            stack.addArrangedSubview(row)
        }

        let divider = NSView()
        divider.wantsLayer = true
        divider.layer?.backgroundColor = PawkoTheme.line.cgColor
        divider.translatesAutoresizingMaskIntoConstraints = false
        divider.widthAnchor.constraint(equalToConstant: 174).isActive = true
        divider.heightAnchor.constraint(equalToConstant: 1).isActive = true
        stack.addArrangedSubview(divider)
        stack.setCustomSpacing(12, after: divider)

        let caption = pawkoLabel("我的设备", font: .systemFont(ofSize: 11, weight: .regular), color: PawkoTheme.third)
        caption.translatesAutoresizingMaskIntoConstraints = false
        caption.widthAnchor.constraint(equalToConstant: 174).isActive = true
        stack.addArrangedSubview(caption)
        stack.addArrangedSubview(PawkoDeviceRow(symbol: "laptopcomputer", name: "MacBook Pro", online: true))
        stack.addArrangedSubview(PawkoDeviceRow(symbol: "iphone", name: "Redmi K30", online: true))
        stack.addArrangedSubview(PawkoDeviceRow(symbol: "desktopcomputer", name: "Mac mini", online: false))

        let flexible = NSView()
        flexible.setContentHuggingPriority(.defaultLow, for: .vertical)
        stack.addArrangedSubview(flexible)

        let profile = NSButton(title: "", target: self, action: #selector(openProfile))
        profile.isBordered = false
        profile.isTransparent = true
        profile.translatesAutoresizingMaskIntoConstraints = false
        profile.widthAnchor.constraint(equalToConstant: 174).isActive = true
        profile.heightAnchor.constraint(equalToConstant: 43).isActive = true
        let profileRow = NSStackView()
        profileRow.orientation = .horizontal
        profileRow.alignment = .centerY
        profileRow.spacing = 8
        profileRow.edgeInsets = NSEdgeInsets(top: 9, left: 5, bottom: 0, right: 0)
        profileRow.translatesAutoresizingMaskIntoConstraints = false
        let avatar = NSTextField(labelWithString: "我")
        avatar.font = .systemFont(ofSize: 12, weight: .semibold)
        avatar.textColor = PawkoTheme.key
        avatar.alignment = .center
        avatar.wantsLayer = true
        avatar.layer?.backgroundColor = PawkoTheme.blue.cgColor
        avatar.layer?.cornerRadius = 13
        avatar.translatesAutoresizingMaskIntoConstraints = false
        avatar.widthAnchor.constraint(equalToConstant: 26).isActive = true
        avatar.heightAnchor.constraint(equalToConstant: 26).isActive = true
        let name = pawkoLabel("我的", font: .systemFont(ofSize: 13, weight: .semibold), color: PawkoTheme.ink)
        let gear = PawkoIconView(symbol: "gearshape", size: 15, tint: PawkoTheme.sub)
        profileRow.addArrangedSubview(avatar)
        profileRow.addArrangedSubview(name)
        profileRow.addArrangedSubview(NSView())
        profileRow.addArrangedSubview(gear)
        profile.addSubview(profileRow)
        NSLayoutConstraint.activate([
            profileRow.leadingAnchor.constraint(equalTo: profile.leadingAnchor),
            profileRow.trailingAnchor.constraint(equalTo: profile.trailingAnchor),
            profileRow.topAnchor.constraint(equalTo: profile.topAnchor),
            profileRow.bottomAnchor.constraint(equalTo: profile.bottomAnchor)
        ])
        stack.addArrangedSubview(profile)
        setSelected(0)
    }

    required init?(coder: NSCoder) { nil }

    func setSelected(_ page: Int) {
        rows.forEach { $0.setSelected($0.page == page) }
    }

    func setWaiting(_ count: Int) { homeRow.setBadge(count) }

    @objc private func selectPage(_ sender: NSButton) { onSelect?(sender.tag) }
    @objc private func openProfile() { onProfile?() }
}

final class PawkoTopBarView: NSView {
    var onChat: (() -> Void)?
    var onToggleCompanion: (() -> Void)?
    let voiceBar = PawkoVoiceBar()
    private let titleLabel = pawkoLabel("首页", font: PawkoTheme.headingFont, color: PawkoTheme.ink)
    private let dateLabel = pawkoLabel("", font: .systemFont(ofSize: 12), color: PawkoTheme.sub)
    private let chatButton = pawkoIconButton("bubble.left", target: nil, action: nil)
    private let companionButton = pawkoIconButton("arrow.up.right.square", target: nil, action: nil)

    init() {
        super.init(frame: .zero)
        translatesAutoresizingMaskIntoConstraints = false
        wantsLayer = true
        layer?.backgroundColor = PawkoTheme.panel.cgColor
        layer?.borderWidth = 1
        layer?.borderColor = PawkoTheme.line.cgColor
        heightAnchor.constraint(equalToConstant: 52).isActive = true

        chatButton.target = self
        chatButton.action = #selector(openChat)
        chatButton.setAccessibilityLabel("打开主对话")
        companionButton.target = self
        companionButton.action = #selector(toggleCompanion)
        companionButton.setAccessibilityLabel("打开伴随侧栏")

        let spacer = NSView()
        let stack = NSStackView(views: [titleLabel, dateLabel, spacer, chatButton, voiceBar, companionButton])
        stack.orientation = .horizontal
        stack.alignment = .centerY
        stack.spacing = 9
        stack.edgeInsets = NSEdgeInsets(top: 0, left: 15, bottom: 0, right: 12)
        stack.translatesAutoresizingMaskIntoConstraints = false
        addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: trailingAnchor),
            stack.topAnchor.constraint(equalTo: topAnchor),
            stack.bottomAnchor.constraint(equalTo: bottomAnchor),
            voiceBar.widthAnchor.constraint(equalToConstant: 258)
        ])
    }

    required init?(coder: NSCoder) { nil }

    func setTitle(_ title: String, date: String, chatVisible: Bool) {
        titleLabel.stringValue = title
        dateLabel.stringValue = date
        chatButton.isHidden = !chatVisible
    }

    @objc private func openChat() { onChat?() }
    @objc private func toggleCompanion() { onToggleCompanion?() }
}

final class PawkoBottomBar: NSView {
    var onSupplement: (() -> Void)?
    var onPrimary: (() -> Void)?
    private let primary = PawkoButton(title: "确认导出", image: pawkoSymbol("checkmark", size: 14), style: .primary)

    init() {
        super.init(frame: .zero)
        translatesAutoresizingMaskIntoConstraints = false
        wantsLayer = true
        layer?.backgroundColor = PawkoTheme.panel.cgColor
        layer?.borderWidth = 1
        layer?.borderColor = PawkoTheme.line.cgColor

        let supplement = PawkoButton(title: "补充要求", image: pawkoSymbol("bubble.left", size: 14), style: .plain)
        supplement.target = self
        supplement.action = #selector(supplementTapped)
        supplement.setAccessibilityLabel("补充要求")
        primary.target = self
        primary.action = #selector(primaryTapped)
        primary.setAccessibilityLabel("确认导出")
        primary.widthAnchor.constraint(greaterThanOrEqualToConstant: 104).isActive = true
        primary.heightAnchor.constraint(equalToConstant: 32).isActive = true

        let spacer = NSView()
        let stack = NSStackView(views: [supplement, spacer, primary])
        stack.orientation = .horizontal
        stack.alignment = .centerY
        stack.spacing = 8
        stack.edgeInsets = NSEdgeInsets(top: 0, left: 16, bottom: 0, right: 17)
        stack.translatesAutoresizingMaskIntoConstraints = false
        addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: trailingAnchor),
            stack.topAnchor.constraint(equalTo: topAnchor),
            stack.bottomAnchor.constraint(equalTo: bottomAnchor)
        ])
    }

    required init?(coder: NSCoder) { nil }

    func setPrimary(_ title: String) {
        primary.title = title
        primary.refresh()
    }

    @objc private func supplementTapped() { onSupplement?() }
    @objc private func primaryTapped() { onPrimary?() }
}

final class PawkoMenuContentView: NSView {
    var onChat: (() -> Void)?
    var onExpand: (() -> Void)?
    var onClose: (() -> Void)?
    var onHome: (() -> Void)?
    let voiceBar = PawkoVoiceBar()
    let taskHost = NSView()

    init() {
        super.init(frame: .zero)
        translatesAutoresizingMaskIntoConstraints = false
        wantsLayer = true
        layer?.backgroundColor = PawkoTheme.panel.cgColor
        layer?.cornerRadius = PawkoTheme.panelRadius
        layer?.borderWidth = 1
        layer?.borderColor = PawkoTheme.line.cgColor
        layer?.masksToBounds = true

        let chat = pawkoIconButton("bubble.left", target: self, action: #selector(chatTapped))
        let expand = pawkoIconButton("arrow.up.right.square", target: self, action: #selector(expandTapped))
        let close = pawkoIconButton("xmark", target: self, action: #selector(closeTapped))
        expand.setAccessibilityLabel("打开主窗口")
        close.setAccessibilityLabel("收起菜单栏")
        let header = NSStackView(views: [PawkoCatAvatarView(size: 25),
                                         pawkoLabel("Pawko", font: PawkoTheme.brandFont, color: PawkoTheme.ink),
                                         NSView(), chat, expand, close])
        header.orientation = .horizontal
        header.alignment = .centerY
        header.spacing = 6
        header.edgeInsets = NSEdgeInsets(top: 0, left: 14, bottom: 0, right: 9)
        header.translatesAutoresizingMaskIntoConstraints = false
        header.heightAnchor.constraint(equalToConstant: 49).isActive = true
        addSubview(header)

        voiceBar.translatesAutoresizingMaskIntoConstraints = false
        addSubview(voiceBar)
        taskHost.translatesAutoresizingMaskIntoConstraints = false
        addSubview(taskHost)

        let footer = NSView()
        footer.wantsLayer = true
        footer.layer?.borderWidth = 1
        footer.layer?.borderColor = PawkoTheme.line.cgColor
        footer.translatesAutoresizingMaskIntoConstraints = false
        addSubview(footer)
        let dot = NSView()
        dot.wantsLayer = true
        dot.layer?.backgroundColor = PawkoTheme.green.cgColor
        dot.layer?.cornerRadius = 3
        dot.translatesAutoresizingMaskIntoConstraints = false
        dot.widthAnchor.constraint(equalToConstant: 6).isActive = true
        dot.heightAnchor.constraint(equalToConstant: 6).isActive = true
        let online = pawkoLabel("2 台在线", font: .systemFont(ofSize: 12), color: PawkoTheme.sub)
        let home = PawkoButton(title: "打开首页", image: pawkoSymbol("chevron.right", size: 11), style: .plain)
        home.target = self
        home.action = #selector(homeTapped)
        home.imagePosition = .imageTrailing
        let footerStack = NSStackView(views: [dot, online, NSView(), home])
        footerStack.orientation = .horizontal
        footerStack.alignment = .centerY
        footerStack.spacing = 7
        footerStack.edgeInsets = NSEdgeInsets(top: 0, left: 14, bottom: 0, right: 8)
        footerStack.translatesAutoresizingMaskIntoConstraints = false
        footer.addSubview(footerStack)
        NSLayoutConstraint.activate([
            header.leadingAnchor.constraint(equalTo: leadingAnchor),
            header.trailingAnchor.constraint(equalTo: trailingAnchor),
            header.topAnchor.constraint(equalTo: topAnchor),
            voiceBar.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 13),
            voiceBar.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -13),
            voiceBar.topAnchor.constraint(equalTo: header.bottomAnchor, constant: 7),
            taskHost.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 8),
            taskHost.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -8),
            taskHost.topAnchor.constraint(equalTo: voiceBar.bottomAnchor, constant: 8),
            taskHost.bottomAnchor.constraint(equalTo: footer.topAnchor),
            footer.leadingAnchor.constraint(equalTo: leadingAnchor),
            footer.trailingAnchor.constraint(equalTo: trailingAnchor),
            footer.bottomAnchor.constraint(equalTo: bottomAnchor),
            footer.heightAnchor.constraint(equalToConstant: 44),
            footerStack.leadingAnchor.constraint(equalTo: footer.leadingAnchor),
            footerStack.trailingAnchor.constraint(equalTo: footer.trailingAnchor),
            footerStack.topAnchor.constraint(equalTo: footer.topAnchor),
            footerStack.bottomAnchor.constraint(equalTo: footer.bottomAnchor)
        ])
    }

    required init?(coder: NSCoder) { nil }

    func setWaiting(_ count: Int) {
        var state = voiceBar.currentState
        state.waiting = count
        voiceBar.apply(state)
    }

    @objc private func chatTapped() { onChat?() }
    @objc private func expandTapped() { onExpand?() }
    @objc private func closeTapped() { onClose?() }
    @objc private func homeTapped() { onHome?() }
}

final class PawkoInputBar: PawkoRoundedView {
    let field = NSTextField(string: "")
    let sendButton = PawkoButton(image: pawkoSymbol("arrow.up", size: 15, weight: .semibold), style: .primary)

    init() {
        super.init(background: PawkoTheme.soft, radius: 14, border: PawkoTheme.line)
        field.placeholderString = "发消息给 Pawko"
        field.placeholderAttributedString = NSAttributedString(
            string: "发消息给 Pawko",
            attributes: [.font: NSFont.systemFont(ofSize: 13), .foregroundColor: PawkoTheme.sub]
        )
        field.font = .systemFont(ofSize: 13)
        field.textColor = PawkoTheme.ink
        field.backgroundColor = .clear
        field.isBordered = false
        field.focusRingType = .none
        field.translatesAutoresizingMaskIntoConstraints = false
        sendButton.horizontalPadding = 0
        sendButton.layer?.cornerRadius = 14.5
        sendButton.translatesAutoresizingMaskIntoConstraints = false
        sendButton.widthAnchor.constraint(equalToConstant: 29).isActive = true
        sendButton.heightAnchor.constraint(equalToConstant: 29).isActive = true
        sendButton.setAccessibilityLabel("发送")
        addSubview(field)
        addSubview(sendButton)
        NSLayoutConstraint.activate([
            heightAnchor.constraint(equalToConstant: 45),
            field.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 12),
            field.centerYAnchor.constraint(equalTo: centerYAnchor),
            field.trailingAnchor.constraint(equalTo: sendButton.leadingAnchor, constant: -7),
            sendButton.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -8),
            sendButton.centerYAnchor.constraint(equalTo: centerYAnchor)
        ])
    }

    required init?(coder: NSCoder) { nil }
}

final class PawkoCompanionContentView: NSView {
    var onExpand: (() -> Void)?
    var onClose: (() -> Void)?
    var onSplit: (() -> Void)?
    var onSearch: (() -> Void)?
    let voiceBar = PawkoVoiceBar()
    let chatHost = NSView()
    let inputBar = PawkoInputBar()
    private let waitingButton = PawkoButton(title: "待确认 2", style: .plain)

    init() {
        super.init(frame: .zero)
        translatesAutoresizingMaskIntoConstraints = false
        wantsLayer = true
        layer?.backgroundColor = PawkoTheme.panel.cgColor
        layer?.cornerRadius = PawkoTheme.panelRadius
        layer?.borderWidth = 1
        layer?.borderColor = PawkoTheme.line.cgColor
        layer?.masksToBounds = true

        waitingButton.target = self
        waitingButton.action = #selector(waitingTapped)
        waitingButton.horizontalPadding = 4
        waitingButton.setAccessibilityLabel("查看待确认任务")
        let expand = pawkoIconButton("arrow.up.right.square", target: self, action: #selector(expandTapped))
        let close = pawkoIconButton("xmark", target: self, action: #selector(closeTapped))
        expand.setAccessibilityLabel("展开伴随侧栏")
        close.setAccessibilityLabel("关闭伴随侧栏")
        let header = NSStackView(views: [PawkoCatAvatarView(size: 25),
                                         pawkoLabel("Pawko", font: PawkoTheme.brandFont, color: PawkoTheme.ink),
                                         NSView(), waitingButton, expand, close])
        header.orientation = .horizontal
        header.alignment = .centerY
        header.spacing = 5
        header.edgeInsets = NSEdgeInsets(top: 0, left: 14, bottom: 0, right: 9)
        header.translatesAutoresizingMaskIntoConstraints = false
        header.heightAnchor.constraint(equalToConstant: 49).isActive = true
        addSubview(header)

        addSubview(voiceBar)
        let chatHeader = NSStackView()
        chatHeader.orientation = .horizontal
        chatHeader.alignment = .centerY
        chatHeader.spacing = 8
        chatHeader.edgeInsets = NSEdgeInsets(top: 0, left: 16, bottom: 0, right: 12)
        chatHeader.translatesAutoresizingMaskIntoConstraints = false
        chatHeader.heightAnchor.constraint(equalToConstant: 40).isActive = true
        let chatIcon = PawkoIconView(symbol: "bubble.left", size: 15, tint: PawkoTheme.green)
        let chatTitle = pawkoLabel("主对话", font: .systemFont(ofSize: 12, weight: .medium), color: PawkoTheme.sub)
        let split = PawkoButton(title: "拆分任务", image: pawkoSymbol("plus", size: 13), style: .plain)
        split.target = self
        split.action = #selector(splitTapped)
        split.horizontalPadding = 4
        let search = pawkoIconButton("magnifyingglass", target: self, action: #selector(searchTapped), size: 27)
        chatHeader.addArrangedSubview(chatIcon)
        chatHeader.addArrangedSubview(chatTitle)
        chatHeader.addArrangedSubview(NSView())
        chatHeader.addArrangedSubview(split)
        chatHeader.addArrangedSubview(search)
        addSubview(chatHeader)

        chatHost.translatesAutoresizingMaskIntoConstraints = false
        addSubview(chatHost)
        addSubview(inputBar)
        NSLayoutConstraint.activate([
            header.leadingAnchor.constraint(equalTo: leadingAnchor),
            header.trailingAnchor.constraint(equalTo: trailingAnchor),
            header.topAnchor.constraint(equalTo: topAnchor),
            voiceBar.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 13),
            voiceBar.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -13),
            voiceBar.topAnchor.constraint(equalTo: header.bottomAnchor, constant: 7),
            chatHeader.leadingAnchor.constraint(equalTo: leadingAnchor),
            chatHeader.trailingAnchor.constraint(equalTo: trailingAnchor),
            chatHeader.topAnchor.constraint(equalTo: voiceBar.bottomAnchor, constant: 4),
            chatHost.leadingAnchor.constraint(equalTo: leadingAnchor),
            chatHost.trailingAnchor.constraint(equalTo: trailingAnchor),
            chatHost.topAnchor.constraint(equalTo: chatHeader.bottomAnchor),
            chatHost.bottomAnchor.constraint(equalTo: inputBar.topAnchor, constant: -10),
            inputBar.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 13),
            inputBar.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -13),
            inputBar.bottomAnchor.constraint(equalTo: bottomAnchor, constant: -13)
        ])
    }

    required init?(coder: NSCoder) { nil }

    func setWaiting(_ count: Int) {
        waitingButton.title = "待确认 \(count)"
        waitingButton.refresh()
    }

    @objc private func waitingTapped() { onExpand?() }
    @objc private func expandTapped() { onExpand?() }
    @objc private func closeTapped() { onClose?() }
    @objc private func splitTapped() { onSplit?() }
    @objc private func searchTapped() { onSearch?() }
}

final class PawkoFloatingPanel: NSPanel {
    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { false }
}

final class PawkoFlippedStackView: NSStackView {
    override var isFlipped: Bool { true }
}
