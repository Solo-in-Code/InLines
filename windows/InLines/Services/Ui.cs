// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Diagnostics;
using System.IO;
using System.Threading;
using System.Threading.Tasks;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.UI.Xaml.Shapes;
using QRCoder;
using Windows.ApplicationModel.DataTransfer;
using Windows.Storage.Pickers;
using Windows.Storage.Streams;

namespace InLines.Services;

/// <summary>
/// The SaveKey look in WinUI, as the Linux app draws it: groups with a heading and a note under it,
/// then a rounded list; orange icon tiles, accent-coloured action rows, green switches, − and +
/// buttons for numbers (built in code, like the Linux app's pages).
/// </summary>
public static class Ui
{
    public const string SymbolFont = "Segoe Fluent Icons,Segoe MDL2 Assets";

    // Segoe Fluent Icons glyphs
    public const string IconLock = "", IconDevices = "", IconSettings = "",
        IconFolder = "", IconHistory = "", IconWarning = "", IconCopy = "",
        IconPaste = "", IconQr = "", IconChevronDown = "", IconChevronUp = "",
        IconDocument = "", IconCode = "", IconShield = "", IconAdd = "",
        IconRemove = "\uE738", IconEdit = "\uE70F", IconCheck = "\uE73E";

    public static FontIcon Icon(string glyph, double size = 16, Brush? brush = null)
    {
        var i = new FontIcon { Glyph = glyph, FontFamily = new FontFamily(SymbolFont), FontSize = size };
        if (brush is not null) i.Foreground = brush;
        return i;
    }

    /// <summary>A rounded tile with a symbol, in the logo's colours.</summary>
    public static Border Tile(string glyph, bool warning = false) => new()
    {
        Width = 32,
        Height = 32,
        CornerRadius = new CornerRadius(8),
        Background = Theme.Brush(warning ? Theme.P.Yellow : Theme.P.Tile),
        VerticalAlignment = VerticalAlignment.Center,
        Child = new FontIcon
        {
            Glyph = glyph,
            FontFamily = new FontFamily(SymbolFont),
            FontSize = 16,
            Foreground = Theme.Brush(warning ? Microsoft.UI.Colors.White : Theme.P.Symbol),
        },
    };

    /// <summary>A coloured dot for a device's state.</summary>
    public static Ellipse Dot(Windows.UI.Color c) => new()
    {
        Width = 10,
        Height = 10,
        Fill = Theme.Brush(c),
        VerticalAlignment = VerticalAlignment.Center,
        Margin = new Thickness(11, 0, 11, 0),
    };

    public static TextBlock Text(string s, bool secondary = false, double size = 14, bool wrap = true, bool bold = false)
    {
        var t = new TextBlock
        {
            Text = s,
            FontSize = size,
            TextWrapping = wrap ? TextWrapping.Wrap : TextWrapping.NoWrap,
            TextTrimming = wrap ? TextTrimming.None : TextTrimming.CharacterEllipsis,
            Foreground = Theme.Brush(secondary ? Theme.P.Secondary : Theme.P.Text),
            IsTextSelectionEnabled = false,
        };
        if (bold) t.FontWeight = FontWeights.SemiBold;
        return t;
    }

    /// <summary>One group, as libadwaita draws it: a heading, a note under it, then a rounded list.</summary>
    public static StackPanel Group(string? title, string? note, params UIElement[] rows)
    {
        var outer = new StackPanel { Spacing = 6, Margin = new Thickness(0, 0, 0, 24) };
        if (title is not null)
        {
            var h = Text(title, size: 15, bold: true);
            h.Margin = new Thickness(4, 0, 0, 0);
            outer.Children.Add(h);
        }
        if (note is not null)
        {
            var n = Text(note, secondary: true, size: 13);
            n.Margin = new Thickness(4, 0, 4, 6);
            outer.Children.Add(n);
        }
        if (rows.Length > 0)
        {
            var list = new StackPanel();
            for (var i = 0; i < rows.Length; i++)
            {
                if (i > 0) list.Children.Add(new Rectangle { Height = 1, Fill = Theme.Brush(Theme.P.Line) });
                list.Children.Add(rows[i]);
            }
            outer.Children.Add(new Border
            {
                CornerRadius = new CornerRadius(18),
                Background = Theme.Brush(Theme.P.Row),
                Child = list,
            });
        }
        return outer;
    }

