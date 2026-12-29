using System.Collections.Concurrent;
using System.Globalization;
using OddDownloader.Engine;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.YtDlp;

// Small questions, asked while somebody types or while a window is drawn. Each takes microseconds.
namespace OddDownloader.Engine
{
    /// <summary>What never changes, asked once.</summary>
    internal sealed class Lists
    {
        private static readonly Lazy<Lists> Once = new(static () => Rust.Run("lists", null, static (ref Answer a) => new Lists
        {
            Heights = a.List(static (ref Answer a) => a.Small()), Rates = a.List(static (ref Answer a) => a.Small()), HasRate = a.List(static (ref Answer a) => a.Yes()),
            Browsers = a.Texts(), Searches = a.Texts(), Failures = a.List(static (ref Answer a) => (a.Text(), a.Text())),
            MostLinks = a.Small(), UsualName = a.Text(), LongestName = a.Small(), LongestPreset = a.Small(),
        }));

        public static Lists All => Once.Value;

        public required int[] Heights { get; init; }
        public required int[] Rates { get; init; }
        public required bool[] HasRate { get; init; }
        public required string[] Browsers { get; init; }
        public required string[] Searches { get; init; }
        public required (string Title, string Help)[] Failures { get; init; }
        public required int MostLinks { get; init; }
        public required string UsualName { get; init; }
        public required int LongestName { get; init; }
        public required int LongestPreset { get; init; }
    }

    /// <summary>Answers to what every row asks again and again.</summary>
    internal sealed class Known<TAsk, TAnswer>(Func<TAsk, TAnswer> find) where TAsk : notnull
    {
        private readonly ConcurrentDictionary<TAsk, TAnswer> _all = new();

        public TAnswer Get(TAsk ask)
        {
            if (_all.TryGetValue(ask, out var known)) return known;
            // A download that runs asks for another number every time, for hours.
            if (_all.Count > 5000) _all.Clear();
            return _all[ask] = find(ask);
        }
    }

    /// <summary>Where OddDownloader keeps its own things. ODDDOWNLOADER_DATA moves all of it, for tests and portable use.</summary>
    public static class AppFolders
    {
        // On Linux and macOS, Rust does not see what a test has put into the environment of .NET.
        public static string Data { get; } = Environment.GetEnvironmentVariable("ODDDOWNLOADER_DATA") is { } moved && !string.IsNullOrWhiteSpace(moved)
            ? Path.GetFullPath(moved) : Rust.Run("data_folder", null, static (ref Answer a) => a.Path());

        /// <summary>The Downloads folder of the system, wherever the person has put it.</summary>
        public static string Downloads => Rust.Run("downloads_folder", null, static (ref Answer a) => a.Path());
    }
}

namespace OddDownloader.Engine.Media
{
    public static class ChoiceMaker
    {
        /// <summary>For a list, where nobody knows yet what each video offers.</summary>
        public static IReadOnlyList<int> UsualHeights => Lists.All.Heights;

        /// <summary>How good the sound can be asked to be.</summary>
        public static IReadOnlyList<int> UsualRates => Lists.All.Rates;

        /// <summary>Whether a rate means something for this kind. The others keep every bit.</summary>
        public static bool HasRate(AudioKind kind) => Lists.All.HasRate[(int)kind];

        public static string Extension(DownloadChoice choice) => Rust.Run("extension", new Ask().Put(choice), static (ref Answer a) => a.Text());

        /// <summary>The picture sizes that really exist for this video, tallest first.</summary>
        public static IReadOnlyList<Offer> VideoOffers(MediaInfo info) => info.Offers;

        /// <summary>Which of them this choice gets.</summary>
        public static Offer? Expected(MediaInfo info, DownloadChoice choice) =>
            Rust.Run("info_expected", new Ask().Kept(info.Kept).Put(choice), static (ref Answer a) => a.Small()) is >= 0 and var at ? info.Offers[at] : null;

        /// <summary>What the sound comes to with this choice, or null when nobody knows.</summary>
        public static long? AudioBytes(MediaInfo info, DownloadChoice choice) => Rust.Run("info_audio_bytes", new Ask().Kept(info.Kept).Put(choice), static (ref Answer a) => a.MaybeNumber());

        /// <summary>How much of the file a part is, for the size shown next to it.</summary>
        public static double PartShare(MediaInfo info, PartChoice? part) => Rust.Run("info_part_share", new Ask().Kept(info.Kept).Maybe(part, Blocks.Put), static (ref Answer a) => a.Decimal());
    }

    public static class Times
    {
        private static readonly Known<double, string> Said = new(static seconds => Rust.Run("say_time", new Ask().Decimal(seconds), static (ref Answer a) => a.Text()));

