using System.IO;
using Odd.Commands;
using OddDownloader.Engine.Media;

namespace OddDownloader.Cli;

/// <summary>Where the result goes: a folder, one file under its own name, or a pipe.</summary>
internal sealed record Target(string? Folder, string? File = null, bool Pipe = false)
{
    private static readonly string[] Others = [".ogg", ".aac", ".mov", ".avi", ".wma", ".flv", ".ts"];

    /// <summary>What the end of the name says about the sound, or null for a video.</summary>
    public AudioKind? Audio => Kind<AudioKind>(File);
    public VideoKind? Video => Kind<VideoKind>(File);

    /// <summary>The kind of file that this end stands for.</summary>
    public static T? Kind<T>(string? file) where T : struct, Enum => Path.GetExtension(file) is { Length: > 1 } end && Enum.TryParse<T>(end[1..], true, out var kind) && end[1..].All(char.IsAsciiLetterOrDigit) && !char.IsAsciiDigit(end[1]) && kind.ToString() != "Original" ? kind : null;

    public static Target Read(string? typed)
    {
        if (typed is null) return new Target(Folder: null);
        if (typed == "-") return new Target(Folder: null, Pipe: true);
        var path = Path.GetFullPath(typed);
        if (Path.EndsInDirectorySeparator(typed) || Directory.Exists(path)) return new Target(Path.TrimEndingDirectorySeparator(path));
        if (Kind<AudioKind>(path) is not null || Kind<VideoKind>(path) is not null) return new Target(Path.GetDirectoryName(path), path);
        return Others.Contains(Path.GetExtension(path).ToLowerInvariant())
            ? throw new Mistake($"A file can end in .mp4, .mkv, .webm, .mp3, .m4a, .opus, .flac, or .wav, not in {Path.GetExtension(path)}. For the original sound use --audio original and a folder.")
            : new Target(path);
    }
}
