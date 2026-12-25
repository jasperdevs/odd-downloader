using System.Globalization;
using System.Text.RegularExpressions;

namespace OddDownloader.Engine.Files;

/// <summary>What the name of a file can be made of.</summary>
public sealed record NameParts
{
    public string Title { get; init; } = "";
    public string Author { get; init; } = "";

    /// <summary>The day it was put on the site, as 20261224, or empty.</summary>
    public string Date { get; init; } = "";
    public string Site { get; init; } = "";
    public string Id { get; init; } = "";
    public string Quality { get; init; } = "";
    public string Playlist { get; init; } = "";

    /// <summary>Its place in the playlist with zeros in front, or empty.</summary>
    public string Number { get; init; } = "";
}

/// <summary>
/// How files are named: "{author} - {title}". A "/" makes a folder. What a video does not have is left out, with the
/// line or the brackets around it.
/// </summary>
public static partial class NamePattern
{
    public const string Usual = "{title}";
    public const int Longest = 200;

    /// <summary>What can be in the braces.</summary>
    public static readonly string[] Names = ["title", "author", "date", "site", "quality", "id", "number", "playlist"];

    [GeneratedRegex(@"\{([^{}]*)\}")]
    private static partial Regex Part();

    [GeneratedRegex(@"\(\s*\)|\[\s*\]")]
    private static partial Regex EmptyBrackets();

    [GeneratedRegex(@"^(?:\s*[-_.,]\s+)+|(?:\s+[-_,]\s*)+$")]
    private static partial Regex LooseEnds();

    [GeneratedRegex(@"(?<=\s-)(?:\s+-)+(?=\s)")]
    private static partial Regex DoubleLines();

    /// <summary>What is wrong with a pattern, as a sentence, or null.</summary>
    public static string? Check(string pattern)
    {
        if (string.IsNullOrWhiteSpace(pattern)) return "The name needs something in it, such as {title}.";
        if (pattern.Length > Longest) return "This is too long for a name.";
        foreach (Match part in Part().Matches(pattern))
            if (Array.IndexOf(Names, part.Groups[1].Value.Trim().ToLowerInvariant()) < 0) return $"There is no {part.Value}.";
        if (Part().Replace(pattern, "").IndexOfAny(['{', '}']) >= 0) return "A { needs a } after it.";
        // Without one of these, every file has the same name.
        return pattern.Contains("{title}", StringComparison.OrdinalIgnoreCase) || pattern.Contains("{id}", StringComparison.OrdinalIgnoreCase) ? null : "The name needs {title} or {id} in it.";
    }

    public static bool Uses(string pattern, string name) => pattern.Contains("{" + name + "}", StringComparison.OrdinalIgnoreCase);

    /// <summary>The folders below the one that was chosen, and the name without its end.</summary>
    public static (IReadOnlyList<string> Folders, string Name) Make(string pattern, NameParts parts)
    {
        if (Check(pattern) is not null) pattern = Usual;
        var pieces = pattern.Split('/', '\\').Select(piece => Fill(piece, parts)).ToList();
        var name = FileNames.From(pieces[^1], parts.Title.Length > 0 ? parts.Title : parts.Id);
        return ([.. pieces.Take(pieces.Count - 1).Where(p => p.Length > 0).Take(6).Select(p => FileNames.From(p, "Videos", 100))], name);
    }

    private static string Fill(string piece, NameParts parts)
    {
        var text = Part().Replace(piece, part => part.Groups[1].Value.Trim().ToLowerInvariant() switch
        {
            "title" => parts.Title.Length > 0 ? parts.Title : parts.Id,
            "author" => parts.Author,
            "date" => Day(parts.Date),
            "site" => parts.Site,
            "quality" => parts.Quality,
            "id" => parts.Id,
            "number" => parts.Number,
            _ => parts.Playlist,
        });
        text = EmptyBrackets().Replace(text, "");
        text = DoubleLines().Replace(text, "");
        return LooseEnds().Replace(text, "").Trim();
    }

    private static string Day(string date) =>
        DateOnly.TryParseExact(date, "yyyyMMdd", CultureInfo.InvariantCulture, DateTimeStyles.None, out var day) ? day.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture) : "";
}
