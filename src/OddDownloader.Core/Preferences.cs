using System.Buffers;
using System.Text;
using System.Text.Json;
using OddDownloader.Engine;
using OddDownloader.Engine.Media;

namespace OddDownloader.Services;

/// <summary>OddSnap's sound packs under their names there, without those that are made for taking pictures.</summary>
public enum SoundChoice { Default, Soft, Retro, Chime, Pop, Click, Arcade, Off }

/// <summary>
/// What the person chose, as the window reads and changes it. It is kept, checked and saved in Rust, where the command
/// line can change it too. This is a copy for reading, because a page of settings looks at all of it.
/// </summary>
public sealed class Preferences
{
    // What a new download starts with: the last thing that was chosen.
    public bool AudioOnly { get; set; }
    public int? MaxHeight { get; set; }
    public bool AnyCodec { get; set; }
    public VideoKind Video { get; set; }
    public AudioKind Audio { get; set; }

    /// <summary>Kilobits per second, or null for the best.</summary>
    public int? AudioRate { get; set; }

    /// <summary>No video, only its words as files. The sound has none, so this only counts for a video.</summary>
    public bool OnlySubtitles { get; set; }

    /// <summary>New downloads wait until then. Once it has passed, it counts no more.</summary>
    public DateTimeOffset? StartAt { get; set; }

    /// <summary>A link that comes in is downloaded at once, with the choices above.</summary>
    public bool Auto { get; set; }

    /// <summary>The page has a box for many links instead of one.</summary>
    public bool ManyLinks { get; set; }

    /// <summary>A link that is copied anywhere comes in by itself.</summary>
    public bool NoticeLinks { get; set; }
    public string SearchSite { get; set; } = "";

    /// <summary>Changed with <see cref="SavePreset"/> and those of <see cref="Preset"/>.</summary>
    public IReadOnlyList<Preset> Presets { get; private set; } = [];

    /// <summary>Empty for the Downloads folder of the system.</summary>
    public string Folder { get; set; } = "";
    public bool ListFolders { get; set; }
    public bool Details { get; set; }
    public bool Chapters { get; set; }
    public bool Cover { get; set; }
    public bool Subtitles { get; set; }
    public string SubtitleLanguages { get; set; } = "";
    public bool SubtitleFiles { get; set; }
    public bool AutoSubtitles { get; set; }
    public SponsorParts Sponsors { get; set; }

    /// <summary>A short code such as "es", or empty for the original.</summary>
    public string SoundLanguage { get; set; } = "";
    public string FileNames { get; set; } = "";

    /// <summary>As they were typed.</summary>
    public string YtDlpOptions { get; set; } = "";
    public int AtOnce { get; set; }
    public long? SpeedLimit { get; set; }

    /// <summary>Null until the person turns it on, and has read what it means.</summary>
    public string? SignInBrowser { get; set; }
    public bool DailyWhenNeeded { get; set; }
    public double UiScale { get; set; }
    public bool NoAnimations { get; set; }
    public bool KeepRunning { get; set; }
    public bool TellWhenDone { get; set; }
    public SoundChoice Sounds { get; set; }
    public bool CheckForUpdates { get; set; }
    public bool ShowNews { get; set; }
    public string LastNewsSeen { get; set; } = "";

    /// <summary>The first start was seen.</summary>
    public bool Welcomed { get; set; }

    /// <summary>Somebody has said yes to the helpers. Until then nothing is loaded.</summary>
    public bool GetHelpers { get; set; }

    /// <summary>Whether "odddownloader" works in every terminal. Null as long as nobody has decided.</summary>
    public bool? Terminal { get; set; }

