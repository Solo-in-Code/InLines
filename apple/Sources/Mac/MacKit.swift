// SPDX-License-Identifier: GPL-3.0-or-later
// The Mac layout, like the Linux app's: pages of rounded groups centred in the window, each
// with a heading and a note under it; rows with an icon, a title and a subtitle.

#if os(macOS)
import AppKit
import SwiftUI

/// A scrolling page, its groups centred and at most 680 points wide.
struct MacPage<Content: View>: View {
    @ViewBuilder var content: Content
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 22) { content }
                .foregroundStyle(Theme.text)
                .frame(maxWidth: 680)
                .padding(.horizontal, 24)
                .padding(.vertical, 20)
                .frame(maxWidth: .infinity)
        }
        .background(Theme.background)
    }
}

/// One group: a heading, a note under it, then a rounded list of rows, as libadwaita draws them.
struct MacGroup<Content: View>: View {
    var title: String?
    var note: String?
    @ViewBuilder var content: Content
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if let title {
                Text(title)
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(Theme.text)
                    .padding(.leading, 4)
                    .padding(.bottom, 2)
            }
            if let note {
                Text(note)
                    .font(.callout)
                    .foregroundStyle(Theme.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.horizontal, 4)
                    .padding(.bottom, 6)
            }
            VStack(spacing: 0) { content }
                .background(Theme.row)
                .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
        }
    }
}

/// A line between rows, the full width of the group.
struct MacLine: View {
    var body: some View { Rectangle().fill(Theme.text.opacity(0.1)).frame(height: 1) }
}

/// A line between rows, from the text on.
struct MacDivider: View {
    var body: some View { Rectangle().fill(Theme.text.opacity(0.1)).frame(height: 1).padding(.leading, 52) }
}

/// A row: something on the left, a title and a subtitle, something on the right.
struct MacRow<Leading: View, Trailing: View>: View {
    let title: String
    var subtitle: String?
    var titleColor: Color?
    var subtitleColor: Color?
    var monospaced = false
    @ViewBuilder var leading: Leading
    @ViewBuilder var trailing: Trailing

