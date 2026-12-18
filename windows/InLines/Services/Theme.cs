// SPDX-License-Identifier: GPL-3.0-or-later
using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using Windows.UI;
using Windows.UI.ViewManagement;

namespace InLines.Services;

/// <summary>
/// SaveKey's colours: slate #283438 and ivory in dark mode, grey and white in light mode, a blue
/// accent, green switches, orange icon tiles (the same palette as the Linux and Apple apps). The
/// accent colour of WinUI's own controls is set in App.xaml; the switches get theirs in Ui.Switch.
/// </summary>
public sealed record Palette(
    Color Background, Color Row, Color Text, Color Secondary, Color Accent,
    Color Red, Color Green, Color Yellow, Color Tile, Color Symbol, Color Line);

public static class Theme
{
    private static Color C(uint argb) => Color.FromArgb((byte)(argb >> 24), (byte)(argb >> 16), (byte)(argb >> 8), (byte)argb);

    public static readonly Palette Light = new(
        Background: C(0xFFF2F2F7), Row: C(0xFFFFFFFF), Text: C(0xFF000000), Secondary: C(0x993C3C43),
        Accent: C(0xFF336BC7), Red: C(0xFFFF3B30), Green: C(0xFF34C759), Yellow: C(0xFFFF9500),
        Tile: C(0xFF283438), Symbol: C(0xFFF15A30), Line: C(0x1F3C3C43));

    public static readonly Palette Dark = new(
        Background: C(0xFF283438), Row: C(0xFF334247), Text: C(0xFFFFFFF0), Secondary: C(0x99FFFFF0),
        Accent: C(0xFF669EF5), Red: C(0xFFFF453A), Green: C(0xFF30D158), Yellow: C(0xFFFF9F0A),
        Tile: C(0xFFF15A30), Symbol: C(0xFF283438), Line: C(0x26FFFFF0));

    /// <summary>Dark or light, from Settings › Appearance or (Automatic) from Windows.</summary>
    public static bool IsDark => Prefs.Current.Appearance switch
    {
        Appearance.Dark => true,
        Appearance.Light => false,
        _ => SystemIsDark(),
    };

    public static ElementTheme Element => IsDark ? ElementTheme.Dark : ElementTheme.Light;

    public static Palette P => IsDark ? Dark : Light;

    public static bool SystemIsDark()
    {
        // Windows' app mode: a dark background colour means dark mode.
        var bg = new UISettings().GetColorValue(UIColorType.Background);
        return bg.R + bg.G + bg.B < 384;
    }

    public static SolidColorBrush Brush(Color c) => new(c);
    public static SolidColorBrush Transparent => new(Colors.Transparent);
}
