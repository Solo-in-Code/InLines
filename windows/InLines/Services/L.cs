// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Globalization;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

namespace InLines.Services;

/// <summary>
/// Translations, from the table that i18n/make_strings.py writes (Generated/Strings.cs).
/// Texts are looked up by their English wording: <c>L.Tr("New vault")</c>. Placeholders are
/// written as on Android (<c>%1$s</c>, <c>%1$d</c>) and filled by <see cref="Trf"/>.
/// The language is Settings › Language, or Windows' display language.
/// </summary>
public static class L
{
    private static int? _lang;

    /// <summary>The codes InLines is translated into, English first.</summary>
    public static string[] Supported => new[] { "en" }.Concat(Strings.Langs).ToArray();

    /// <summary>The language in use: the chosen one (null: Windows' language).</summary>
    public static void Use(string? chosen) => _lang = Pick(chosen);

    /// <summary>The language in use, as a code ("en", "pt-BR"…).</summary>
    public static string Current => _lang is int i ? Strings.Langs[i] : "en";

    public static string DisplayName(string code) => code switch
    {
        "en" => "English",
        "de" => "Deutsch",
        "es" => "Español",
        "fr" => "Français",
        "it" => "Italiano",
        "nb" => "Norsk bokmål",
        "nn" => "Norsk nynorsk",
        "pt-BR" => "Português (Brasil)",
        "pt-PT" => "Português (Portugal)",
        _ => code,
    };

    private static int? Pick(string? chosen)
    {
        var wanted = new[] { chosen, CultureInfo.CurrentUICulture.Name }.Where(w => !string.IsNullOrEmpty(w));
        foreach (var w in wanted)
        {
            if (w!.Equals("en", StringComparison.OrdinalIgnoreCase) || w.StartsWith("en-", StringComparison.OrdinalIgnoreCase))
                return null;
            var exact = Array.FindIndex(Strings.Langs, l => l.Equals(w, StringComparison.OrdinalIgnoreCase));
            if (exact >= 0) return exact;
            var code = w.Split('-')[0].ToLowerInvariant() switch
            {
                "pt" => "pt-PT",
                "no" => "nb",
                var other => other,
            };
            var i = Array.IndexOf(Strings.Langs, code);
            if (i >= 0) return i;
        }
        return null;
    }

    /// <summary>The text in the app's language (English if it has no translation).</summary>
    public static string Tr(string en) =>
        _lang is int i && Strings.Texts.TryGetValue(en, out var t) ? t[i] : en;

    /// <summary><see cref="Tr"/>, then fill %1$s, %2$d… (or %s, %d in order) with <paramref name="args"/>.</summary>
    public static string Trf(string en, params object[] args) => Fill(Tr(en), args);

    /// <summary>"1 device" or "3 devices": <paramref name="other"/> is the English plural with %d.</summary>
    public static string Trn(string one, string other, long n)
    {
        var (o, t) = _lang is int i && Strings.Plurals.TryGetValue(other, out var p) ? p[i] : (one, other);
        // French and Brazilian Portuguese use the singular for 0 and 1.
        var singular = Current is "fr" or "pt-BR" ? n <= 1 : n == 1;
        return Fill(singular ? o : t, new object[] { n });
    }

    private static readonly Regex Placeholder = new(@"%(?:(\d+)\$)?([sd])", RegexOptions.Compiled);

    private static string Fill(string text, object[] args)
    {
        var next = 0;
        return Placeholder.Replace(text, m =>
        {
            var index = m.Groups[1].Success ? int.Parse(m.Groups[1].Value, CultureInfo.InvariantCulture) - 1 : next++;
            return index >= 0 && index < args.Length ? Convert.ToString(args[index], CultureInfo.CurrentCulture) ?? "" : m.Value;
        });
    }
}
