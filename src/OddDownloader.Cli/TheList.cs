using System.Globalization;
using System.IO;
using Odd.Commands;
using OddDownloader.Engine;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.Tools;
using OddDownloader.Engine.YtDlp;
using OddDownloader.Services;

namespace OddDownloader.Cli;

/// <summary>The list of the window. An open window changes it itself. Without one it is changed on the disk.</summary>
internal static class TheList
{
    public static async Task<QueueAnswer> AskAsync(QueueRequest request, CancellationToken stop)
    {
        var answer = await WindowLine.AskAsync(request, stop);
        if (answer is null)
        {
            var (web, runner) = (new Web(), new ProgramRunner());
            var fetcher = new Fetcher(new ToolStore(AppFolders.Tools, new ToolSources(web), web, runner), runner, AppFolders.Data);
            using var queue = new DownloadQueue(fetcher, AppFolders.Data, Preferences.Load(AppFolders.Data).ToOptions(), onlyList: true);
            answer = QueueControl.Do(queue, request);
        }
        return answer.Problem is { } problem ? throw new IOException(problem) : answer;
    }

    public static async Task RunAsync(Run run, string what)
    {
        if (what == QueueControl.Remove && (await AskAsync(new QueueRequest(QueueControl.Show, run.Words), run.Stop)).Rows is { Count: > 0 } wanted)
        {
            if (run.Has(Option.DryRun))
            {
                Show(run, wanted);
                return;
            }
            // What is finished keeps its file. Only of the others something goes.
            var open = wanted.Where(r => r.State != "done").ToList();
            if (open.Count > 0)
                run.Confirm(open.Count == 1 ? $"Take \"{Name(open[0])}\" off the list, with what is half done?" : $"Take {open.Count} downloads off the list, with what is half done?");
        }

        var answer = await AskAsync(new QueueRequest(what, run.Words), run.Stop);
        Show(run, answer.Rows);
        foreach (var name in answer.Unknown)
            run.Fail(name, "That is not in the list. \"odddownloader queue\" shows it.");
        if (answer.Rows.Count == 0 && answer.Unknown.Count == 0)
            run.Note(what switch { QueueControl.Show => "The list is empty.", _ => "There was nothing to change." });
        if (what == QueueControl.Resume && answer.Rows.Count > 0 && !WindowLine.IsOpen)
            run.Note("It goes on as soon as the window is open: odddownloader open");
    }

    public static void Show(Run run, IReadOnlyList<QueueRow> rows)
    {
        foreach (var row in rows)
            run.Result(row, Rows.Default.QueueRow, r => $"{r.Number,3}  {State(r),-8}  {Name(r)}");
    }

    public static async Task ForgetAsync(Run run)
    {
        foreach (var place in CommandLineRun.All)
            CommandLineRun.Forget(place);
        await AskAsync(new QueueRequest(QueueControl.Forget, []), run.Stop);
        run.Note("Forgotten. The files are still there.");
    }

    private static string Name(QueueRow row) => row.Title.Length > 0 ? row.Title : row.Link;

    private static string State(QueueRow row) => row.State == "running" && row.Progress is { } share ? $"{share * 100:0} %" : row.StartsAt is { } at ? at.ToLocalTime().ToString("HH:mm", CultureInfo.InvariantCulture) : row.State;
}