        /// <summary>"1:30" as seconds, or null when it is no time.</summary>
        public static double? Read(string text) => Rust.Run("read_time", new Ask().Text(text), static (ref Answer a) => a.MaybeDecimal());
        public static string Say(double seconds) => Said.Get(seconds);
    }

    public static class Sizes
    {
        private static readonly Known<(long Bytes, string Point), string> Said = new(static ask => Rust.Run("say_size", new Ask().Number(ask.Bytes).Text(ask.Point), static (ref Answer a) => a.Text()));

        /// <summary>With the decimal point of this language.</summary>
        public static string Say(long bytes, CultureInfo? culture = null) => Said.Get((bytes, (culture ?? CultureInfo.InvariantCulture).NumberFormat.NumberDecimalSeparator));
    }

    public static class ItemNumbers
    {
        /// <summary>"1-5, 8" as numbers. Throws a FormatException that says what is wrong.</summary>
        public static HashSet<int> Read(string text) => Rust.Run("read_numbers", new Ask().Text(text), static (ref Answer a) =>
            a.Yes() ? (Numbers: a.List(static (ref Answer a) => a.Small()), Wrong: "") : ([], a.Text())) is var read && read.Wrong.Length == 0 ? [.. read.Numbers] : throw new FormatException(read.Wrong);
    }

    public static class Languages
    {
        /// <summary>"en, German" as a list of codes, or English when there is none, and what is no language.</summary>
        public static (IReadOnlyList<string> Codes, IReadOnlyList<string> Unknown) ReadAll(string text) => Rust.Run("read_languages", new Ask().Text(text), static (ref Answer a) => (a.Texts(), a.Texts()));
    }
}

namespace OddDownloader.Engine.Links
{
    public static class LinkReader
    {
        public static int Most => Lists.All.MostLinks;

        /// <summary>All links in a text, each once.</summary>
        public static IReadOnlyList<string> Find(string? text) => string.IsNullOrEmpty(text) ? [] : Rust.Run("find_links", new Ask().Text(text), static (ref Answer a) => a.Texts());

        /// <summary>A video that was opened from a playlist: the link has both.</summary>
        public static bool IsVideoInList(string link) => Rust.Run("is_video_in_list", new Ask().Text(link), static (ref Answer a) => a.Yes());
    }
}

namespace OddDownloader.Engine.Files
{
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

    /// <summary>How files are named: "{author}/{title}".</summary>
    public static class NamePattern
    {
        public static string Usual => Lists.All.UsualName;
        public static int Longest => Lists.All.LongestName;

        /// <summary>What is wrong with it, or null.</summary>
        public static string? Check(string pattern) => Rust.Run("check_name", new Ask().Text(pattern), static (ref Answer a) => a.MaybeText());

        public static (IReadOnlyList<string> Folders, string Name) Make(string pattern, NameParts parts) => Rust.Run("make_name",
            new Ask().Text(pattern).Text(parts.Title).Text(parts.Author).Text(parts.Date).Text(parts.Site).Text(parts.Id).Text(parts.Quality).Text(parts.Playlist).Text(parts.Number),
            static (ref Answer a) => (a.Texts(), a.Text()));
    }
}

namespace OddDownloader.Engine.YtDlp
{
    public static class FailureWords
    {
        public static (string Title, string Help) Say(FailureKind kind) => Lists.All.Failures[(int)kind];
    }

    public static class YtDlpSetup
    {
        public static IReadOnlyList<string> Browsers => Lists.All.Browsers;
    }

    public static class YtDlpArgs
    {
        /// <summary>The sites that can be searched.</summary>
        public static IReadOnlyList<string> Searches => Lists.All.Searches;
    }

    public static class PassedOn
    {
        /// <summary>What is wrong with options for yt-dlp, or null.</summary>
        public static string? Check(string text) => Rust.Run("check_options", new Ask().Text(text), static (ref Answer a) => a.MaybeText());
    }
}

namespace OddDownloader.Services
{
    /// <summary>Times of the day, for downloads that start later.</summary>
    public static class Clock
    {
        /// <summary>The next time that a clock shows this, today or tomorrow, or null when it is no time. "23:30", "7", "7:05 pm".</summary>
        public static DateTimeOffset? Next(string text) => Rust.Run("next_time", new Ask().Text(text), static (ref Answer a) => a.MaybeTime());

        /// <summary>A time to begin with, as it is written here, and in a way that <see cref="Next"/> can read.</summary>
        public static string Late { get; } = Say(DateTimeOffset.Now.Date.AddHours(23)) is var usual && Next(usual) is not null ? usual : "23:00";

        /// <summary>"23:30", or "11:30 PM" where people write it like that.</summary>
        public static string Say(DateTimeOffset at) => at.LocalDateTime.ToString("t", CultureInfo.CurrentCulture);
    }

