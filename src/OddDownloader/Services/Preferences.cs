using System.IO;
using System.Text.Json;
using System.Text.Json.Serialization;
using OddDownloader.Engine;
using OddDownloader.Engine.Files;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Services;

/// <summary>OddSnap's sound packs under their names there, without those that are made for taking pictures.</summary>
public enum SoundChoice { Default, Soft, Retro, Chime, Pop, Click, Arcade, Off }

/// <summary>What the person chose. Saved as soon as it changes.</summary>
public sealed class Preferences
{
    // What a new download starts with: the last thing that was chosen.
    public bool AudioOnly { get; set; }
    public int? MaxHeight { get; set; }
    public bool AnyCodec { get; set; }
    public VideoKind Video { get; set; }
    public AudioKind Audio { get; set; } = AudioKind.Mp3;

    /// <summary>Kilobits per second, or null for the best.</summary>
    public int? AudioRate { get; set; }

    /// <summary>No video, only its words as files. The sound has none, so this only counts for a video.</summary>
    public bool OnlySubtitles { get; set; }

    /// <summary>New downloads wait until then. Once it has passed, it counts no more.</summary>
    public DateTimeOffset? StartAt { get; set; }

    /// <summary>A link that comes in is downloaded at once, with the choices above.</summary>
    public bool Auto { get; set; } = true;

    /// <summary>The page has a box for many links instead of one.</summary>
    public bool ManyLinks { get; set; }

    /// <summary>A link that is copied anywhere comes in by itself.</summary>
    public bool NoticeLinks { get; set; }

    /// <summary>One of those that <see cref="YtDlpArgs.Searches"/> has.</summary>
    public string SearchSite { get; set; } = "youtube";
    public IReadOnlyList<Preset> Presets { get; set; } = [];

    /// <summary>Empty for the Downloads folder of the system.</summary>
    public string Folder { get; set; } = "";
    public bool ListFolders { get; set; } = true;
    public bool Details { get; set; } = true;
    public bool Chapters { get; set; } = true;
    public bool Cover { get; set; } = true;
    public bool Subtitles { get; set; }
    public string SubtitleLanguages { get; set; } = "en";
    public bool SubtitleFiles { get; set; }
    public bool AutoSubtitles { get; set; }
    public SponsorParts Sponsors { get; set; }

    /// <summary>A short code such as "es", or empty for the original.</summary>
    public string SoundLanguage { get; set; } = "";

    /// <summary>See <see cref="NamePattern"/>.</summary>
    public string FileNames { get; set; } = NamePattern.Usual;

    /// <summary>As they were typed. See <see cref="PassedOn"/>.</summary>
    public string YtDlpOptions { get; set; } = "";

    public int AtOnce { get; set; } = 2;
    public long? SpeedLimit { get; set; }

    /// <summary>Null until the person turns it on, and has read what it means.</summary>
    public string? SignInBrowser { get; set; }
    public bool DailyWhenNeeded { get; set; } = true;

    public double UiScale { get; set; } = 1;
    public bool NoAnimations { get; set; }
    public bool KeepRunning { get; set; } = true;
    public bool TellWhenDone { get; set; } = true;
    public SoundChoice Sounds { get; set; } = SoundChoice.Default;
    public bool CheckForUpdates { get; set; } = true;
    public bool ShowNews { get; set; } = true;
    public string LastNewsSeen { get; set; } = "";

    /// <summary>The first start was seen. Files from before there was one do not say so, and belong to somebody who knows the app.</summary>
    public bool Welcomed { get; set; } = true;

    /// <summary>Somebody has said yes to the helpers. Until then nothing is loaded.</summary>
    public bool GetHelpers { get; set; }

    /// <summary>Whether "odddownloader" works in every terminal. Null as long as nobody has decided: then setup turns it on.</summary>
    public bool? Terminal { get; set; }

    [JsonIgnore] public string RealFolder => Folder.Length > 0 ? Folder : AppFolders.Downloads;
    [JsonIgnore] public bool IsNewHere { get; private set; }

    public event Action? Changed;

    private string _path = "";

    public static Preferences Load(string dataFolder)
    {
        var path = Path.Combine(dataFolder, "settings.json");
        Preferences? read = null;
        bool isNew = !File.Exists(path);
        try
        {
            if (!isNew)
                read = JsonSerializer.Deserialize(File.ReadAllText(path), PreferencesJson.Default.Preferences);
        }
        catch (Exception e) when (e is JsonException or IOException or UnauthorizedAccessException or NotSupportedException)
        {
            Log.Write("WARN", "settings", "The settings could not be read. They start again.", e);
            try { File.Copy(path, path + ".broken", overwrite: true); } catch (Exception f) when (f is IOException or UnauthorizedAccessException) { }
        }

        read ??= new Preferences { Welcomed = !isNew };
        read._path = path;
        read.IsNewHere = isNew;
        read.PutRight();
        return read;
    }

