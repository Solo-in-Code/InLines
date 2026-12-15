// SPDX-License-Identifier: GPL-3.0-or-later
// The colours of the Solo in Code apps, as in SaveKey: the logo's slate #283438 as the dark
// background with ivory text, light grey and white in light mode, a blue accent (AccentColor),
// green switches and orange icon tiles.

import SwiftUI
#if os(iOS)
import UIKit
#else
import AppKit
#endif

enum Theme {
    private static let slate = rgb(0x283438)
    private static let slateRow = rgb(0x334247)
    private static let orange = rgb(0xF15A30)
    private static let ivory = rgb(0xFFFFF0)

    /// Screen background: light grey, slate in dark mode.
    static let background = dynamic(light: rgb(0xF2F2F7), dark: slate)
    /// List rows and form fields: white, a lighter slate in dark mode.
    static let row = dynamic(light: rgb(0xFFFFFF), dark: slateRow)
    /// Text: black, ivory in dark mode.
    static let text = dynamic(light: rgb(0x000000), dark: ivory)
    static let green = dynamic(light: rgb(0x34C759), dark: rgb(0x30D158))
    static let yellow = dynamic(light: rgb(0xFF9500), dark: rgb(0xFF9F0A))
    static let red = dynamic(light: rgb(0xFF3B30), dark: rgb(0xFF453A))
    /// Second lines and notes: 60 % of the text colour, as on Linux.
    static let secondary = dynamic(light: rgb(0x3C3C43, alpha: 0.6), dark: rgb(0xFFFFF0, alpha: 0.6))
    /// The blue accent, given here so the Mac does not take the accent colour from System Settings.
    static let accent = dynamic(light: rgb(0x336BC7), dark: rgb(0x669EF5))
    /// Icon tiles: an orange symbol on slate, or a slate symbol on orange in dark mode.
    static let iconTile = dynamic(light: slate, dark: orange)
    static let iconSymbol = dynamic(light: orange, dark: slate)

    #if os(iOS)
    private static func rgb(_ v: UInt32, alpha: CGFloat = 1) -> UIColor {
        UIColor(red: CGFloat((v >> 16) & 0xFF) / 255, green: CGFloat((v >> 8) & 0xFF) / 255, blue: CGFloat(v & 0xFF) / 255, alpha: alpha)
    }
    private static func dynamic(light: UIColor, dark: UIColor) -> Color {
        Color(uiColor: UIColor { $0.userInterfaceStyle == .dark ? dark : light })
    }
    #else
    /// The window background as an AppKit colour, for the title bar.
    static let windowBackground = dynamicNS(light: rgb(0xF2F2F7), dark: slate)

    private static func rgb(_ v: UInt32, alpha: CGFloat = 1) -> NSColor {
        NSColor(srgbRed: CGFloat((v >> 16) & 0xFF) / 255, green: CGFloat((v >> 8) & 0xFF) / 255, blue: CGFloat(v & 0xFF) / 255, alpha: alpha)
    }
    private static func dynamicNS(light: NSColor, dark: NSColor) -> NSColor {
        NSColor(name: nil) { appearance in
            appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua ? dark : light
        }
    }
    private static func dynamic(light: NSColor, dark: NSColor) -> Color {
        Color(nsColor: dynamicNS(light: light, dark: dark))
    }
    #endif
}

/// Settings → Appearance.
enum AppAppearance: String, CaseIterable, Identifiable {
    case system, light, dark

    var id: String { rawValue }

    var label: String {
        switch self {
        case .system: return tr("Automatic")
        case .light: return tr("Light")
        case .dark: return tr("Dark")
        }
    }

    /// nil follows the system.
    var colorScheme: ColorScheme? {
        switch self {
        case .system: return nil
        case .light: return .light
        case .dark: return .dark
        }
    }
}

/// A rounded tile with a symbol, in the logo's colours.
struct IconTile: View {
    let systemName: String
    var body: some View {
        Image(systemName: systemName)
            .font(.system(size: 16, weight: .semibold))
            .foregroundStyle(Theme.iconSymbol)
            .frame(width: 32, height: 32)
            .background(Theme.iconTile, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
    }
}

extension View {
    /// SaveKey background for a List or Form (slate in dark mode).
    func themedBackground() -> some View {
        scrollContentBackground(.hidden)
            .background(Theme.background.ignoresSafeArea())
    }

    /// SaveKey row colour; apply to the sections or rows of a List or Form.
    func themedRows() -> some View {
        listRowBackground(Theme.row)
    }

    /// SaveKey row colour on the Mac only (sheets the iPhone keeps in the system colours).
    @ViewBuilder
    func macThemedRows() -> some View {
        #if os(macOS)
        listRowBackground(Theme.row)
        #else
        self
        #endif
    }

    /// Green switches, as in SaveKey (buttons and links keep the blue accent). The Mac draws its
    /// own, since its system switches take the accent colour from System Settings.
    func greenSwitch() -> some View {
        #if os(macOS)
        toggleStyle(GreenSwitchStyle())
        #else
        toggleStyle(.switch).tint(Theme.green)
        #endif
    }
}

#if os(macOS)
/// A switch in SaveKey's colours: green when on, grey when off, a white knob.
struct GreenSwitchStyle: ToggleStyle {
    func makeBody(configuration: Configuration) -> some View {
        Button { configuration.isOn.toggle() } label: {
            Capsule()
                .fill(configuration.isOn ? Theme.green : Theme.text.opacity(0.18))
                .frame(width: 40, height: 24)
                .overlay(alignment: configuration.isOn ? .trailing : .leading) {
                    Circle()
                        .fill(Color.white)
                        .shadow(color: .black.opacity(0.25), radius: 1, y: 0.5)
                        .padding(2)
                }
                .animation(.easeOut(duration: 0.12), value: configuration.isOn)
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .accessibilityRepresentation {
            Toggle(isOn: configuration.$isOn) { configuration.label }
        }
    }
}
#endif
