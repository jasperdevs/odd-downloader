namespace OddDownloader.Engine.Media;

/// <summary>Languages as people write them: "en", "pt-BR", "German", "Deutsch". A table, because the command line has no other names.</summary>
public static class Languages
{
    private static readonly string[] Names =
    [
        "ar Arabic العربية", "bg Bulgarian Български", "bn Bengali বাংলা", "ca Catalan Català", "cs Czech Čeština", "da Danish Dansk", "de German Deutsch", "el Greek Ελληνικά",
        "en English", "es Spanish Español", "et Estonian Eesti", "fa Persian Farsi فارسی", "fi Finnish Suomi", "fil Filipino", "fr French Français", "he Hebrew עברית",
        "hi Hindi हिन्दी", "hr Croatian Hrvatski", "hu Hungarian Magyar", "id Indonesian", "it Italian Italiano", "ja Japanese 日本語", "ko Korean 한국어", "lt Lithuanian Lietuvių",
        "lv Latvian Latviešu", "ms Malay Melayu", "nl Dutch Nederlands", "no Norwegian Norsk", "pl Polish Polski", "pt Portuguese Português", "ro Romanian Română", "ru Russian Русский",
        "sk Slovak Slovenčina", "sl Slovenian Slovenščina", "sr Serbian Српски", "sv Swedish Svenska", "sw Swahili Kiswahili", "ta Tamil தமிழ்", "te Telugu తెలుగు", "th Thai ไทย",
        "tr Turkish Türkçe", "uk Ukrainian Українська", "ur Urdu اردو", "vi Vietnamese", "zh Chinese 中文",
    ];

    private static readonly Dictionary<string, string> Codes = Names.Select(line => line.Split(' '))
        .SelectMany(words => words.Skip(1).Select(name => (name, code: words[0]))).ToDictionary(n => n.name, n => n.code, StringComparer.OrdinalIgnoreCase);

    /// <summary>The code of one language, or null for what is none. A code has 2 or 3 letters, and can go on after a hyphen.</summary>
    public static string? Read(string text)
    {
        text = text.Trim();
        if (Codes.TryGetValue(text, out var code)) return code;
        var parts = text.Split('-');
        return text.Length <= 12 && parts[0].Length is 2 or 3 && parts[0].All(char.IsAsciiLetter) && parts.Skip(1).All(p => p.Length is >= 2 and <= 8 && p.All(char.IsAsciiLetterOrDigit)) ? text : null;
    }

    /// <summary>"en, German" as codes, and what is none of them.</summary>
    public static (IReadOnlyList<string> Codes, IReadOnlyList<string> Unknown) ReadAll(string text)
    {
        var parts = text.Split([',', ' ', ';'], StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries);
        return ([.. parts.Select(Read).OfType<string>().Distinct(StringComparer.OrdinalIgnoreCase).Take(10)], [.. parts.Where(p => Read(p) is null)]);
    }
}
