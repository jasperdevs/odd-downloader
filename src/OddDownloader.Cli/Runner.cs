using System.IO;
using System.Net.Http;
using Odd.Commands;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.Tools;
using OddDownloader.Engine.YtDlp;
using OddDownloader.Services;

namespace OddDownloader.Cli;

/// <summary>
/// "odddownloader" in a terminal: all commands with their options. The help, the completions, and docs/COMMANDS.md are
/// made from this list. On Windows it is a program of its own; on Linux and macOS it is "OddDownloader cli".
/// </summary>
internal static class Runner
{
    private static readonly Option
        Audio = new("--audio mp3|m4a|opus|flac|wav|original", "only the sound"),
        AudioQuality = new("--audio-quality NUMBER", "kilobits per second, such as 192. Without it, the best"),
        Format = new("--format mp4|mkv|webm", "what kind of video file. MP4 plays everywhere"),
        Sponsors = new("--sponsors keep|mark|remove|more", "the parts that SponsorBlock knows. more also takes out intros and endings"),
        AudioLanguage = new("--audio-language CODE", "the sound in this language when there is one, such as es"),
        OnlySubtitles = new("--only-subtitles", "the words as .srt files, and no video"),
        Names = new("--names PATTERN", "how to name the files, such as \"{author} - {title}\""),
        At = new("--at TIME", "start at this time of the day, such as 23:30"),
        UsePreset = new("--preset NAME", "the choices that you have saved under this name"),
        Quality = new("--quality HEIGHT", "at most this size, such as 720. best is the largest there is"),
        Name = new("--name TEXT", "name the file yourself, when it is a single video"),
        Items = new("--items NUMBERS", "which videos of a playlist, such as 1-5,8"),
        Playlist = new("--playlist", "all of the playlist, when the link is one video in it"),
        From = new("--from TIME", "start here, such as 1:20"),
        To = new("--to TIME", "end here, such as 2:05"),
        Chapter = new("--chapter NAME...", "only this chapter. It can be given more than once"),
        Subtitles = new("--subtitles LANGUAGES", "put these in, such as en,de"),
        Speed = new("--speed SIZE", "at most so much each second, such as 2MB"),
        AtOnce = new("--at-once NUMBER", "how many downloads at the same time, 1 to 10"),
        SignIn = new("--sign-in BROWSER", "show the site your sign-ins from this browser, such as firefox"),
        Plain = new("--plain", "leave out the details, the chapters, and the cover"),
        Again = new("--again", "also what you have already"),
        Links = Option.FilesFrom with { About = "take the links from this file. - reads a pipe" };

    private static readonly Option[] What = [Audio, AudioQuality, Quality, Format, UsePreset, Items, Playlist, From, To, Chapter, OnlySubtitles, AudioLanguage, Sponsors, At, Again, SignIn, Links];

