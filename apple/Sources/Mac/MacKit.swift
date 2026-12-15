// SPDX-License-Identifier: GPL-3.0-or-later
// The Mac layout, like the Linux app's: pages of rounded groups centred in the window, each
// with a small heading and a note under it; rows with an icon tile, a title and a subtitle.

#if os(macOS)
import AppKit
import SwiftUI

/// A scrolling page, its groups centred and at most 680 points wide.
struct MacPage<Content: View>: View {
    @ViewBuilder var content: Content
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 22) { content }
                .frame(maxWidth: 680)
                .padding(.horizontal, 24)
                .padding(.vertical, 20)
                .frame(maxWidth: .infinity)
        }
        .background(Theme.background)
    }
}

/// One group: a heading, a rounded list of rows (separated by `MacDivider`), a note under it.
struct MacGroup<Content: View>: View {
    var title: String?
    var note: String?
    @ViewBuilder var content: Content
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if let title {
                Text(title.uppercased())
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .padding(.leading, 12)
            }
            VStack(spacing: 0) { content }
                .background(Theme.row, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(.separator.opacity(0.5)))
            if let note {
                Text(note)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.horizontal, 12)
            }
        }
    }
}

struct MacDivider: View {
    var body: some View { Divider().padding(.leading, 52) }
}

/// A row: something on the left, a title and a subtitle, something on the right.
struct MacRow<Leading: View, Trailing: View>: View {
    let title: String
    var subtitle: String?
    var titleColor: Color?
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
                        .font(monospaced ? .caption.monospaced() : .caption)
                        .foregroundStyle(.secondary)
                        .textSelection(.enabled)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            Spacer(minLength: 8)
            trailing
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 9)
        .frame(minHeight: 44)
        .contentShape(Rectangle())
    }
}

extension MacRow where Leading == EmptyView, Trailing == EmptyView {
    init(_ title: String, subtitle: String? = nil, monospaced: Bool = false) {
        self.init(title: title, subtitle: subtitle, monospaced: monospaced, leading: { EmptyView() }, trailing: { EmptyView() })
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
            MacRow(title: title, subtitle: subtitle, titleColor: destructive ? Theme.red : .accentColor) {
                if let systemImage {
                    Image(systemName: systemImage).foregroundStyle(destructive ? Theme.red : .accentColor)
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
                Text(subtitle).font(.caption).opacity(suggested ? 0.9 : 0.7)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 10)
            .foregroundStyle(suggested ? Color.white : Color.accentColor)
            .background(suggested ? Color.accentColor : Theme.row, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            .contentShape(RoundedRectangle(cornerRadius: 10))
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

    /// Settings › Display › Block screenshots: leaves InLines' windows out of screenshots and
    /// screen recordings (on by default, as on iPhone and Android).
    static func applyScreenshotBlocking() {
        let block = UserDefaults.standard.object(forKey: "blockScreenshots") as? Bool ?? true
        for w in NSApplication.shared.windows { w.sharingType = block ? .none : .readOnly }
    }
}
#endif
