using System.IO;
using System.Text.Json;
using System.Text.Json.Serialization;
using OddDownloader.Engine;
using OddDownloader.Engine.Files;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Services;

/// <summary>What the person chose. Saved as soon as it changes.</summary>
public sealed class Preferences
{
    // What a new download starts with: the last thing that was chosen.
    public bool AudioOnly { get; set; }
    public int? MaxHeight { get; set; }
    public bool AnyCodec { get; set; }
    public AudioKind Audio { get; set; } = AudioKind.Mp3;

    /// <summary>Empty for the Downloads folder of the system.</summary>
    public string Folder { get; set; } = "";
    public bool ListFolders { get; set; } = true;
    public bool Details { get; set; } = true;
    public bool Chapters { get; set; } = true;
    public bool Cover { get; set; } = true;
    public bool Subtitles { get; set; }
    public string SubtitleLanguages { get; set; } = "en";

    public int AtOnce { get; set; } = 2;
    public long? SpeedLimit { get; set; }

    /// <summary>Null until the person turns it on, and has read what it means.</summary>
    public string? SignInBrowser { get; set; }
    public bool DailyWhenNeeded { get; set; } = true;

    public double UiScale { get; set; } = 1;
    public bool NoAnimations { get; set; }
    public bool KeepRunning { get; set; } = true;
    public bool TellWhenDone { get; set; } = true;
    public bool CheckForUpdates { get; set; } = true;
    public bool ShowNews { get; set; } = true;
    public string LastNewsSeen { get; set; } = "";
    public bool IsSetUp { get; set; }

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

        read ??= new Preferences();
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
        ListFolders = ListFolders,
        SignInBrowser = SignInBrowser,
        DailyWhenNeeded = DailyWhenNeeded,
    };

    /// <summary>"en, de" as a list. Only what can be the code of a language.</summary>
    internal static IReadOnlyList<string> Languages(string text)
    {
        var codes = text.Split([',', ' ', ';'], StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)
            .Where(code => code.Length is >= 2 and <= 12 && code.All(c => char.IsAsciiLetterOrDigit(c) || c == '-')).Distinct(StringComparer.OrdinalIgnoreCase).Take(10).ToList();
        return codes.Count > 0 ? codes : ["en"];
    }
}

[JsonSourceGenerationOptions(WriteIndented = true, PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase, UseStringEnumConverter = true, DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull)]
[JsonSerializable(typeof(Preferences))]
internal sealed partial class PreferencesJson : JsonSerializerContext;