    /// <summary>Changes something and saves it.</summary>
    public void Change(Action<Preferences> change)
    {
        change(this);
        PutRight();
        try { SafeFile.WriteText(_path, JsonSerializer.Serialize(this, PreferencesJson.Default.Preferences)); }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { Log.Write("ERROR", "settings", "The settings could not be saved.", e); }
        Changed?.Invoke();
    }

    /// <summary>A file that was edited by hand must not stop the app.</summary>
    private void PutRight()
    {
        AtOnce = Math.Clamp(AtOnce, 1, 10);
        UiScale = double.IsFinite(UiScale) ? Math.Clamp(UiScale, 0.8, 1.4) : 1;
        if (SpeedLimit is <= 0) SpeedLimit = null;
        if (MaxHeight is <= 0) MaxHeight = null;
        if (!Enum.IsDefined(Audio)) Audio = AudioKind.Mp3;
        if (!Enum.IsDefined(Video)) Video = VideoKind.Mp4;
        if (!Enum.IsDefined(Sounds)) Sounds = SoundChoice.Default;
        if (!Enum.IsDefined(Sponsors)) Sponsors = SponsorParts.Keep;
        if (AudioRate is < 32 or > 512) AudioRate = null;
        if (SearchSite is null || !YtDlpArgs.Searches.ContainsKey(SearchSite)) SearchSite = "youtube";
        Presets = [.. (Presets ?? []).Where(p => p is { Name.Length: > 0 }).DistinctBy(p => p.Name, StringComparer.CurrentCultureIgnoreCase).Take(Preset.Most)];
        YtDlpOptions ??= "";
        SoundLanguage = SoundLanguage is { Length: > 0 } code && Languages(code) is [{ } only] && only == code ? code : "";
        if (FileNames is null || NamePattern.Check(FileNames) is not null) FileNames = NamePattern.Usual;
        if (SignInBrowser is not null && !YtDlpSetup.Browsers.Contains(SignInBrowser)) SignInBrowser = null;
        Folder ??= "";
        SubtitleLanguages ??= "en";
        LastNewsSeen ??= "";
        if (Folder.Length > 0 && !Path.IsPathFullyQualified(Folder)) Folder = "";
    }

    public EngineOptions ToOptions() => new()
    {
        Folder = RealFolder,
        AtOnce = AtOnce,
        SpeedLimit = SpeedLimit,
        Details = Details,
        Chapters = Chapters,
        Cover = Cover,
        Subtitles = Subtitles,
        SubtitleLanguages = Languages(SubtitleLanguages),
        SubtitleFiles = SubtitleFiles,
        AutoSubtitles = AutoSubtitles,
        Sponsors = Sponsors,
        SoundLanguage = SoundLanguage,
        More = PassedOn.TryRead(YtDlpOptions, out var more, out _) ? more : [],
        Names = FileNames,
        ListFolders = ListFolders,
        SignInBrowser = SignInBrowser,
        DailyWhenNeeded = DailyWhenNeeded,
    };

    /// <summary>What a new download starts with.</summary>
    public DownloadChoice ToChoice() => new() { AudioOnly = AudioOnly, OnlySubtitles = OnlySubtitles && !AudioOnly, MaxHeight = MaxHeight, AnyCodec = MaxHeight is null && (AnyCodec || Video != VideoKind.Mp4), Video = Video, Audio = Audio, AudioRate = AudioRate };

    /// <summary>Keeps the choices of now under this name. One that has it already is replaced.</summary>
    public void SavePreset(string name) => Change(s => s.Presets = [.. s.Presets.Where(p => !p.Name.Equals(name, StringComparison.CurrentCultureIgnoreCase)), Preset.Of(s, name)]);

    public Preset? FindPreset(string name) => Presets.FirstOrDefault(p => p.Name.Equals(name, StringComparison.CurrentCultureIgnoreCase));

    /// <summary>"en, German" as a list of codes. Only what can be a language.</summary>
    internal static IReadOnlyList<string> Languages(string text)
    {
        var codes = Engine.Media.Languages.ReadAll(text).Codes;
        return codes.Count > 0 ? codes : ["en"];
    }
}

[JsonSourceGenerationOptions(WriteIndented = true, PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase, UseStringEnumConverter = true, DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull)]
[JsonSerializable(typeof(Preferences))]
internal sealed partial class PreferencesJson : JsonSerializerContext;
