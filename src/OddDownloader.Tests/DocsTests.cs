using System.Reflection;
using System.Runtime.CompilerServices;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using Odd.Commands;
using OddDownloader.Cli;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.YtDlp;
using OddDownloader.Services;

namespace OddDownloader.Tests;

/// <summary>What is written about the commands is made from them, or compared with them.</summary>
public sealed partial class DocsTests
{
    private static string Root([CallerFilePath] string me = "") => Path.GetFullPath(Path.Combine(Path.GetDirectoryName(me)!, "..", ".."));

    private static readonly (Type Row, string Title, Dictionary<string, string> Fields)[] Json =
    [
        (typeof(GotRow), "`get`: one line for each file, and one for each link that did not work", new()
        {
            ["link"] = "The page it came from", ["title"] = "Its title", ["output"] = "The whole path of the file", ["bytes"] = "Its size", ["seconds"] = "How long the video is",
            ["alreadyThere"] = "`true` when you had it, and nothing was downloaded", ["error"] = "A short word, only when it did not work", ["message"] = "The same as a sentence. It can change", ["detail"] = "What yt-dlp said",
        }),
        (typeof(PlanRow), "`get --dry-run`: one line for each video", new()
        {
            ["link"] = "The page", ["title"] = "Its title", ["folder"] = "Where it would go", ["quality"] = "What would be downloaded", ["bytes"] = "About how large it is, when the site says so", ["seconds"] = "How long the video is", ["alreadyThere"] = "`true` when you have it",
        }),
        (typeof(InfoRow), "`info`: one line for each link", new()
        {
            ["link"] = "The page", ["title"] = "The title of the video or the playlist", ["site"] = "The site", ["by"] = "Who made it", ["seconds"] = "How long it is", ["live"] = "`no`, `live-now`, `not-started`, or `just-ended`",
            ["videos"] = "For a playlist: `number`, `title`, `link`, `seconds`", ["qualities"] = "`height`, `framesPerSecond`, `codec`, `bytes`, `playsEverywhere`", ["chapters"] = "`title`, `start`, `end`", ["subtitles"] = "Codes of the languages",
            ["error"] = "A short word, only when it did not work", ["message"] = "The same as a sentence", ["detail"] = "What yt-dlp said",
        }),
        (typeof(QueueRow), "`queue`, `add`, `pause`, `resume`, `first`, `remove`, `clear`: one line for each download", new()
        {
            ["number"] = "Its place in the list", ["id"] = "Its name, which stays the same when others go. Every command takes it instead of the number", ["state"] = "`waiting`, `running`, `paused`, `done`, or `problem`", ["title"] = "The title", ["link"] = "The page", ["folder"] = "Where it goes",
            ["startsAt"] = "Only while it waits for a time", ["progress"] = "From 0 to 1, while it runs", ["bytesPerSecond"] = "How fast it is", ["secondsLeft"] = "How long it still takes", ["files"] = "The whole paths, when it is done", ["error"] = "A short word", ["message"] = "The same as a sentence",
        }),
        (typeof(SettingRow), "`settings`: one line for each setting", new() { ["name"] = "What you type", ["value"] = "What it is now", ["title"] = "What the window calls it", ["values"] = "What it can be" }),
        (typeof(PartRow), "`update`, `helpers`, `go-back`: one line for the app and each helper", new() { ["name"] = "`OddDownloader`, `yt-dlp`, `FFmpeg`, or `Deno`", ["version"] = "The one that is here", ["before"] = "The one before it", ["newest"] = "The newest there is", ["isNew"] = "`true` when it was just updated" }),
    ];

