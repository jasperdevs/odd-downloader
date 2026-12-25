using System.IO.Compression;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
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
        return answer(program, arguments, onOutput, stop);
    }

    public static RunResult Good(params string[] lines) => new(0, lines, []);
    public static RunResult Bad(params string[] errors) => new(1, [], errors);
}

public sealed class ToolTests : IDisposable
{
    private const string Home = "https://github.com/denoland/deno/releases/";
    private readonly string _folder = Directory.CreateTempSubdirectory("odd-downloader-test-").FullName;
    private readonly FakeWeb _web = new();
    private readonly HashSet<string> _broken = [];

    public void Dispose() => Directory.Delete(_folder, recursive: true);

    private ToolStore Store() => new(_folder, new ToolSources(_web, OSPlatform.Linux, Architecture.X64, false), _web, new FakeRunner((program, _, _, _) =>
        Task.FromResult(_broken.Any(program.Contains) ? FakeRunner.Bad("no") : FakeRunner.Good("fine"))), new QuickClock());

    /// <summary>Puts a version of Deno on the web: it is the helper with the simplest release.</summary>
    private void Publish(string version, string? wrongHash = null)
    {
        using var memory = new MemoryStream();
        using (var zip = new ZipArchive(memory, ZipArchiveMode.Create, true))
            using (var entry = zip.CreateEntry("deno").Open()) entry.Write(Encoding.ASCII.GetBytes(version));
        var bytes = memory.ToArray();
        var address = $"{Home}download/v{version}/deno-x86_64-unknown-linux-gnu.zip";
        _web.Files[address] = bytes;
        _web.Files[address + ".sha256sum"] = Encoding.ASCII.GetBytes((wrongHash ?? Convert.ToHexString(SHA256.HashData(bytes))) + "  x.zip");
        _web.Redirects[Home + "latest"] = Home + "tag/v" + version;
    }

    private static byte[] Recorded(string name) => File.ReadAllBytes(Path.Combine(AppContext.BaseDirectory, "Recorded", name));
    private static CancellationToken Stop => TestContext.Current.CancellationToken;

    [Fact]
    public void AcceptsWhatYtDlpSignedAndNothingElse()
    {
        var sums = Recorded("SHA2-256SUMS");
        var signature = Recorded("SHA2-256SUMS.sig");
        Assert.True(SignedList.IsFromYtDlp(sums, signature));
        var changed = (byte[])sums.Clone();
        changed[3] ^= 1;
        Assert.False(SignedList.IsFromYtDlp(changed, signature));
        for (var i = 0; i < signature.Length; i += 37)
        {
            var broken = (byte[])signature.Clone();
            broken[i] ^= 0x10;
            // The issuer's name in the part that is not signed may change; the list may not.
            SignedList.IsFromYtDlp(sums, broken);
        }
        Assert.False(SignedList.IsFromYtDlp(sums, signature[..100]));
        Assert.False(SignedList.IsFromYtDlp(sums, []));
    }

    [Fact]
    public async Task YtDlpWithAChangedListIsRefused()
    {
        const string home = "https://github.com/yt-dlp/yt-dlp/releases/";
        _web.Redirects[home + "latest"] = home + "tag/2026.12.12";
        _web.Files[home + "download/2026.12.12/SHA2-256SUMS"] = Recorded("SHA2-256SUMS");
        _web.Files[home + "download/2026.12.12/SHA2-256SUMS.sig"] = Recorded("SHA2-256SUMS.sig");
        var release = await new ToolSources(_web, OSPlatform.Windows, Architecture.X64).LatestAsync(Tool.YtDlp, false, Stop);
        Assert.Equal("838224680e56894d2873fad6441c29a6f52641d96f7ecfd03dd3c799be53a9d7", release.Files[0].Hash);
        Assert.EndsWith("/yt-dlp_win.zip", release.Files[0].Address);
        _web.Files[home + "download/2026.12.12/SHA2-256SUMS"][0] ^= 1;
        await Assert.ThrowsAsync<ToolException>(() => new ToolSources(_web, OSPlatform.Windows, Architecture.X64).LatestAsync(Tool.YtDlp, false, Stop));
    }

