using System.IO;
using System.Net.Http;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text.Json;
using System.Text.RegularExpressions;
using Velopack;
using Velopack.Locators;
using Velopack.Sources;

namespace OddDownloader.Services;

/// <summary>Newer versions of OddDownloader itself, from the releases on GitHub.</summary>
internal static class Updates
{
    public const string Discord = "https://discord.gg/SbqR2C2wBC";
    public const string Suite = "https://jasperdevs.github.io/odd-suite/";
    public const string Repository = "https://github.com/jasperdevs/odd-downloader";
    public const string Website = "https://jasperdevs.github.io/odd-downloader/";

    public static string Version { get; } = Assembly.GetExecutingAssembly().GetName().Version?.ToString(3) ?? "0.0.0";

    /// <summary>One set of files for each system and processor, as in .github/workflows/release.yml.</summary>
    public static string Channel { get; } = (OperatingSystem.IsWindows() ? "win" : OperatingSystem.IsMacOS() ? "osx" : "linux")
        + (RuntimeInformation.ProcessArchitecture == Architecture.Arm64 ? "-arm64" : "-x64");

    private static UpdateManager Manager()
    {
        // Plain downloads: GitHub's API only allows 60 requests an hour for everyone behind the same address.
        // The variable is for the test of an update, which has its releases in a folder.
        var options = new UpdateOptions { ExplicitChannel = Channel };
        return Environment.GetEnvironmentVariable("ODDDOWNLOADER_UPDATES") is { Length: > 0 } folder && Directory.Exists(folder)
            ? new UpdateManager(new SimpleFileSource(new DirectoryInfo(folder)), options)
            : new UpdateManager(new SimpleWebSource(Repository + "/releases/latest/download"), options);
    }

    /// <summary>False for a copy that was built or unpacked by hand: that one can't replace itself.</summary>
    public static bool CanUpdate
    {
        get
        {
            try { return Manager().IsInstalled; }
            catch (Exception e) { Log.Write("WARN", "update", "Velopack does not know this copy.", e); return false; }
        }
    }

    /// <summary>The newer version, or null when there is none.</summary>
    public static Task<UpdateInfo?> CheckAsync() => Manager().CheckForUpdatesAsync();

    public static Task DownloadAsync(UpdateInfo update, Action<int> progress, CancellationToken stop) => Manager().DownloadUpdatesAsync(update, progress, stop);

    /// <summary>All of it without a window, for the command line. It reads these lines, so they stay as they are.</summary>
    public static async Task<int> CheckFromTerminalAsync(bool install, uint? waitFor = null)
    {
        var manager = Manager();
        Console.WriteLine($"Installed: {manager.CurrentVersion?.ToString() ?? "no"}");
        if (!manager.IsInstalled)
            return 1;
        if (await manager.CheckForUpdatesAsync().ConfigureAwait(false) is not { } update)
        {
            Console.WriteLine("This is the newest.");
            return 0;
        }

        if (!install)
        {
            Console.WriteLine($"Available: {update.TargetFullRelease.Version}");
            return 0;
        }

        await manager.DownloadUpdatesAsync(update).ConfigureAwait(false);
        Console.WriteLine($"Installing: {update.TargetFullRelease.Version}");
        // The updater ends every program in the app's folder, and the command that asked for this is one. So it waits for that one.
        UpdateExe.Apply(VelopackLocator.Current, update.TargetFullRelease, silent: true, waitFor ?? (uint)Environment.ProcessId, restart: false);
        return 0;
    }

    /// <summary>Ends the app, replaces it and starts it again.</summary>
    public static void Restart(UpdateInfo update) => Manager().ApplyUpdatesAndRestart(update);
}

/// <summary>A heading, or one change.</summary>
internal sealed record NewsLine(string Text, string Label = "", bool IsHeading = false);

/// <summary>What changed in this version, as its release on GitHub says it. After OddSnap's ReleaseNotes.</summary>
internal static partial class News
{
    public static async Task<IReadOnlyList<NewsLine>> LoadAsync(string version)
    {
        using var http = new HttpClient { Timeout = TimeSpan.FromSeconds(15), MaxResponseContentBufferSize = 2 * 1024 * 1024 };
        http.DefaultRequestHeaders.UserAgent.ParseAdd("OddDownloader/" + version);
        using var response = await http.GetAsync("https://api.github.com/repos/jasperdevs/odd-downloader/releases/tags/v" + version).ConfigureAwait(false);
        if (response.StatusCode == System.Net.HttpStatusCode.NotFound)
            return [];
        response.EnsureSuccessStatusCode();
        using var release = JsonDocument.Parse(await response.Content.ReadAsStringAsync().ConfigureAwait(false));
        return Read(release.RootElement.GetProperty("body").GetString() ?? "");
    }

    /// <summary>The headings and changes under "What's new". The downloads around it are left out.</summary>
    internal static IReadOnlyList<NewsLine> Read(string body)
    {
        var news = new List<NewsLine>();
        bool changes = false;
        foreach (var line in body.Split('\n').Select(line => line.Trim()))
        {
            if (line.StartsWith("## ", StringComparison.Ordinal))
                changes = line == "## What's new";
            else if (changes && line.StartsWith("### ", StringComparison.Ordinal))
                news.Add(new(Plain(line[4..]), IsHeading: true));
            else if (changes && line.Length > 2 && line[0] is '-' or '*' && line[1] == ' ')
                news.Add(Label().Match(line[2..]) is { Success: true } label ? new(Plain(label.Groups[2].Value), Plain(label.Groups[1].Value)) : new(Plain(line[2..])));
        }

        return news.Exists(line => !line.IsHeading) ? news : [];
    }

    private static string Plain(string text) => Link().Replace(text, "$1").Replace("`", "").Replace("**", "").Trim();

    [GeneratedRegex(@"\[([^\]]+)\]\([^)]+\)")]
    private static partial Regex Link();

    [GeneratedRegex(@"^\*\*(.+?)\*\*(.*)$")]
    private static partial Regex Label();
}
