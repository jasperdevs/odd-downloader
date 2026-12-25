using System.Diagnostics;
using System.IO;
using System.Net.Http;
using Odd.Commands;
using OddDownloader.Engine;
using OddDownloader.Engine.Links;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.Tools;
using OddDownloader.Services;

namespace OddDownloader.Cli;

/// <summary>Settings, updates, helpers, and the window itself.</summary>
internal static class TheApp
{
    public static async Task SettingsAsync(Run run)
    {
        var settings = Preferences.Load(AppFolders.Data);
        void Show(SettingName one) => run.Result(new SettingRow(one.Name, one.Get(settings), one.Title, one.Values), Rows.Default.SettingRow,
            row => run.Words.Count == 0 ? $"{row.Name,-19} {row.Value}" : row.Value);

        if (run.Words.Count == 0)
        {
            foreach (var one in SettingNames.All) Show(one);
            return;
        }
        var setting = SettingNames.Find(run.Words[0]) ?? throw new Mistake($"There is no setting \"{run.Words[0]}\". There are: {string.Join(", ", SettingNames.All.Select(s => s.Name))}.");
        if (run.Words.Count == 1)
        {
            Show(setting);
            return;
        }

        var value = setting.Read(run.Words[1]) ?? throw new Mistake($"{setting.Name} can be {setting.Values}, not \"{run.Words[1]}\".");
        if (setting.Name == SettingNames.SignIn && value != "off" && settings.SignInBrowser is null)
            run.Confirm($"yt-dlp will read the sign-ins that {value} has saved, and show them to the site a link leads to. OddDownloader does not keep them. Some sites close accounts that download a lot. Use them?");
        if (setting.Name == SettingNames.Terminal)
        {
            if (!TerminalCommand.IsPossible) throw new IOException("This copy has no lasting place, so a terminal could not find it.");
            TerminalCommand.Set(value == "on");
        }
        // The window has the settings in its memory and would write over the file.
        if (await WindowLine.AskAsync(new QueueRequest(SettingNames.SetInWindow, [setting.Name, value]), run.Stop) is { } answer)
        {
            if (answer.Problem is { } problem) throw new IOException(problem);
            settings = Preferences.Load(AppFolders.Data);
        }
        else
        {
            settings.Change(s => setting.Put(s, value));
        }
        Show(setting);
    }

    public static async Task PresetsAsync(Run run)
    {
        var settings = Preferences.Load(AppFolders.Data);
        static PresetRow Row(Preset p) => new(p.Name, p.AudioOnly ? "audio" : "video", p.AudioOnly ? p.AudioRate?.ToString(System.Globalization.CultureInfo.InvariantCulture) ?? "best" : p.MaxHeight?.ToString(System.Globalization.CultureInfo.InvariantCulture) ?? (p.AnyCodec ? "best" : "plays-everywhere"),
            (p.AudioOnly ? p.Audio.ToString() : p.Video.ToString()).ToLowerInvariant(), p.Folder.Length > 0 ? p.Folder : AppFolders.Downloads);
        void Show(Preset one) => run.Result(Row(one), Rows.Default.PresetRow, r => $"{r.Name}: {r.Kind}, {r.Quality}, {r.Format}, {r.Folder}");

        if (run.Words.Count == 0)
        {
            if (run.Has("--save") || run.Has("--remove")) throw new Mistake("NAME is missing.");
            foreach (var one in settings.Presets) Show(one);
            if (settings.Presets.Count == 0) run.Note("There are no presets yet. \"odddownloader presets NAME --save\" makes one.");
            return;
        }
        var name = run.Words[0].Trim();
        var what = run.Has("--save") ? Preset.Save : run.Has("--remove") ? Preset.Remove : Preset.Use;
        if (what == Preset.Save && (name.Length is 0 or > Preset.LongestName)) throw new Mistake($"A name can have 1 to {Preset.LongestName} letters.");
        if (what != Preset.Save && settings.FindPreset(name) is null) throw new Mistake($"There is no preset \"{name}\".");
        // The window has the settings in its memory and would write over the file.
        if (await WindowLine.AskAsync(new QueueRequest(what, [name]), run.Stop) is { } answer)
        {
            if (answer.Problem is { } problem) throw new IOException(problem);
            settings = Preferences.Load(AppFolders.Data);
        }
        else
        {
            Preset.Do(settings, what, name);
        }
        if (settings.FindPreset(name) is { } there) Show(there);
        else run.Note($"{name} is gone.");
    }

