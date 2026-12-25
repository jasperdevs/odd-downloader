using System.IO;
using System.Text.RegularExpressions;

namespace OddDownloader.Services;

/// <summary>What each system does in its own way. The rest is in AppSystem.Windows.cs and AppSystem.Desktop.cs.</summary>
internal static partial class AppSystem
{
    /// <summary>What yt-dlp makes. Anything else is shown in its folder and not opened: opening a program would run it.</summary>
    private static readonly HashSet<string> Media = new(StringComparer.OrdinalIgnoreCase)
    {
        ".mp4", ".m4v", ".mkv", ".webm", ".mov", ".avi", ".flv", ".ts", ".3gp", ".mpg", ".mpeg", ".ogv",
        ".mp3", ".m4a", ".opus", ".ogg", ".oga", ".flac", ".wav", ".aac", ".wma", ".mka", ".aiff", ".ac3", ".weba",
    };

    public static void OpenMedia(string path)
    {
        if (Media.Contains(Path.GetExtension(path)))
            Open(path);
        else
            ShowInFolder(path);
    }

    /// <summary>What was copied here. It does not come back in as a new link.</summary>
    public static string? LastCopied { get; private set; }

    /// <summary>Where the person can take it out again. False when one of them stays.</summary>
    public static bool ToTrash(IEnumerable<string> files)
    {
        var all = true;
        foreach (var file in files)
        {
            try { SendToTrash(file); }
            catch (Exception e) { Log.Write("WARN", "trash", "The file stays where it is.", e); }
            all &= !File.Exists(file);
        }
        return all;
    }

    /// <summary>The text of what was dropped: links, text files and the link files of browsers.</summary>
    public static string TextOf(IEnumerable<string> files)
    {
        var all = new List<string>();
        foreach (var file in files.Take(50))
        {
            try
            {
                if (Path.GetExtension(file).ToLowerInvariant() is ".url" or ".webloc" or ".txt" or ".desktop" or ".csv" && new FileInfo(file).Length < 1024 * 1024)
                    all.Add(XmlTag().Replace(File.ReadAllText(file), "\n").Replace("URL=", "\n"));
            }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
        }

        return string.Join('\n', all);
    }

    // A .webloc is XML with the link between two tags.
    [GeneratedRegex(@"</?[a-zA-Z][^<>]*>")]
    private static partial Regex XmlTag();
}
