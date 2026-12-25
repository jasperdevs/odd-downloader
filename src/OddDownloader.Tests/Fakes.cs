using System.IO;
using System.IO.Compression;
using System.Net.Http;
using OddDownloader.Engine.Tools;
using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Tests;

/// <summary>A web of our own: answers by address.</summary>
internal sealed class FakeWeb : IWeb
{
    public Dictionary<string, byte[]> Files { get; } = [];
    public Dictionary<string, string> Redirects { get; } = [];
    public List<string> Asked { get; } = [];

    private byte[] Get(string address)
    {
        lock (Asked) Asked.Add(address);
        return Files.TryGetValue(address, out var bytes) ? bytes : throw new HttpRequestException("404 " + address);
    }

    public Task<string> RedirectAsync(string address, CancellationToken stop) =>
        Redirects.TryGetValue(address, out var to) ? Task.FromResult(to) : throw new HttpRequestException("No network");
    public Task<byte[]> BytesAsync(string address, CancellationToken stop) => Task.FromResult(Get(address));
    public Task SaveAsync(string address, string path, Action<long, long?>? progress, CancellationToken stop)
    {
        File.WriteAllBytes(path, Get(address));
        return Task.CompletedTask;
    }
}

/// <summary>Programs that only answer. The test says what.</summary>
internal sealed class FakeRunner(Func<string, IReadOnlyList<string>, Action<string>?, CancellationToken, Task<RunResult>> answer) : IProgramRunner
{
    public Task<RunResult> RunAsync(string program, IReadOnlyList<string> arguments, Action<string>? onOutput, CancellationToken stop, bool keepOutput = true)
    {
        // The Mac unpacks with its own program. Here .NET does it.
        if (program == "/usr/bin/ditto") { ZipFile.ExtractToDirectory(arguments[2], arguments[3], true); return Task.FromResult(Good()); }
        // What is in a finished file is only asked when nobody said it. Most tests do not care.
        if (!SeesProbes && Path.GetFileName(program).StartsWith("ffprobe", StringComparison.Ordinal)) return Task.FromResult(Good("{}"));
        return answer(program, arguments, onOutput, stop);
    }

    public bool SeesProbes { get; init; }

    public static RunResult Good(params string[] lines) => new(0, lines, []);
    public static RunResult Bad(params string[] errors) => new(1, [], errors);
}

/// <summary>Waiting takes no time.</summary>
internal sealed class QuickClock : TimeProvider
{
    public override ITimer CreateTimer(TimerCallback callback, object? state, TimeSpan dueTime, TimeSpan period) =>
        base.CreateTimer(callback, state, dueTime > TimeSpan.Zero ? TimeSpan.FromMilliseconds(1) : dueTime, period);
}