    private static string Commands()
    {
        var program = Runner.Commands();
        var text = new StringBuilder(Help.Markdown(program, "Commands"));
        text.Append("\n## Settings\n\n| Name | In the window | It can be |\n|---|---|---|\n");
        foreach (var one in SettingNames.All) text.Append($"| `{one.Name}` | {one.Title} | {one.Values} |\n");
        text.Append("\n## Options for yt-dlp\n\nEverything behind `--` goes on to yt-dlp, and wins over what OddDownloader would do:\n\n```\nodddownloader LINK -- --sponsorblock-remove sponsor\n```\n\nThese can be passed on: ")
            .AppendJoin(", ", PassedOn.Known.Keys.Order(StringComparer.Ordinal).Select(o => $"`{o}`"))
            .Append(".\n\nOthers are left out: OddDownloader names and moves the files itself, never starts other programs for a link, takes no passwords, and does not hide who is downloading.\n");
        text.Append("\n## JSON\n\nWith `--json` every result is one object on a line of its own. These names stay as they are. New ones may come. What is not known is left out.\n");
        foreach (var (row, title, fields) in Json)
        {
            var real = row.GetProperties(BindingFlags.Public | BindingFlags.Instance).Select(p => JsonNamingPolicy.CamelCase.ConvertName(p.Name)).ToList();
            Assert.Equal(real, fields.Keys);
            text.Append($"\n### {title}\n\n| Field | |\n|---|---|\n");
            foreach (var (name, about) in fields) text.Append($"| `{name}` | {about} |\n");
        }
        text.Append("\n### The words in `error`\n\n| Word | |\n|---|---|\n");
        foreach (var kind in Enum.GetValues<FailureKind>().Where(k => k != FailureKind.Stopped)) text.Append($"| `{FailureWords.Name(kind)}` | {FailureWords.Say(kind).Title} |\n");
        text.Append("| `no-such-item` | The playlist has no video with this number |\n| `no-such-chapter` | The video has no chapter with this name |\n");
        return text.ToString().Replace("\r", "");
    }

    [Fact]
    public void TheListOfCommandsIsCurrent()
    {
        var file = Path.Combine(Root(), "docs", "COMMANDS.md");
        if (Environment.GetEnvironmentVariable("UPDATE_COMMANDS") == "1") File.WriteAllText(file, Commands());
        Assert.True(File.ReadAllText(file).Replace("\r", "") == Commands(), "Run this test once with UPDATE_COMMANDS=1.");
    }

    [Fact]
    public void EverythingInTheWindowHasACommand()
    {
        var table = File.ReadAllText(Path.Combine(Root(), "docs", "FEATURES.md"));
        var missing = new SortedSet<string>();
        foreach (var source in Directory.GetFiles(Path.Combine(Root(), "src", "OddDownloader", "UI"), "*.cs"))
            foreach (Match label in Labels().Matches(File.ReadAllText(source)))
                if (label.Groups[1].Value is var text && !table.Contains($"\"{text}\"")) missing.Add(text);
        Assert.Empty(missing);
        // All settings, not only those with a card that can be found this way.
        Assert.All(SettingNames.All, one => Assert.Contains($"odddownloader settings {one.Name} ", table));
    }

    [Theory]
    [InlineData("docs/FEATURES.md")]
    [InlineData("README.md")]
    [InlineData("site/src/data/commands.json")]
    public void WhatIsWrittenAboutCommandsIsTrue(string file)
    {
        var path = Path.Combine(Root(), file);
        var program = Runner.Commands();
        foreach (Match line in Typed().Matches(File.ReadAllText(path).Replace("\\\"", "'")))
        {
            var words = line.Groups[1].Value.Split(" -- ")[0].Split(' ', StringSplitOptions.RemoveEmptyEntries);
            var command = program.Commands.FirstOrDefault(c => c.Name == words[0]) ?? program.Usual!;
            foreach (var option in words.Where(w => w.StartsWith("--", StringComparison.Ordinal)).Select(w => w.Split('=')[0]))
                Assert.True(command.Options.Any(o => o.Name == option), $"{command.Name} has no {option}: {line.Value}");
        }
    }

    [Fact]
    public void WhatCanBePassedOnIsReadWhole()
    {
        Assert.Equal(["--format", "b", "--replace-in-metadata", "title", "a", "b", "--force-ipv4"], PassedOn.Read(["-f", "b", "--replace-in-metadata", "title", "a", "b", "-4"]));
        foreach (var name in new[] { "--exec", "--config-locations", "--cookies", "--cookies-from-browser", "--username", "--netrc", "--proxy", "--geo-bypass", "--xff", "--impersonate", "--user-agent", "--source-address", "--allow-unplayable-formats", "--plugin-dirs", "--downloader", "--paths", "--output", "--update", "-o", "-u", "https://a.example/" })
            Assert.Throws<FormatException>(() => PassedOn.Read([name, "x"]));
    }

    [GeneratedRegex(@"(?:Setting\(""[^""]*"", |Icon\([^,()]+, T\(|(?:Do|Answer|Head|Row|Named|MenuLine)\((?:T\()?)""([^""]+)""")]
    private static partial Regex Labels();

    [GeneratedRegex(@"(?m)(?:^|`|"")odddownloader ([^`""\n|]+)")]
    private static partial Regex Typed();
}
