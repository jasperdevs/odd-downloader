using System.IO;
using Odd.Commands;
using OddDownloader.Engine.Media;

namespace OddDownloader.Cli;

/// <summary>Where the result goes: a folder, one file under its own name, or a pipe.</summary>
internal sealed record Target(string? Folder, string? File = null, bool Pipe = false)
{
    private static readonly string[] Others = [".webm", ".opus", ".ogg", ".aac", ".wav", ".flac", ".mov", ".avi", ".wma"];

    /// <summary>What the end of the name says about the sound, or null for a video.</summary>
    public AudioKind? Audio => Path.GetExtension(File)?.ToLowerInvariant() switch { ".mp3" => AudioKind.Mp3, ".m4a" => AudioKind.M4a, _ => null };

    public static Target Read(string? typed)
    {
        if (typed is null) return new Target(Folder: null);
        if (typed == "-") return new Target(Folder: null, Pipe: true);
        var path = Path.GetFullPath(typed);
        if (Path.EndsInDirectorySeparator(typed) || Directory.Exists(path)) return new Target(Path.TrimEndingDirectorySeparator(path));
        return Path.GetExtension(path).ToLowerInvariant() switch
        {
            ".mp4" or ".mkv" or ".mp3" or ".m4a" => new Target(Path.GetDirectoryName(path), path),
            var other when Others.Contains(other) => throw new Mistake($"A file can end in .mp4, .mkv, .mp3, or .m4a, not in {other}. For the original sound use --audio original and a folder."),
            _ => new Target(path),
        };
    }
}