    var body: some View {
        HStack(spacing: 12) {
            if Leading.self != EmptyView.self { leading.frame(width: 28) }
            VStack(alignment: .leading, spacing: 2) {
                Text(title).foregroundStyle(titleColor ?? Theme.text)
                if let subtitle, !subtitle.isEmpty {
                    Text(subtitle)
                        .font(monospaced ? .callout.monospaced() : .callout)
                        .foregroundStyle(subtitleColor ?? Theme.secondary)
                        .textSelection(.enabled)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            Spacer(minLength: 8)
            trailing
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
        .frame(minHeight: 50)
        .contentShape(Rectangle())
    }
}

extension MacRow where Leading == EmptyView, Trailing == EmptyView {
    init(_ title: String, subtitle: String? = nil, monospaced: Bool = false) {
        self.init(title: title, subtitle: subtitle, monospaced: monospaced, leading: { EmptyView() }, trailing: { EmptyView() })
    }
}

/// A row that shows a value under a small title (libadwaita's "property" rows).
struct MacPropertyRow<Trailing: View>: View {
    let title: String
    let value: String
    var monospaced = false
    @ViewBuilder var trailing: Trailing

    var body: some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 3) {
                Text(title).font(.caption).foregroundStyle(Theme.secondary)
                Text(value)
                    .font(monospaced ? .body.monospaced() : .body)
                    .foregroundStyle(Theme.text)
                    .textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Spacer(minLength: 8)
            trailing
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
        .frame(minHeight: 50)
    }
}

extension MacPropertyRow where Trailing == EmptyView {
    init(title: String, value: String, monospaced: Bool = false) {
        self.init(title: title, value: value, monospaced: monospaced, trailing: { EmptyView() })
    }
}

/// A small round button with a symbol, as the − and + of libadwaita's number rows.
struct MacRoundButton: View {
    let systemName: String
    let help: String
    var enabled = true
    let action: () -> Void
    var body: some View {
        Button(action: action) {
            Image(systemName: systemName)
                .font(.system(size: 11, weight: .bold))
                .frame(width: 28, height: 28)
                .foregroundStyle(Theme.text.opacity(enabled ? 1 : 0.35))
                .background(Theme.text.opacity(0.1), in: Circle())
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .buttonRepeatBehavior(.enabled)
        .disabled(!enabled)
        .help(help)
    }
}

/// A number with − and + (Versions kept per database).
struct MacNumberField: View {
    let title: String
    let range: ClosedRange<Int>
    @Binding var value: Int
    var body: some View {
        HStack(spacing: 10) {
            Text(verbatim: "\(value)").monospacedDigit().foregroundStyle(Theme.text)
            MacRoundButton(systemName: "minus", help: title, enabled: value > range.lowerBound) {
                value = max(range.lowerBound, value - 1)
            }
            MacRoundButton(systemName: "plus", help: title, enabled: value < range.upperBound) {
                value = min(range.upperBound, value + 1)
            }
        }
    }
}

/// A choice shown as its current value and a small arrow, opening a menu (libadwaita's combo rows).
struct MacChoice<Value: Hashable>: View {
    let title: String
    @Binding var selection: Value
    let options: [(Value, String)]
    var body: some View {
        Menu {
            Picker(title, selection: $selection) {
                ForEach(options, id: \.0) { Text($0.1).tag($0.0) }
            }
            .pickerStyle(.inline)
            .labelsHidden()
        } label: {
            Text(options.first { $0.0 == selection }?.1 ?? "")
        }
        .menuStyle(.button)
        .buttonStyle(.borderless)
        .menuIndicator(.visible)
        .foregroundStyle(Theme.text)
        .fixedSize()
    }
}

/// A row that works as a button: accent text, or red for destructive actions.
struct MacActionRow: View {
    let title: String
    var subtitle: String?
    var systemImage: String?
    var destructive = false
    let action: () -> Void
    var body: some View {
        Button(action: action) {
            MacRow(title: title, subtitle: subtitle, titleColor: destructive ? Theme.red : Theme.accent) {
                if let systemImage {
                    Image(systemName: systemImage)
                        .font(.system(size: 14))
                        .foregroundStyle(destructive ? Theme.red : Theme.accent)
                }
            } trailing: { EmptyView() }
        }
        .buttonStyle(.plain)
    }
}

/// A wide rounded button with a bold title and a small line under it (New vault / Inside…).
struct MacTwoLineButton: View {
    let title: String
    let subtitle: String
    var suggested = false
    let action: () -> Void
    var body: some View {
        Button(action: action) {
            VStack(spacing: 2) {
                Text(title).fontWeight(.semibold)
                Text(subtitle).font(.callout).opacity(0.8)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 10)
            .padding(.horizontal, 18)
            .foregroundStyle(suggested ? Color.white : Theme.text)
            .background(suggested ? Theme.accent : Theme.text.opacity(0.1), in: RoundedRectangle(cornerRadius: 18, style: .continuous))
            .contentShape(RoundedRectangle(cornerRadius: 18))
        }
        .buttonStyle(.plain)
    }
}

/// A coloured dot for a device's state.
struct StatusDot: View {
    let color: Color
    var body: some View { Circle().fill(color).frame(width: 10, height: 10) }
}

enum Mac {
    /// Shows a folder in the Finder.
    static func reveal(_ path: String) {
        NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: path, isDirectory: true)])
    }

    /// A path as people write it (~/…). In the sandbox the home folder Foundation reports is the
    /// app's container, so ask the system for the real one.
    static func shortPath(_ path: String) -> String {
        if let pw = getpwuid(getuid()), let dir = pw.pointee.pw_dir {
            let home = String(cString: dir)
            if path == home || path.hasPrefix(home + "/") { return "~" + path.dropFirst(home.count) }
        }
        return path
    }

    static func copy(_ text: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }

    /// Gives the title bar the window's colour (slate in dark mode) and, as the Linux header bar,
    /// shows only the view switcher there, without the window title.
    static func styleWindows() {
        for w in NSApplication.shared.windows where w.styleMask.contains(.titled) {
            w.titlebarAppearsTransparent = true
            w.titleVisibility = .hidden
            w.backgroundColor = Theme.windowBackground
        }
    }

    /// Settings › Display › Block screenshots: leaves InLines' windows out of screenshots and
    /// screen recordings (on by default, as on iPhone and Android).
    static func applyScreenshotBlocking() {
        let block = UserDefaults.standard.object(forKey: "blockScreenshots") as? Bool ?? true
        for w in NSApplication.shared.windows { w.sharingType = block ? .none : .readOnly }
    }
}
#endif