    public static Task OpenAsync(Run run)
    {
        var links = LinksOf(run.Words);
        try
        {
            using var window = Process.Start(new ProcessStartInfo(Window, links) { UseShellExecute = false, CreateNoWindow = true });
        }
        catch (System.ComponentModel.Win32Exception e) { throw new IOException("The window did not open: " + e.Message, e); }
        return Task.CompletedTask;
    }

    /// <summary>Each word as a link. A mistake says which one is none.</summary>
    public static List<string> LinksOf(IEnumerable<string> words)
    {
        var links = new List<string>();
        foreach (var word in words)
            links.AddRange(LinkReader.Find(word) is { Count: > 0 } found ? found : throw new Mistake($"\"{word}\" is not a link, and no command."));
        return links;
    }

    /// <summary>The program with the window. An AppImage is unpacked while it runs, so it is the image that has to be started.</summary>
    private static string Window
    {
        get
        {
            if (!OperatingSystem.IsWindows()) return Environment.GetEnvironmentVariable("APPIMAGE") ?? Environment.ProcessPath!;
            // This program has a folder of its own beside the app, because Windows takes both names for the same.
            var beside = Path.GetFullPath(Path.Combine(AppContext.BaseDirectory, "..", "OddDownloader.exe"));
            return File.Exists(beside) ? beside : Path.Combine(AppContext.BaseDirectory, "OddDownloader.exe");
        }
    }

    public static async Task UpdateAsync(Run run)
    {
        var onlyCheck = run.Has("--check");
        void Show(PartRow part) => run.Result(part, Rows.Default.PartRow, p =>
            $"{p.Name,-14} {p.Version ?? "not there yet"}{(p.IsNew == true ? $", new{(p.Before is null ? "" : $", {p.Before} before")}" : p.Newest is { } newest && newest != p.Version ? $", {newest} is there" : "")}");

        var web = new Web();
        var sources = new ToolSources(web);
        var tools = new ToolStore(AppFolders.Tools, sources, web, new Engine.YtDlp.ProgramRunner());
        foreach (var tool in Enum.GetValues<Tool>())
        {
            var before = tools.State(tool).Current;
            try
            {
                if (onlyCheck)
                {
                    var newest = (await sources.LatestAsync(tool, daily: false, run.Stop)).Version;
                    Show(new PartRow(tool.Name(), before, null, newest, null));
                    continue;
                }
                var isNew = await tools.UpdateAsync(tool, daily: false, p => Loading(run, p), run.Stop);
                Show(new PartRow(tool.Name(), tools.State(tool).Current, isNew ? before : null, null, isNew));
            }
            catch (Exception e) when (e is HttpRequestException or ToolException or TimeoutException)
            {
                run.Fail(tool.Name(), "The update did not work. Check your connection, then try again.");
            }
        }

        // The app itself comes last: it is replaced as soon as this program is over.
        const string name = "OddDownloader";
        if (!onlyCheck && WindowLine.IsOpen)
        {
            run.Fail(name, "Its window is open. Update it there under About, or close it and try again.");
            return;
        }
        var lines = await AskAppAsync(onlyCheck ? ["--look-for-update"] : ["--check-update", Environment.ProcessId.ToString(System.Globalization.CultureInfo.InvariantCulture)], run.Stop);
        string? Behind(string start) => lines.FirstOrDefault(l => l.StartsWith(start, StringComparison.Ordinal))?[start.Length..].Trim();
        var installed = Behind("Installed:");
        if (installed is null or "no")
            run.Fail(name, "This copy was not installed, so it can't update itself. The newest one is on https://jasperdevs.github.io/odd-downloader/downloads");
        else if (Behind("Installing:") is { } made)
            Show(new PartRow(name, made, installed, null, true));
        else if (Behind("Available:") is { } newer)
            Show(new PartRow(name, installed, null, newer, null));
        else if (lines.Any(l => l.StartsWith("This is the newest", StringComparison.Ordinal)))
            Show(new PartRow(name, installed, null, onlyCheck ? installed : null, onlyCheck ? null : false));
        else
            run.Fail(name, "The update did not work. Check your connection, then try again.");
    }