    /// <summary>A small text file for finding out what went wrong. No links and no titles are written to it.</summary>
    public static class Log
    {
        public static string File { get; } = Path.Combine(AppFolders.Data, "log.txt");

        public static void Write(string level, string context, string message, Exception? exception) =>
            Rust.Run("write_log", new Ask().Path(AppFolders.Data).Text(level).Text(context).Text(message + Describe(exception)));

        /// <summary>What kind of problem and where in the program. Not its message, which can hold a path with a title and a name.</summary>
        internal static string Describe(Exception? exception)
        {
            var text = new System.Text.StringBuilder();
            for (; exception is not null; exception = exception.InnerException)
                text.Append(Environment.NewLine).Append(exception.GetType().FullName).Append($" 0x{exception.HResult:X8}").Append(Environment.NewLine).Append(exception.StackTrace);
            return text.ToString();
        }
    }

    /// <summary>"Copy as command": a download as the line that gets the same thing again.</summary>
    public static class AsCommand
    {
        public static string Line(Engine.Queue.Job job, string usualFolder) => Rust.Run("as_command", new Ask().Put(job).Text(usualFolder), static (ref Answer a) => a.Text());
    }

    public static class SettingNames
    {
        /// <summary>Languages as they are saved, or null when one of them is no language.</summary>
        public static string? Codes(string text) => Rust.Run("language_codes", new Ask().Text(text), static (ref Answer a) => a.MaybeText());
    }

    /// <summary>
    /// Says that this program is the window, so that a second one and the command line find it. Before the list is read:
    /// the command line changes that itself as long as there is no window.
    /// </summary>
    public sealed class WindowLine : IDisposable
    {
        private readonly Kept? _window;

        private WindowLine(string name, Kept? window) => (Name, _window) = (name, window);

        public static WindowLine Open(string dataFolder) => Rust.Run("window_open", new Ask().Path(dataFolder), static (ref Answer a) => new WindowLine(a.Text(), a.MaybeNumber() is { } number ? new Kept(number, "window_close") : null));

        /// <summary>The same for all programs that use the same data.</summary>
        public string Name { get; }

        /// <summary>False when another one is open, which listens under the name.</summary>
        public bool IsOurs => _window is not null;

        public void Dispose() => _window?.Dispose();
    }

    /// <summary>The command line as a program beside the app.</summary>
    public static class CommandLine
    {
        /// <summary>Goes on with it in the terminal of this one, and gives its exit code.</summary>
        public static int Run(IReadOnlyList<string> arguments)
        {
            var program = Path.Combine(AppContext.BaseDirectory, "command", OperatingSystem.IsWindows() ? "odddownloader.exe" : "odddownloader");
            return Rust.Run("run_command", new Ask().Path(program).Texts(arguments), static (ref Answer a) => a.MaybeSmall()) ?? 1;
        }
    }

    /// <summary>
    /// "odddownloader" in every new terminal. On Windows its folder is added to the person's own PATH, elsewhere it is a
    /// script in ~/.local/bin. The windows say where, because tests put it somewhere else.
    /// </summary>
    public sealed class CommandPlace
    {
        private readonly Func<Ask> _ask;

        private CommandPlace(Func<Ask> ask) => _ask = ask;

        public static CommandPlace InPath(string folder, string key) => new(() => new Ask().Yes(false).Path(folder).Text(key));
        public static CommandPlace AsScript(string? program, string folder, string profile) => new(() => new Ask().Yes(true).Maybe(program).Path(folder).Path(profile));

        /// <summary>Where the script of this copy belongs.</summary>
        public static (string? Program, string Folder, string Profile) Here() => Rust.Run("terminal_here", null, static (ref Answer a) => (a.MaybeText(), a.Path(), a.Path()));

        private (bool Possible, bool On, bool Profile) State => Rust.Run("terminal_state", _ask(), static (ref Answer a) => (a.Yes(), a.Yes(), a.Yes()));

        public bool IsPossible => State.Possible;
        public bool IsOn => State.On;
        public bool NeedsProfile => State.Profile;

        /// <summary>Throws an IOException or UnauthorizedAccessException when the system does not let it.</summary>
        public void Set(bool on) => Change("terminal_set", _ask().Yes(on));
        public void AddToProfile() => Change("terminal_add_to_profile", _ask());
        public void SetUnlessOff(string dataFolder) => Rust.Run("terminal_set_unless_off", _ask().Path(dataFolder));

        private static void Change(string what, Ask ask)
        {
            try { Rust.Run(what, ask); }
            catch (EngineException e) when (e.Trouble != Trouble.Crashed) { throw e.Trouble == Trouble.NoAccess ? new UnauthorizedAccessException(e.Message, e) : new IOException(e.Message, e); }
        }
    }
}