    /// <summary>All that is saved, by its name in the file. The presets have a way of their own.</summary>
    private void Each(IVisitor v)
    {
        AudioOnly = v.Yes("audioOnly", AudioOnly);
        MaxHeight = (int?)v.Number("maxHeight", MaxHeight);
        AnyCodec = v.Yes("anyCodec", AnyCodec);
        Video = v.Name("video", Video);
        Audio = v.Name("audio", Audio);
        AudioRate = (int?)v.Number("audioRate", AudioRate);
        OnlySubtitles = v.Yes("onlySubtitles", OnlySubtitles);
        StartAt = v.Time("startAt", StartAt);
        Auto = v.Yes("auto", Auto);
        ManyLinks = v.Yes("manyLinks", ManyLinks);
        NoticeLinks = v.Yes("noticeLinks", NoticeLinks);
        SearchSite = v.Text("searchSite", SearchSite) ?? "";
        Folder = v.Text("folder", Folder) ?? "";
        ListFolders = v.Yes("listFolders", ListFolders);
        Details = v.Yes("details", Details);
        Chapters = v.Yes("chapters", Chapters);
        Cover = v.Yes("cover", Cover);
        Subtitles = v.Yes("subtitles", Subtitles);
        SubtitleLanguages = v.Text("subtitleLanguages", SubtitleLanguages) ?? "";
        SubtitleFiles = v.Yes("subtitleFiles", SubtitleFiles);
        AutoSubtitles = v.Yes("autoSubtitles", AutoSubtitles);
        Sponsors = v.Name("sponsors", Sponsors);
        SoundLanguage = v.Text("soundLanguage", SoundLanguage) ?? "";
        FileNames = v.Text("fileNames", FileNames) ?? "";
        YtDlpOptions = v.Text("ytDlpOptions", YtDlpOptions) ?? "";
        AtOnce = (int)(v.Number("atOnce", AtOnce) ?? 0);
        SpeedLimit = v.Number("speedLimit", SpeedLimit);
        SignInBrowser = v.Text("signInBrowser", SignInBrowser);
        DailyWhenNeeded = v.Yes("dailyWhenNeeded", DailyWhenNeeded);
        UiScale = v.Decimal("uiScale", UiScale);
        NoAnimations = v.Yes("noAnimations", NoAnimations);
        KeepRunning = v.Yes("keepRunning", KeepRunning);
        TellWhenDone = v.Yes("tellWhenDone", TellWhenDone);
        Sounds = v.Name("sounds", Sounds);
        CheckForUpdates = v.Yes("checkForUpdates", CheckForUpdates);
        ShowNews = v.Yes("showNews", ShowNews);
        LastNewsSeen = v.Text("lastNewsSeen", LastNewsSeen) ?? "";
        Welcomed = v.Yes("welcomed", Welcomed);
        GetHelpers = v.Yes("getHelpers", GetHelpers);
        Terminal = v.MaybeYes("terminal", Terminal);
    }

    public string RealFolder => Folder.Length > 0 ? Folder : AppFolders.Downloads;
    public bool IsNewHere { get; }

    /// <summary>On the thread that has changed them. When it was the command line, on that of <see cref="DownloadHost.OnWindow"/>.</summary>
    public event Action? Changed;

    private readonly Lock _lock = new();
    private long _turn = -1;
    private JsonElement _last;

    internal Kept Kept { get; }

    private Preferences(Kept kept, bool isNew)
    {
        (Kept, IsNewHere) = (kept, isNew);
        Ask("settings_now", new Ask().Kept(Kept));
    }

    public static Preferences Load(string dataFolder)
    {
        var (number, isNew) = Rust.Run("settings_open", new Ask().Path(dataFolder), static (ref Answer a) => (a.Number(), a.Yes()));
        return new Preferences(new Kept(number, "settings_close"), isNew);
    }

    /// <summary>Changes something and saves it.</summary>
    public void Change(Action<Preferences> change)
    {
        lock (_lock)
        {
            change(this);
            var to = new ArrayBufferWriter<byte>();
            using (var writer = new Utf8JsonWriter(to))
            {
                writer.WriteStartObject();
                Each(new Difference(_last, writer));
                writer.WriteEndObject();
            }
            Ask("settings_change", new Ask().Kept(Kept).Text(Encoding.UTF8.GetString(to.WrittenSpan)));
        }
        Changed?.Invoke();
    }

    /// <summary>Keeps the choices of now under this name. One that has it already is replaced.</summary>
    public void SavePreset(string name) => Do(0, name);

    public Preset? FindPreset(string name) => Presets.FirstOrDefault(p => p.Name.Equals(name, StringComparison.CurrentCultureIgnoreCase));

    internal void Do(int what, string name)
    {
        lock (_lock) Ask("settings_preset", new Ask().Kept(Kept).Number(what).Text(name));
        Changed?.Invoke();
    }

    /// <summary>After a change that did not come from here. Says so when there really was one.</summary>
    internal void Pull()
    {
        bool isNew;
        lock (_lock) isNew = Ask("settings_now", new Ask().Kept(Kept));
        if (isNew) Changed?.Invoke();
    }

