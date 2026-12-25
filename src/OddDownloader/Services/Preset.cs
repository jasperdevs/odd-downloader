using OddDownloader.Engine.Media;

namespace OddDownloader.Services;

/// <summary>Choices under a name: "Podcast" is the sound as M4A, in the folder for podcasts.</summary>
public sealed record Preset
{
    public const int Most = 50, LongestName = 60;

    /// <summary>What a command can ask an open window to do with one.</summary>
    public const string Save = "save-preset", Remove = "remove-preset", Use = "use-preset";

    public static void Do(Preferences settings, string what, string name)
    {
        if (what == Save) settings.SavePreset(name);
        else if (settings.FindPreset(name) is not { } one) return;
        else if (what == Remove) settings.Change(s => s.Presets = [.. s.Presets.Where(p => p != one)]);
        else settings.Change(one.PutInto);
    }

    public string Name { get; init; } = "";
    public bool AudioOnly { get; init; }
    public int? MaxHeight { get; init; }
    public bool AnyCodec { get; init; }
    public VideoKind Video { get; init; }
    public bool OnlySubtitles { get; init; }
    public AudioKind Audio { get; init; }
    public int? AudioRate { get; init; }
    public SponsorParts Sponsors { get; init; }
    public string YtDlpOptions { get; init; } = "";

    /// <summary>As in the settings: empty for the Downloads folder.</summary>
    public string Folder { get; init; } = "";

    public static Preset Of(Preferences s, string name) => new()
    {
        Name = name, AudioOnly = s.AudioOnly, MaxHeight = s.MaxHeight, AnyCodec = s.AnyCodec, Video = s.Video, Audio = s.Audio, AudioRate = s.AudioRate,
        Sponsors = s.Sponsors, YtDlpOptions = s.YtDlpOptions, Folder = s.Folder, OnlySubtitles = s.OnlySubtitles,
    };

    public void PutInto(Preferences s) =>
        (s.AudioOnly, s.MaxHeight, s.AnyCodec, s.Video, s.Audio, s.AudioRate, s.Sponsors, s.YtDlpOptions, s.Folder, s.OnlySubtitles) =
        (AudioOnly, MaxHeight, AnyCodec, Video, Audio, AudioRate, Sponsors, YtDlpOptions, Folder, OnlySubtitles);
}