    /// <summary>Only the program with the window knows how it was installed. It does this without opening it.</summary>
    private static async Task<string[]> AskAppAsync(string[] options, CancellationToken stop)
    {
        try
        {
            using var app = Process.Start(new ProcessStartInfo(Window, options) { UseShellExecute = false, CreateNoWindow = true, RedirectStandardOutput = true, RedirectStandardError = true })!;
            return await AnswerAsync(app, stop);
        }
        catch (System.ComponentModel.Win32Exception) { return []; }
    }

    /// <summary>
    /// What the program says, up to the line that answers. Not up to the end: the updater it starts keeps the same output open
    /// and waits for this command, so both would wait for each other.
    /// </summary>
    internal static async Task<string[]> AnswerAsync(Process app, CancellationToken stop)
    {
        _ = app.StandardError.ReadToEndAsync(stop);
        var lines = new List<string>();
        while (await app.StandardOutput.ReadLineAsync(stop) is { } line)
        {
            lines.Add(line.Trim());
            if (Answers.Any(a => lines[^1].StartsWith(a, StringComparison.Ordinal))) break;
        }
        await app.WaitForExitAsync(stop);
        return [.. lines];
    }

    private static readonly string[] Answers = ["Installed: no", "Installing:", "Available:", "This is the newest"];

    public static void Loading(Run run, ToolProgress progress) => run.Progress(progress.Unpacking ? 0 : progress.Bytes, progress.Unpacking ? 0 : progress.Total ?? 0,
        $"{(progress.Unpacking ? "Unpacking" : "Getting")} {progress.Tool.Name()}");

    private static ToolStore Tools()
    {
        var web = new Web();
        return new ToolStore(AppFolders.Tools, new ToolSources(web), web, new Engine.YtDlp.ProgramRunner());
    }

    public static Task HelpersAsync(Run run)
    {
        var tools = Tools();
        foreach (var tool in Enum.GetValues<Tool>())
            run.Result(new PartRow(tool.Name(), tools.IsReady(tool) ? tools.State(tool).Current : null, tools.CanGoBack(tool) ? tools.State(tool).Previous : null, null, null), Rows.Default.PartRow,
                p => $"{p.Name,-7} {p.Version ?? "comes with the first download that needs it"}{(p.Before is { } before ? $", {before} before" : "")}");
        return Task.CompletedTask;
    }

    public static Task GoBackAsync(Run run)
    {
        var typed = run.Words.Count > 0 ? run.Words[0] : "yt-dlp";
        var tool = Enum.GetValues<Tool>().Cast<Tool?>().FirstOrDefault(t => t!.Value.Name().Equals(typed, StringComparison.OrdinalIgnoreCase))
            ?? throw new Mistake($"There is no helper \"{typed}\". There are yt-dlp, ffmpeg, and deno.");
        var tools = Tools();
        var before = tools.State(tool).Current;
        if (tools.GoBack(tool))
            run.Result(new PartRow(tool.Name(), tools.State(tool).Current, before, null, null), Rows.Default.PartRow, p => $"{p.Name} {p.Version}");
        else
            run.Fail(tool.Name(), "There is no earlier version to go back to.");
        return Task.CompletedTask;
    }

    public static async Task LogAsync(Run run)
    {
        if (File.Exists(Log.File)) await run.Out.WriteAsync(await File.ReadAllTextAsync(Log.File, run.Stop));
        else run.Note("Nothing went wrong yet.");
    }
}