    private bool Ask(string what, Ask ask)
    {
        var (turn, text) = Rust.Run(what, ask, static (ref Answer a) => (a.Number(), a.Text()));
        if (turn == _turn) return false;
        var before = _last;
        using (var document = JsonDocument.Parse(text)) _last = document.RootElement.Clone();
        _turn = turn;
        Each(new Reader(_last));
        var presets = _last.GetProperty("presets");
        if (before.ValueKind == JsonValueKind.Undefined || before.GetProperty("presets").GetRawText() != presets.GetRawText())
            Presets = [.. presets.EnumerateArray().Select(static one => new Preset
            {
                Name = one.GetProperty("name").GetString()!, AudioOnly = one.GetProperty("audioOnly").GetBoolean(),
            })];
        return true;
    }

    /// <summary>What a new download starts with.</summary>
    public DownloadChoice ToChoice() => Rust.Run("settings_choice", new Ask().Kept(Kept), Blocks.Choice);

    /// <summary>"en, German" as a list of codes. Only what can be a language.</summary>
    public static IReadOnlyList<string> Languages(string text) => Engine.Media.Languages.ReadAll(text).Codes;

    private interface IVisitor
    {
        bool Yes(string name, bool now);
        bool? MaybeYes(string name, bool? now);
        long? Number(string name, long? now);
        double Decimal(string name, double now);
        string? Text(string name, string? now);
        DateTimeOffset? Time(string name, DateTimeOffset? now);
        T Name<T>(string name, T now) where T : struct, Enum;
    }

    /// <summary>What has nothing is not written, so it has nothing here either.</summary>
    private sealed class Reader(JsonElement from) : IVisitor
    {
        public bool Yes(string name, bool now) => from.GetProperty(name).GetBoolean();
        public bool? MaybeYes(string name, bool? now) => from.TryGetProperty(name, out var value) ? value.GetBoolean() : null;
        public long? Number(string name, long? now) => from.TryGetProperty(name, out var value) ? value.GetInt64() : null;
        public double Decimal(string name, double now) => from.GetProperty(name).GetDouble();
        public string? Text(string name, string? now) => from.TryGetProperty(name, out var value) ? value.GetString() : null;
        public DateTimeOffset? Time(string name, DateTimeOffset? now) => from.TryGetProperty(name, out var value) ? value.GetDateTimeOffset() : null;
        public T Name<T>(string name, T now) where T : struct, Enum => Enum.Parse<T>(from.GetProperty(name).GetString()!, ignoreCase: true);
    }

    /// <summary>Writes only what the window has changed, so that it does not take back what the command line has.</summary>
    private sealed class Difference(JsonElement last, Utf8JsonWriter to) : IVisitor
    {
        private readonly Reader _before = new(last);

        private T Write<T>(string name, T now, T before, Action write)
        {
            if (EqualityComparer<T>.Default.Equals(now, before)) return now;
            if (now is null) to.WriteNull(name);
            else write();
            return now;
        }

        public bool Yes(string name, bool now) => Write(name, now, _before.Yes(name, now), () => to.WriteBoolean(name, now));
        public bool? MaybeYes(string name, bool? now) => Write(name, now, _before.MaybeYes(name, now), () => to.WriteBoolean(name, now!.Value));
        public long? Number(string name, long? now) => Write(name, now, _before.Number(name, now), () => to.WriteNumber(name, now!.Value));
        public double Decimal(string name, double now) => Write(name, now, _before.Decimal(name, now), () => to.WriteNumber(name, double.IsFinite(now) ? now : 1));
        public string? Text(string name, string? now) => Write(name, now, _before.Text(name, now), () => to.WriteString(name, now));
        public DateTimeOffset? Time(string name, DateTimeOffset? now) => Write(name, now, _before.Time(name, now), () => to.WriteString(name, now!.Value));
        public T Name<T>(string name, T now) where T : struct, Enum => Write(name, now, _before.Name(name, now), () => to.WriteString(name, now.ToString()));
    }
}

/// <summary>Choices under a name: "Podcast" is the sound as M4A, in the folder for podcasts.</summary>
public sealed record Preset
{
    public static int LongestName => Lists.All.LongestPreset;

    public string Name { get; init; } = "";
    public bool AudioOnly { get; init; }

    public static void Remove(Preferences settings, string name) => settings.Do(1, name);
    public static void Use(Preferences settings, string name) => settings.Do(2, name);

    /// <summary>The name of the one that has exactly the choices of now, or null.</summary>
    public static string? Current(Preferences settings) => Rust.Run("settings_current_preset", new Ask().Kept(settings.Kept), static (ref Answer a) => a.MaybeText());
}
