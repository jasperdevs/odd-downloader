using System.ComponentModel;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.Tools;
using OddDownloader.Engine.YtDlp;
using OddDownloader.Services;

namespace OddDownloader.Engine;

/// <summary>The downloader in Rust: one queue with all that belongs to it. It lives as long as the app.</summary>
public sealed class DownloadHost : IDisposable
{
    /// <param name="web">Plays the web, for a test. Without it, it is the real one.</param>
    /// <param name="runner">Plays the programs.</param>
    public DownloadHost(string dataFolder, Preferences settings, IWeb? web = null, IProgramRunner? runner = null)
    {
        Settings = settings;
        Kept = new Kept(Rust.Run("open", new Ask().Kept(settings.Kept).Path(dataFolder).Yes(web is not null).Yes(runner is not null), static (ref Answer a) => a.Number()), "forget");
        if (web is not null || runner is not null) new Stage(Kept, web, runner).Open();
        (Tools, Helpers, Fetcher, Queue, Following, OpenLinks) = (new(this), new(this), new(this), new(this), new(this), new(this));
        // It has a thread of its own, which ends when the downloader is closed.
        _ = ListenAsync();
    }

    internal Kept Kept { get; }
    public Preferences Settings { get; }
    public ToolStore Tools { get; }
    public Helpers Helpers { get; }
    public Fetcher Fetcher { get; }
    public DownloadQueue Queue { get; }
    public Following Following { get; }
    public OpenLinks OpenLinks { get; }

    /// <summary>What the page says now, for the next download.</summary>
    public DownloadChoice Choice => Run("choice", null, Blocks.Choice);

    /// <summary>Where settings are taken over that the command line has changed. The app puts the thread of its windows here.</summary>
    public Action<Action> OnWindow { get; set; } = static act => act();

    /// <summary>The command line has changed the settings.</summary>
    public event Action? Commanded;

    /// <summary>From now on the command line can ask this window.</summary>
    public void AnswerCommands() => Rust.Run("answer_commands", Ask());

    /// <summary>Gets what is new in the lists that are followed. All of them, or those whose time has come. -1 when it did not work.</summary>
    public async Task<int> LookAtFollowedAsync(bool all, CancellationToken stop = default)
    {
        try { return await WorkAsync("look_at_followed", ask => ask.Yes(all), static (ref Answer a) => a.Small(), stop).ConfigureAwait(false); }
        catch (OperationCanceledException) { return -1; }
    }

    /// <summary>Looks for newer helpers when it is time. Quiet: without a connection the ones that are here go on working.</summary>
    public Task RefreshHelpersAsync() => Rust.RunAsync("refresh_helpers", Ask());

    /// <summary>Forgets what was downloaded before, here and on the command line. The files stay.</summary>
    public void ForgetDone() => Queue.Tell(Run("forget_done", null, Turn));

    /// <summary>Ends every thread and every program, and keeps what was not finished for the next start.</summary>
    public void Dispose() => Rust.Run("close", Ask());

    internal static readonly Read<long> Turn = static (ref Answer a) => a.Number();

    internal Ask Ask() => new Ask().Kept(Kept);

    internal T Run<T>(string what, Func<Ask, Ask>? write, Read<T> read)
    {
        var ask = Ask();
        return Rust.Run(what, write?.Invoke(ask) ?? ask, read);
    }

    /// <summary>Something that takes long, on a thread of its own, and can be stopped.</summary>
    internal async Task<T> WorkAsync<T>(string what, Func<Ask, Ask> write, Read<T> read, CancellationToken stop, Take? take = null)
    {
        stop.ThrowIfCancellationRequested();
        using var stopper = new Kept(Run("stop_new", null, Turn), "stop_forget");
        using var _ = stop.UnsafeRegister(static stopper => Rust.Run("stop", new Ask().Kept((Kept)stopper!)), stopper);
        try { return await Rust.RunAsync(what, write(Ask().Kept(stopper)), read, take, cancel: stop).ConfigureAwait(false); }
        catch (EngineException e) { throw new ToolException(e.Message, e); }
    }

    /// <summary>The answer, or why there is none. See "outcome" in calls.rs.</summary>
    internal static Read<T> OrWhy<T>(Read<T> read) => (ref Answer a) =>
    {
        switch (a.Number())
        {
            case 0: return read(ref a);
            case 1: throw new FetchException(Blocks.Failure(ref a));
            case 2: throw new HttpRequestException(a.Text());
            case 3:
                var (message, inner) = (a.Text(), a.MaybeText());
                throw new ToolException(message, inner is null ? null : new IOException(inner));
            case 4: throw new Win32Exception(a.Small(), a.Text());
            default:
                var (kind, detail) = ((Trouble)a.Number(), a.Text());
                throw kind == Trouble.NoAccess ? new UnauthorizedAccessException(detail) : new IOException(detail);
        }
    };

    private async Task ListenAsync()
    {
        try { await Rust.RunAsync("listen", Ask(), Hear).ConfigureAwait(false); }
        catch (Exception e) { Log.Write("ERROR", "engine", "It says nothing any more.", e); }
    }

    private void Hear(ref Answer news)
    {
        var (queue, helpers, following, settings, commanded) = (news.Number(), news.Number(), news.Number(), news.Yes(), news.Yes());
        var tools = news.List(static (ref Answer a) => (Tool)a.Number());
        var ended = Blocks.Jobs(ref news);
        // What a window does with one of them must not cost the others.
        if (settings || commanded) Safely(() => OnWindow(() =>
        {
            Settings.Pull();
            if (commanded) Commanded?.Invoke();
        }));
        foreach (var tool in tools) Safely(() => Tools.Tell(tool));
        Safely(() => Helpers.Tell(helpers));
        Safely(() => Following.Tell(following));
        Safely(() => Queue.Tell(queue));
        foreach (var job in ended) Safely(() => Queue.TellEnded(job));
    }

    private static void Safely(Action act)
    {
        try { act(); }
        catch (Exception e) { Log.Write("ERROR", "engine", "The window did not take the news.", e); }
    }
}

/// <summary>
/// Something in Rust that the window follows. Each change has a number, so that one the window has made itself, and has
/// told already, is not told again.
/// </summary>
public abstract class Followable
{
    private long _told;

    /// <summary>On any thread. When the window has changed it itself, before that call is over.</summary>
    public event Action? Changed;

    internal void Tell(long turn)
    {
        for (var told = Interlocked.Read(ref _told); turn > told; told = Interlocked.Read(ref _told))
        {
            if (Interlocked.CompareExchange(ref _told, turn, told) != told) continue;
            Changed?.Invoke();
            return;
        }
    }
}