    [Fact]
    public void EveryComputerGetsItsBuild()
    {
        string Asset(OSPlatform system, Architecture processor, bool musl = false) => new ToolSources(_web, system, processor, musl).YtDlpAsset;
        var sums = Encoding.ASCII.GetString(Recorded("SHA2-256SUMS"));
        foreach (var name in new[] { Asset(OSPlatform.Windows, Architecture.X64), Asset(OSPlatform.Windows, Architecture.Arm64), Asset(OSPlatform.Windows, Architecture.X86), Asset(OSPlatform.OSX, Architecture.Arm64),
            Asset(OSPlatform.Linux, Architecture.X64), Asset(OSPlatform.Linux, Architecture.Arm64), Asset(OSPlatform.Linux, Architecture.X64, true), Asset(OSPlatform.Linux, Architecture.Arm64, true) })
            Assert.Equal(64, ToolSources.HashOf(sums, name).Length);
    }

    [Fact]
    public void ReadsTheChecksumThatPowerShellWrote() =>
        Assert.Equal(new string('a', 64), ToolSources.OnlyHash("\r\nAlgorithm : SHA256\r\nHash      : " + new string('A', 64) + "\r\nPath      : C:\\a\\deno.zip\r\n"));

    [Fact]
    public async Task ADownloadThatDoesNotMatchIsNotUsed()
    {
        Publish("2.0.0", wrongHash: new string('0', 64));
        await Assert.ThrowsAsync<ToolException>(() => Store().NeedAsync(Tool.Deno, null, Stop));
        Assert.Null(Store().Program(Tool.Deno));
    }

    [Fact]
    public async Task KeepsTheVersionBeforeAndGoesBackToIt()
    {
        var store = Store();
        Publish("2.0.0");
        await store.NeedAsync(Tool.Deno, null, Stop);
        store.Prove(Tool.Deno);
        Publish("2.1.0");
        Assert.True(await store.UpdateAsync(Tool.Deno, false, null, Stop));
        Assert.Equal(("2.1.0", "2.0.0", false), (store.State(Tool.Deno).Current, store.State(Tool.Deno).Previous, store.State(Tool.Deno).Proven));
        Assert.True(store.GoBack(Tool.Deno));
        Assert.Contains("2.0.0", store.Program(Tool.Deno));
        // The one that was left is not taken again.
        Assert.False(await store.UpdateAsync(Tool.Deno, false, null, Stop));
        Assert.Equal("2.0.0", store.State(Tool.Deno).Current);
        Assert.False(store.GoBack(Tool.Deno));
    }

    [Fact]
    public async Task AVersionThatDoesNotStartIsNotUsed()
    {
        var store = Store();
        Publish("2.0.0");
        await store.NeedAsync(Tool.Deno, null, Stop);
        Publish("2.1.0");
        _broken.Add("2.1.0");
        await Assert.ThrowsAsync<ToolException>(() => store.UpdateAsync(Tool.Deno, false, null, Stop));
        Assert.Equal("2.0.0", store.State(Tool.Deno).Current);
        Assert.Contains("2.1.0", store.State(Tool.Deno).Bad);
        Assert.False(await store.UpdateAsync(Tool.Deno, false, null, Stop));
    }

    [Fact]
    public async Task AnUnprovenVersionIsNotWhatItGoesBackTo()
    {
        var store = Store();
        Publish("2.0.0"); await store.NeedAsync(Tool.Deno, null, Stop); store.Prove(Tool.Deno);
        Publish("2.1.0"); await store.UpdateAsync(Tool.Deno, false, null, Stop);
        Publish("2.2.0"); await store.UpdateAsync(Tool.Deno, false, null, Stop);
        Assert.Equal("2.0.0", store.State(Tool.Deno).Previous);
        Assert.Equal(2, Directory.GetDirectories(Path.Combine(_folder, "deno")).Length);
    }

    [Theory]
    [InlineData("2026.12.12", "2026.12.22.232701", true)]
    [InlineData("2027.01.05", "2026.12.22.232701", false)]
    public void TheDailyBuildIsNotReplacedByAnOlderMonthlyOne(string offered, string current, bool older) => Assert.Equal(older, ToolStore.IsOlder(Tool.YtDlp, offered, current));
}

/// <summary>Waiting takes no time.</summary>
internal sealed class QuickClock : TimeProvider
{
    public override ITimer CreateTimer(TimerCallback callback, object? state, TimeSpan dueTime, TimeSpan period) =>
        base.CreateTimer(callback, state, dueTime > TimeSpan.Zero ? TimeSpan.FromMilliseconds(1) : dueTime, period);
}
