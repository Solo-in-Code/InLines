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
/// The SaveKey look in WinUI: grouped rounded lists with a small heading and a note under them,
/// orange icon tiles, accent-coloured action rows (built in code, like the Linux app's pages).
/// </summary>
public static class Ui
{
    public const string SymbolFont = "Segoe Fluent Icons,Segoe MDL2 Assets";

    // Segoe Fluent Icons glyphs
    public const string IconLock = "", IconDevices = "", IconSettings = "",
        IconFolder = "", IconHistory = "", IconWarning = "", IconCopy = "",
        IconPaste = "", IconQr = "", IconChevronDown = "", IconChevronUp = "",
        IconDocument = "", IconCode = "", IconShield = "", IconAdd = "";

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

    /// <summary>One group: a heading, a rounded list of rows, a note under it.</summary>
    public static StackPanel Group(string? title, string? note, params UIElement[] rows)
    {
        var outer = new StackPanel { Spacing = 6, Margin = new Thickness(0, 0, 0, 22) };
        if (title is not null)
        {
            var h = Text(title.ToUpper(System.Globalization.CultureInfo.CurrentCulture), secondary: true, size: 12);
            h.Margin = new Thickness(14, 0, 0, 0);
            h.CharacterSpacing = 40;
            outer.Children.Add(h);
        }
        if (rows.Length > 0)
        {
            var list = new StackPanel();
            for (var i = 0; i < rows.Length; i++)
            {
                if (i > 0)
                    list.Children.Add(new Rectangle { Height = 1, Fill = Theme.Brush(Theme.P.Line), Margin = new Thickness(54, 0, 0, 0) });
                list.Children.Add(rows[i]);
            }
            outer.Children.Add(new Border
            {
                CornerRadius = new CornerRadius(10),
                Background = Theme.Brush(Theme.P.Row),
                Child = list,
            });
        }
        if (note is not null)
        {
            var n = Text(note, secondary: true, size: 12);
            n.Margin = new Thickness(14, 0, 14, 0);
            outer.Children.Add(n);
        }
        return outer;
    }

    /// <summary>A row: something on the left, title and subtitle, something on the right.</summary>
    public static Grid Row(string title, string? subtitle = null, UIElement? prefix = null, UIElement? suffix = null,
        Windows.UI.Color? titleColor = null, bool selectable = false, bool mono = false)
    {
        var g = new Grid { Padding = new Thickness(12, 9, 12, 9), MinHeight = 48, ColumnSpacing = 10 };
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(32) });
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        if (prefix is FrameworkElement pf)
        {
            pf.HorizontalAlignment = HorizontalAlignment.Center;
            pf.VerticalAlignment = VerticalAlignment.Center;
            Grid.SetColumn(pf, 0);
            g.Children.Add(pf);
        }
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
        Grid.SetColumn(texts, 1);
        g.Children.Add(texts);
        if (suffix is FrameworkElement sf)
        {
            sf.VerticalAlignment = VerticalAlignment.Center;
            Grid.SetColumn(sf, 2);
            g.Children.Add(sf);
        }
        return g;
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

    public static ToggleSwitch Switch(bool on, Action<bool> changed)
    {
        var s = new ToggleSwitch { IsOn = on, OnContent = "", OffContent = "", MinWidth = 0 };
        s.Toggled += (_, _) => changed(s.IsOn);
        return s;
    }

    /// <summary>A wide rounded button with a bold title and a small line under it.</summary>
    public static Button TwoLineButton(string title, string subtitle, bool suggested, Action click)
    {
        var text = new StackPanel { Spacing = 2, HorizontalAlignment = HorizontalAlignment.Center };
        var t = Text(title, bold: true);
        var s = Text(subtitle, size: 12);
        t.HorizontalAlignment = s.HorizontalAlignment = HorizontalAlignment.Center;
        t.TextAlignment = s.TextAlignment = TextAlignment.Center;
        if (suggested)
        {
            t.Foreground = s.Foreground = Theme.Brush(Microsoft.UI.Colors.White);
        }
        else
        {
            t.Foreground = Theme.Brush(Theme.P.Accent);
            s.Foreground = Theme.Brush(Theme.P.Secondary);
        }
        var b = new Button
        {
            Content = text,
            HorizontalAlignment = HorizontalAlignment.Stretch,
            Padding = new Thickness(12, 10, 12, 10),
            CornerRadius = new CornerRadius(10),
            BorderThickness = new Thickness(0),
            Background = Theme.Brush(suggested ? Theme.P.Accent : Theme.P.Row),
        };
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
