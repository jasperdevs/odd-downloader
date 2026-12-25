using System.Globalization;
using System.Text;

namespace OddDownloader.Engine.Files;

/// <summary>Makes a file name out of any title, one that Windows, macOS and Linux all take.</summary>
public static class FileNames
{
    /// <summary>Most systems stop at 255 bytes. This leaves room for a number, an extension and a sync program's additions.</summary>
    public const int LongestBytes = 180;

    private static readonly HashSet<string> Reserved = new(StringComparer.OrdinalIgnoreCase)
    {
        "CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$",
        "COM0", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "COM¹", "COM²", "COM³",
        "LPT0", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9", "LPT¹", "LPT²", "LPT³",
    };

    public static string From(string? title, string fallback = "Video", int longestBytes = LongestBytes)
    {
        var name = new StringBuilder();
        var space = false;
        var whole = Whole(title);
        var at = 0;
        foreach (var rune in whole.EnumerateRunes())
        {
            at += rune.Utf16SequenceLength;
            var next = at < whole.Length ? whole[at] : '\0';
            var category = Rune.GetUnicodeCategory(rune);
            if (Rune.IsWhiteSpace(rune) || category is UnicodeCategory.LineSeparator or UnicodeCategory.ParagraphSeparator) { space = true; continue; }
            // Control characters, and the invisible ones that can turn the reading direction around: "gpj.exe" for "exe.jpg".
            if (category is UnicodeCategory.Control or UnicodeCategory.PrivateUse or UnicodeCategory.OtherNotAssigned) continue;
            if (rune.Value is 0x200B or 0x200E or 0x200F or 0x061C or 0xFEFF or >= 0x202A and <= 0x202E or >= 0x2066 and <= 0x2069) continue;
            if (space && name.Length > 0) name.Append(' ');
            space = false;
            switch (rune.Value)
            {
                // "At 5:44" is a time.
                case ':' when name.Length > 0 && char.IsAsciiDigit(name[^1]) && next is >= '0' and <= '9': name.Append('.'); break;
                case ':' : name.Append(" -"); break;
                case '"' : name.Append('\''); break;
                case '/' or '\\' or '|' : name.Append('-'); break;
                case '<' : name.Append('('); break;
                case '>' : name.Append(')'); break;
                case '?' or '*' : break;
                default: name.Append(rune.ToString()); break;
            }
        }

        var text = name.ToString().Replace("  ", " ").Replace(" - -", " -");
        text = Cut(text, longestBytes).Trim(' ', '.', '-');
        if (text.Length == 0) text = fallback.Length > 0 && fallback != title ? From(fallback, "", longestBytes) : "Video";

        var stem = text.Split('.')[0].TrimEnd();
        if (Reserved.Contains(stem)) text = "_" + text;
        return text;
    }

    /// <summary>Accents as one character each. Half characters, which some sites send, become a question mark box.</summary>
    private static string Whole(string? title)
    {
        var text = title ?? "";
        try { return text.Normalize(NormalizationForm.FormC); }
        catch (ArgumentException) { return string.Concat(text.EnumerateRunes().Where(r => r != Rune.ReplacementChar).Select(r => r.ToString())); }
    }

    public static string WithNumber(string name, int number)
    {
        var ending = string.Create(CultureInfo.InvariantCulture, $" ({number})");
        return Cut(name, LongestBytes + 8 - ending.Length).TrimEnd() + ending;
    }

    /// <summary>Cuts between whole characters as people see them, so that no emoji or accent is torn apart.</summary>
    internal static string Cut(string text, int bytes)
    {
        if (Encoding.UTF8.GetByteCount(text) <= bytes) return text;
        var cut = new StringBuilder();
        var used = 0;
        var letters = StringInfo.GetTextElementEnumerator(text);
        while (letters.MoveNext())
        {
            var letter = letters.GetTextElement();
            var size = Encoding.UTF8.GetByteCount(letter);
            if (used + size > bytes - 3) break;
            cut.Append(letter);
            used += size;
        }
        return cut.ToString().TrimEnd() + "…";
    }
}