    /// <summary>A row: something on the left (if any), title and subtitle, something on the right.</summary>
    public static Grid Row(string title, string? subtitle = null, UIElement? prefix = null, UIElement? suffix = null,
        Windows.UI.Color? titleColor = null, bool selectable = false, bool mono = false)
    {
        var g = new Grid { Padding = new Thickness(14, 10, 14, 10), MinHeight = 52, ColumnSpacing = 12 };
        var col = 0;
        if (prefix is FrameworkElement pf)
        {
            g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(32) });
            pf.HorizontalAlignment = HorizontalAlignment.Center;
            pf.VerticalAlignment = VerticalAlignment.Center;
            Grid.SetColumn(pf, col++);
            g.Children.Add(pf);
        }
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        var texts = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Spacing = 2 };
        var t = Text(title);
        if (titleColor is Windows.UI.Color c) t.Foreground = Theme.Brush(c);
        texts.Children.Add(t);
        if (!string.IsNullOrEmpty(subtitle))
        {
            var s = Text(subtitle, secondary: true, size: 12);
            s.IsTextSelectionEnabled = selectable;
            if (mono) s.FontFamily = new FontFamily("Cascadia Mono,Consolas");
            texts.Children.Add(s);
        }
        Grid.SetColumn(texts, col++);
        g.Children.Add(texts);
        if (suffix is FrameworkElement sf)
        {
            g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            sf.VerticalAlignment = VerticalAlignment.Center;
            Grid.SetColumn(sf, col);
            g.Children.Add(sf);
        }
        return g;
    }

    /// <summary>A value under a small title (libadwaita's "property" rows): Device ID, Security…</summary>
    public static Grid Property(string title, string value, UIElement? suffix = null, bool mono = false)
    {
        var g = new Grid { Padding = new Thickness(14, 10, 14, 10), MinHeight = 52, ColumnSpacing = 12 };
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        var texts = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Spacing = 3 };
        texts.Children.Add(Text(title, secondary: true, size: 12));
        var v = Text(value);
        v.IsTextSelectionEnabled = true;
        if (mono) v.FontFamily = new FontFamily("Cascadia Mono,Consolas");
        texts.Children.Add(v);
        g.Children.Add(texts);
        if (suffix is FrameworkElement sf)
        {
            g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            sf.VerticalAlignment = VerticalAlignment.Center;
            Grid.SetColumn(sf, 1);
            g.Children.Add(sf);
        }
        return g;
    }

    /// <summary>A small round button with a symbol, as the − and + of libadwaita's number rows.</summary>
    public static Button RoundButton(string glyph, string tooltip, bool enabled, Action click)
    {
        var b = new Button
        {
            Content = Icon(glyph, 12, Theme.Brush(Theme.P.Text)),
            Width = 34,
            Height = 34,
            Padding = new Thickness(0),
            CornerRadius = new CornerRadius(17),
            BorderThickness = new Thickness(0),
            Background = Theme.Brush(Tint(0x1A)),
            IsEnabled = enabled,
        };
        ToolTipService.SetToolTip(b, tooltip);
        b.Click += (_, _) => click();
        return b;
    }

    /// <summary>
    /// A number with − and + (Versions kept per database). With <paramref name="field"/>, the
    /// number can also be typed (Port), as in the Linux app.
    /// </summary>
    public static StackPanel Stepper(string title, int value, int min, int max, Action<int> changed, TextBox? field = null)
    {
        var p = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, VerticalAlignment = VerticalAlignment.Center };
        if (field is not null)
        {
            if (field.Parent is Panel old) old.Children.Remove(field);
            p.Children.Add(field);
        }
        else
        {
            var t = Text(value.ToString(System.Globalization.CultureInfo.InvariantCulture), wrap: false);
            t.VerticalAlignment = VerticalAlignment.Center;
            t.Margin = new Thickness(0, 0, 4, 0);
            p.Children.Add(t);
        }
        p.Children.Add(RoundButton(IconRemove, title, value > min, () => changed(Math.Max(min, value - 1))));
        p.Children.Add(RoundButton(IconAdd, title, value < max, () => changed(Math.Min(max, value + 1))));
        return p;
    }

    /// <summary>A text box in the row's colours (device name, port), without Windows' box look.</summary>
    public static void Flat(TextBox box)
    {
        box.Background = Theme.Brush(Tint(0x14));
        box.Foreground = Theme.Brush(Theme.P.Text);
        box.BorderThickness = new Thickness(0);
        box.CornerRadius = new CornerRadius(8);
        box.Resources["TextControlBackgroundPointerOver"] = Theme.Brush(Tint(0x1F));
        box.Resources["TextControlBackgroundFocused"] = Theme.Brush(Tint(0x1F));
        box.Resources["TextControlForegroundFocused"] = Theme.Brush(Theme.P.Text);
        box.Resources["TextControlForegroundPointerOver"] = Theme.Brush(Theme.P.Text);
        box.Resources["TextControlBorderBrushFocused"] = Theme.Brush(Theme.P.Accent);
    }

    /// <summary>A drop-down shown as its value and a small arrow (Appearance, Language), as on Linux.</summary>
    public static void Flat(ComboBox box)
    {
        box.Background = Theme.Transparent;
        box.BorderThickness = new Thickness(0);
        box.Foreground = Theme.Brush(Theme.P.Text);
        box.Resources["ComboBoxBackgroundPointerOver"] = Theme.Brush(Tint(0x14));
        box.Resources["ComboBoxBackgroundPressed"] = Theme.Brush(Tint(0x1F));
        box.Resources["ComboBoxBorderBrushPointerOver"] = Theme.Transparent;
        box.Resources["ComboBoxBorderBrushPressed"] = Theme.Transparent;
        box.Resources["ComboBoxForegroundPointerOver"] = Theme.Brush(Theme.P.Text);
    }

    /// <summary>The text colour at a given opacity: the light tints libadwaita uses for buttons.</summary>
    private static Windows.UI.Color Tint(byte alpha)
    {
        var t = Theme.P.Text;
        return Windows.UI.Color.FromArgb(alpha, t.R, t.G, t.B);
    }

    /// <summary>A row that works as a button: accent text, or red for destructive actions.</summary>
    public static Button ActionRow(string title, string? subtitle, string? glyph, Action click, bool destructive = false)
    {
        var color = destructive ? Theme.P.Red : Theme.P.Accent;
        var icon = glyph is null ? null : Icon(glyph, 16, Theme.Brush(color));
        return Clickable(Row(title, subtitle, icon, null, color), click);
    }

    /// <summary>Makes a row react to clicks, keeping its look.</summary>
    public static Button Clickable(UIElement content, Action click)
    {
        var b = new Button
        {
            Content = content,
            HorizontalAlignment = HorizontalAlignment.Stretch,
            HorizontalContentAlignment = HorizontalAlignment.Stretch,
            Padding = new Thickness(0),
            BorderThickness = new Thickness(0),
            Background = Theme.Transparent,
            CornerRadius = new CornerRadius(10),
        };
        b.Click += (_, _) => click();
        return b;
    }

    /// <summary>A small flat icon button in the accent colour.</summary>
    public static Button IconButton(string glyph, string tooltip, Action click)
    {
        var b = new Button
        {
            Content = Icon(glyph, 16, Theme.Brush(Theme.P.Accent)),
            Background = Theme.Transparent,
            BorderThickness = new Thickness(0),
            Padding = new Thickness(8),
        };
        ToolTipService.SetToolTip(b, tooltip);
        b.Click += (_, _) => click();
        return b;
    }

    /// <summary>
    /// A switch in SaveKey's colours: green with a white knob when on, grey with a white knob
    /// when off, as on Linux, the Mac and the phones. Set on the switch itself: WinUI's own
    /// switch takes the accent colour otherwise.
    /// </summary>
    public static ToggleSwitch Switch(bool on, Action<bool> changed)
    {
        var s = new ToggleSwitch { IsOn = on, OnContent = "", OffContent = "", MinWidth = 0 };
        var green = Theme.P.Green;
        var white = Microsoft.UI.Colors.White;
        void Set(string key, Windows.UI.Color c) => s.Resources[key] = Theme.Brush(c);
        foreach (var state in new[] { "", "PointerOver", "Pressed" })
        {
            Set("ToggleSwitchFillOn" + state, green);
            Set("ToggleSwitchStrokeOn" + state, green);
            Set("ToggleSwitchKnobFillOn" + state, white);
            Set("ToggleSwitchFillOff" + state, Tint(state == "" ? (byte)0x33 : (byte)0x40));
            Set("ToggleSwitchStrokeOff" + state, Microsoft.UI.Colors.Transparent);
            Set("ToggleSwitchKnobFillOff" + state, white);
        }
        s.Toggled += (_, _) => changed(s.IsOn);
        return s;
    }

    /// <summary>A wide rounded button with a bold title and a small line under it (New vault).</summary>
    public static Button TwoLineButton(string title, string subtitle, bool suggested, Action click)
    {
        var fg = suggested ? Microsoft.UI.Colors.White : Theme.P.Text;
        var t = new TextBlock
        {
            Text = title, FontSize = 14, FontWeight = FontWeights.SemiBold,
            Foreground = Theme.Brush(fg), TextAlignment = TextAlignment.Center,
            TextTrimming = TextTrimming.CharacterEllipsis,
        };
        var st = new TextBlock
        {
            Text = subtitle, FontSize = 12, Opacity = 0.85,
            Foreground = Theme.Brush(fg), TextAlignment = TextAlignment.Center,
            TextTrimming = TextTrimming.CharacterEllipsis,
        };
        var text = new StackPanel { Spacing = 2, VerticalAlignment = VerticalAlignment.Center };
        text.Children.Add(t);
        text.Children.Add(st);
        var bg = suggested ? Theme.P.Accent : Tint(0x1A);
        var b = new Button
        {
            Content = text,
            HorizontalAlignment = HorizontalAlignment.Stretch,
            HorizontalContentAlignment = HorizontalAlignment.Stretch,
            VerticalContentAlignment = VerticalAlignment.Center,
            MinHeight = 58,
            Padding = new Thickness(18, 10, 18, 10),
            CornerRadius = new CornerRadius(18),
            BorderThickness = new Thickness(0),
            Background = Theme.Brush(bg),
            Foreground = Theme.Brush(fg),
        };
        // Keep the colours when the pointer is over it or it is pressed.
        var hover = suggested ? Windows.UI.Color.FromArgb(0xFF, (byte)(bg.R * 0.9), (byte)(bg.G * 0.9), (byte)(bg.B * 0.9)) : Tint(0x26);
        b.Resources["ButtonBackgroundPointerOver"] = Theme.Brush(hover);
        b.Resources["ButtonBackgroundPressed"] = Theme.Brush(hover);
        b.Resources["ButtonForegroundPointerOver"] = Theme.Brush(fg);
        b.Resources["ButtonForegroundPressed"] = Theme.Brush(fg);
        b.Click += (_, _) => click();
        return b;
    }

    // ------------------------------------------------------------------ dialogs

    private static readonly SemaphoreSlim DialogGate = new(1, 1);

    /// <summary>Shows a dialog; one at a time (WinUI allows only one open).</summary>
    public static async Task<ContentDialogResult> ShowAsync(ContentDialog d, XamlRoot root)
    {
        await DialogGate.WaitAsync();
        try
        {
            d.XamlRoot = root;
            d.RequestedTheme = Theme.Element;
            d.Style = (Style)Application.Current.Resources["DefaultContentDialogStyle"];
            return await d.ShowAsync();
        }
        finally { DialogGate.Release(); }
    }

    public static ContentDialog Dialog(string title, object? content, string? primary, string? secondary, string close,
        bool destructive = false)
    {
        var d = new ContentDialog
        {
            Title = title,
            Content = content is string s ? Text(s) : content,
            CloseButtonText = close,
            DefaultButton = ContentDialogButton.Primary,
        };
        if (primary is not null) d.PrimaryButtonText = primary;
        if (secondary is not null) d.SecondaryButtonText = secondary;
        if (destructive)
        {
            d.DefaultButton = ContentDialogButton.Close;
            var red = new Style(typeof(Button));
            red.Setters.Add(new Setter(Control.ForegroundProperty, Theme.Brush(Theme.P.Red)));
            d.PrimaryButtonStyle = red;
        }
        return d;
    }

    // ------------------------------------------------------------------ system

    public static async Task<string?> PickFolderAsync(Window window)
    {
        var picker = new FolderPicker { SuggestedStartLocation = PickerLocationId.DocumentsLibrary };
        picker.FileTypeFilter.Add("*");
        WinRT.Interop.InitializeWithWindow.Initialize(picker, WinRT.Interop.WindowNative.GetWindowHandle(window));
        var folder = await picker.PickSingleFolderAsync();
        return folder?.Path;
    }

    public static void Copy(string text)
    {
        var p = new DataPackage();
        p.SetText(text);
        Clipboard.SetContent(p);
    }

    public static void OpenFolder(string path)
    {
        try { Process.Start(new ProcessStartInfo("explorer.exe", $"\"{path}\"") { UseShellExecute = true }); }
        catch (Exception) { }
    }

    public static void OpenLink(string url)
    {
        try { Process.Start(new ProcessStartInfo(url) { UseShellExecute = true }); }
        catch (Exception) { }
    }

    public static async Task<Image> QrImageAsync(string text)
    {
        using var gen = new QRCodeGenerator();
        using var data = gen.CreateQrCode(text, QRCodeGenerator.ECCLevel.M);
        var png = new PngByteQRCode(data).GetGraphic(8);
        var stream = new InMemoryRandomAccessStream();
        using (var writer = new DataWriter(stream.GetOutputStreamAt(0)))
        {
            writer.WriteBytes(png);
            await writer.StoreAsync();
            await writer.FlushAsync();
            writer.DetachStream();
        }
        stream.Seek(0);
        var bmp = new BitmapImage();
        await bmp.SetSourceAsync(stream);
        return new Image { Source = bmp, Width = 240, Height = 240 };
    }

    public static string Size(ulong bytes)
    {
        string[] u = { "B", "KB", "MB", "GB" };
        double v = bytes; var i = 0;
        while (v >= 1024 && i < u.Length - 1) { v /= 1024; i++; }
        return $"{v:0.#} {u[i]}";
    }

    public static string Time(long ms) =>
        DateTimeOffset.FromUnixTimeMilliseconds(ms).ToLocalTime().ToString("yyyy-MM-dd HH:mm");

    public static bool Exists(string path) => Directory.Exists(path);
}