    public static CommandLine Commands(IReadOnlyList<string>? passedOn = null)
    {
        var get = new Command("get LINK...", "Downloads videos, playlists, or only their sound.", async run =>
            {
                using var getting = new Getting(run, passedOn ?? [], gets: true);
                await getting.GetAsync();
            })
        {
            Options = [Audio, AudioQuality, Quality, Format, UsePreset, Option.Output, Name, Names, Items, Playlist, From, To, Chapter, Subtitles, OnlySubtitles, AudioLanguage, Sponsors, At, Speed, AtOnce, SignIn, Plain, Again, Links, Option.DryRun, Option.Yes, Option.Json, Option.Quiet],
            Examples =
            [
                "https://media.w3.org/2010/05/sintel/trailer.mp4",
                "https://media.w3.org/2010/05/sintel/trailer.mp4 --audio mp3",
                "https://media.w3.org/2010/05/sintel/trailer.mp4 --from 0:40",
                "get --files-from links.txt -o Videos --quiet",
                "cat links.txt | odddownloader - --json",
            ],
            Also = ["download"],
        };
        return new CommandLine(AsCommand.Program, "downloads videos and sound from the web.",
            get,
            new Command("info LINK...", "Shows what a link leads to: sizes, chapters, and subtitles.", run => new Getting(run, []).InfoAsync())
            {
                Options = [Playlist, SignIn, Links, Option.Json, Option.Quiet],
                Examples = ["info https://media.w3.org/2010/05/sintel/trailer.mp4", "info https://media.w3.org/2010/05/sintel/trailer.mp4 --json"],
            },
            new Command("search WORDS...", "Looks for videos by words, and shows their links.", run => new Getting(run, []).SearchAsync())
            {
                Options = [new("--on youtube|soundcloud", "where to look"), new("--most NUMBER", "how many to show, 1 to 100. Without it, 10"), Option.Json, Option.Quiet],
                Examples = ["search elephants dream", "search open film --most 3 --json"], TakesDashes = true,
            },
            new Command("convert FILE...", "Makes another kind of file from videos and sounds you have.", Getting.ConvertAsync)
            {
                Options = [new("--to mp4|mkv|webm|mp3|m4a|opus|flac|wav", "what it becomes"), AudioQuality, Option.Output with { About = "the folder for the new files. Without it, beside the old ones" }, Option.Json, Option.Quiet],
                Examples = ["convert holiday.mkv --to mp4", "convert *.mp4 --to mp3 -o Music"],
            },
            new Command("queue", "Shows the list of the window.", run => TheList.RunAsync(run, QueueControl.Show)) { Options = [Option.Json, Option.Quiet], Examples = ["queue", "queue --json"], Also = ["list"] },
            new Command("add LINK...", "Puts videos into the list of the window, which gets them when it is open.", run => new Getting(run, []).AddAsync())
            {
                Options = [.. What, Option.Output, Option.Json, Option.Quiet],
                Examples = ["add https://media.w3.org/2010/05/sintel/trailer.mp4 --audio mp3"],
            },
            new Command("pause [NUMBER...]", "Pauses these downloads in the list of the window, or all of them.", run => TheList.RunAsync(run, QueueControl.Pause)) { Options = [Option.Json, Option.Quiet], Examples = ["pause", "pause 2"] },
            new Command("resume [NUMBER...]", "Goes on with them. With a number it also tries again what did not work.", run => TheList.RunAsync(run, QueueControl.Resume)) { Options = [Option.Json, Option.Quiet], Examples = ["resume", "resume 2"], Also = ["retry"] },
            new Command("first NUMBER...", "Puts a download at the front of the list.", run => TheList.RunAsync(run, QueueControl.First)) { Options = [Option.Json, Option.Quiet], Examples = ["first 4"] },
            new Command("remove NUMBER...", "Takes downloads off the list. Finished files stay.", run => TheList.RunAsync(run, QueueControl.Remove)) { Options = [Option.Yes, Option.DryRun, Option.Json, Option.Quiet], Examples = ["remove 3", "remove 3 4 --yes"] },
            new Command("clear", "Takes what is finished off the list. The files stay.", run => TheList.RunAsync(run, run.Has("--failed") ? QueueControl.ClearFailed : QueueControl.Clear)) { Options = [new("--failed", "what did not work instead"), Option.Json, Option.Quiet], Examples = ["clear", "clear --failed"] },
            new Command("follow [LINK...]", "Gets what is new in a playlist or a channel from now on, and shows what you follow.", run => new Getting(run, []).FollowAsync())
            {
                Options = [new("--now", "look for new videos now"), Audio, AudioQuality, Quality, Format, UsePreset, Option.Output, SignIn, Option.Json, Option.Quiet],
                Examples = ["follow", "follow https://example.com/channel --audio mp3", "follow --now"],
            },
            new Command("unfollow NUMBER...", "Stops to follow. The files stay.", Getting.UnfollowAsync) { Options = [Option.Quiet], Examples = ["unfollow 2"] },
            new Command("forget", "Forgets what was downloaded before. The files stay.", TheList.ForgetAsync) { Options = [Option.Quiet], Examples = ["forget"] },
            new Command("presets [NAME]", "Shows your presets, or takes the choices of one for the window.", TheApp.PresetsAsync)
            {
                Options = [new("--save", "keep the choices of the window under this name"), new("--remove", "take this one away"), Option.Json, Option.Quiet],
                Examples = ["presets", "presets Podcast --save", "https://media.w3.org/2010/05/sintel/trailer.mp4 --preset Podcast"],
            },
            new Command("settings [NAME] [VALUE]", "Shows all settings, shows one, or changes one.", TheApp.SettingsAsync) { TakesDashes = true, Options = [Option.Yes, Option.Json, Option.Quiet], Examples = ["settings", "settings at-once 3", "settings folder default"] },
            new Command("open [LINK...]", "Opens the window, with these links in it.", TheApp.OpenAsync) { Examples = ["open", "open https://media.w3.org/2010/05/sintel/trailer.mp4"] },
            new Command("update", "Gets the newest OddDownloader and the newest helpers.", TheApp.UpdateAsync) { Options = [new("--check", "only say whether there is something newer"), Option.Json, Option.Quiet], Examples = ["update", "update --check"] },
            new Command("helpers", "Shows the helpers and their versions.", TheApp.HelpersAsync) { Options = [Option.Json, Option.Quiet], Examples = ["helpers"] },
            new Command("go-back [HELPER]", "Goes back to the version before this one: yt-dlp, ffmpeg, or deno.", TheApp.GoBackAsync) { Options = [Option.Json, Option.Quiet], Examples = ["go-back", "go-back ffmpeg"] },
            new Command("log", "Shows what went wrong lately, without links and titles.", TheApp.LogAsync) { Examples = ["log"] })
        {
            Usual = get,
            Version = typeof(Runner).Assembly.GetName().Version?.ToString(3) ?? "",
            Explain = Explain,
        };
    }

    /// <param name="terminal">For tests. Null is the real one.</param>
    public static Task<int> RunAsync(string[] typed, Terminal? terminal = null, CancellationToken stop = default)
    {
        // Behind "--" are options for yt-dlp. Links never begin with a "-".
        var cut = Array.IndexOf(typed, "--");
        var goesOn = cut > 0 && cut + 1 < typed.Length && typed[cut + 1].StartsWith('-') && (typed[0] is "get" or "download" || Commands().Commands.All(c => c.Name != typed[0] && !c.Also.Contains(typed[0])));
        return goesOn ? Commands(typed[(cut + 1)..]).RunAsync(typed[..cut], terminal, stop) : Commands().RunAsync(typed, terminal, stop);
    }

    private static string? Explain(Exception e) => e switch
    {
        FetchException problem => FailureWords.Sentence(problem.Failure.Kind),
        HttpRequestException or TimeoutException => FailureWords.Sentence(FailureKind.NoNetwork),
        ToolException => FailureWords.Sentence(FailureKind.HelperMissing) + " " + e.Message,
        IOException or UnauthorizedAccessException => e.Message,
        _ => null,
    };
}
