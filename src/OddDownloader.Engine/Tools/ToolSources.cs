using System.Net;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;

namespace OddDownloader.Engine.Tools;

public enum Tool { YtDlp, Ffmpeg, Deno }

public static class ToolNames
{
    public static string Name(this Tool tool) => tool switch { Tool.YtDlp => "yt-dlp", Tool.Ffmpeg => "FFmpeg", _ => "Deno" };
}

/// <summary>One file to get, and the SHA-256 it must have.</summary>
public sealed record ToolFile(string Address, string Hash);

public sealed record ToolRelease(Tool Tool, string Version, IReadOnlyList<ToolFile> Files);

/// <summary>A helper that could not be fetched or did not pass its check. The message is for the log.</summary>
public sealed class ToolException(string message, Exception? inner = null) : Exception(message, inner);

/// <summary>The web, for the helpers. Tests put their own in its place.</summary>
public interface IWeb
{
    /// <summary>Where the address leads, without going there.</summary>
    Task<string> RedirectAsync(string address, CancellationToken stop);
    Task<byte[]> BytesAsync(string address, CancellationToken stop);
    Task SaveAsync(string address, string path, Action<long, long?>? progress, CancellationToken stop);
}

public sealed class Web : IWeb
{
    private static readonly HttpClient Following = Create(true);
    private static readonly HttpClient Standing = Create(false);

    private static HttpClient Create(bool follow)
    {
        var client = new HttpClient(new SocketsHttpHandler
        {
            AllowAutoRedirect = follow,
            ConnectTimeout = TimeSpan.FromSeconds(20),
            AutomaticDecompression = DecompressionMethods.All,
            PooledConnectionLifetime = TimeSpan.FromMinutes(5),
        })
        { Timeout = Timeout.InfiniteTimeSpan };
        client.DefaultRequestHeaders.UserAgent.ParseAdd("OddDownloader");
        return client;
    }

    /// <summary>How long a server may take to answer.</summary>
    public TimeSpan Patience { get; init; } = TimeSpan.FromSeconds(60);

    public async Task<string> RedirectAsync(string address, CancellationToken stop)
    {
        using var answer = await InTimeAsync(limit => Standing.GetAsync(address, HttpCompletionOption.ResponseHeadersRead, limit), stop).ConfigureAwait(false);
        var target = answer.Headers.Location ?? throw new HttpRequestException($"No redirect from {address} ({(int)answer.StatusCode}).");
        return new Uri(new Uri(address), target).AbsoluteUri;
    }

    public Task<byte[]> BytesAsync(string address, CancellationToken stop) => InTimeAsync(limit => Following.GetByteArrayAsync(address, limit), stop);

    public async Task SaveAsync(string address, string path, Action<long, long?>? progress, CancellationToken stop)
    {
        using var answer = await InTimeAsync(limit => Following.GetAsync(address, HttpCompletionOption.ResponseHeadersRead, limit), stop).ConfigureAwait(false);
        answer.EnsureSuccessStatusCode();
        if (answer.RequestMessage?.RequestUri?.Scheme != Uri.UriSchemeHttps) throw new HttpRequestException("The download left HTTPS.");
        var total = answer.Content.Headers.ContentLength;
        await using var from = await answer.Content.ReadAsStreamAsync(stop).ConfigureAwait(false);
        await using var to = new FileStream(path, FileMode.Create, FileAccess.Write, FileShare.None, 1 << 16, FileOptions.Asynchronous);
        var buffer = new byte[1 << 17];
        long done = 0;
        while (true)
        {
            // A connection that has gone quiet for a minute is dead.
            using var quiet = CancellationTokenSource.CreateLinkedTokenSource(stop);
            quiet.CancelAfter(TimeSpan.FromMinutes(1));
            int read;
            try { read = await from.ReadAsync(buffer, quiet.Token).ConfigureAwait(false); }
            catch (OperationCanceledException) when (!stop.IsCancellationRequested) { throw new HttpRequestException("The connection went quiet."); }
            if (read == 0) break;
            await to.WriteAsync(buffer.AsMemory(0, read), stop).ConfigureAwait(false);
            done += read;
            progress?.Invoke(done, total);
        }
    }

    /// <summary>.NET says "cancelled" when a server does not answer. That must not look as if the person had cancelled.</summary>
    private async Task<T> InTimeAsync<T>(Func<CancellationToken, Task<T>> ask, CancellationToken stop)
    {
        using var limit = CancellationTokenSource.CreateLinkedTokenSource(stop);
        limit.CancelAfter(Patience);
        try { return await ask(limit.Token).ConfigureAwait(false); }
        catch (OperationCanceledException e) when (!stop.IsCancellationRequested) { throw new HttpRequestException("No answer in time.", e); }
    }
}

/// <summary>Where each helper comes from: its makers' own releases, with the checksums they publish.</summary>
public sealed partial class ToolSources(IWeb web, OSPlatform? system = null, Architecture? processor = null, bool? musl = null)
{
    private readonly OSPlatform _system = system ?? (OperatingSystem.IsWindows() ? OSPlatform.Windows : OperatingSystem.IsMacOS() ? OSPlatform.OSX : OSPlatform.Linux);
    private readonly Architecture _processor = processor ?? RuntimeInformation.OSArchitecture;
    private readonly bool _musl = musl ?? RuntimeInformation.RuntimeIdentifier.Contains("musl", StringComparison.Ordinal);

    [GeneratedRegex("[0-9a-fA-F]{64}")]
    private static partial Regex HashPattern();

    [GeneratedRegex(@"^\d{4}\.\d{1,2}\.\d{1,2}(?:\.\d{1,6})?$")]
    private static partial Regex YtDlpVersion();

    [GeneratedRegex(@"^v\d+\.\d+\.\d+$")]
    private static partial Regex DenoVersion();

    /// <param name="daily">yt-dlp's daily build instead of the monthly one. Its makers recommend it when a site has just changed.</param>
    public Task<ToolRelease> LatestAsync(Tool tool, bool daily, CancellationToken stop) => tool switch
    {
        Tool.YtDlp => YtDlpAsync(daily, stop),
        Tool.Deno => DenoAsync(stop),
        _ => _system == OSPlatform.Windows ? FfmpegForWindowsAsync(stop) : FfmpegForOthersAsync(stop),
    };

    /// <summary>
    /// The folder builds: they start faster than the single file, which unpacks itself into the temp folder every time
    /// and is what antivirus programs complain about.
    /// </summary>
    internal string YtDlpAsset
    {
        get
        {
            if (_system == OSPlatform.OSX) return "yt-dlp_macos.zip";
            if (_system == OSPlatform.Windows)
                return _processor switch { Architecture.Arm64 => "yt-dlp_win_arm64.zip", Architecture.X86 => "yt-dlp_win_x86.zip", _ => "yt-dlp_win.zip" };
            var linux = _musl ? "yt-dlp_musllinux" : "yt-dlp_linux";
            return _processor == Architecture.Arm64 ? linux + "_aarch64.zip" : linux + ".zip";
        }
    }

    private async Task<ToolRelease> YtDlpAsync(bool daily, CancellationToken stop)
    {
        var home = daily ? "https://github.com/yt-dlp/yt-dlp-nightly-builds" : "https://github.com/yt-dlp/yt-dlp";
        var version = LastPart(await web.RedirectAsync(home + "/releases/latest", stop).ConfigureAwait(false));
        if (!YtDlpVersion().IsMatch(version)) throw new ToolException("Not a version of yt-dlp: " + version);

        var folder = $"{home}/releases/download/{version}/";
        var sums = await web.BytesAsync(folder + "SHA2-256SUMS", stop).ConfigureAwait(false);
        var signature = await web.BytesAsync(folder + "SHA2-256SUMS.sig", stop).ConfigureAwait(false);
        if (!SignedList.IsFromYtDlp(sums, signature)) throw new ToolException("The checksums of yt-dlp are not signed by its key.");

        var asset = YtDlpAsset;
        return new ToolRelease(Tool.YtDlp, version, [new ToolFile(folder + asset, HashOf(Encoding.UTF8.GetString(sums), asset))]);
    }

    private async Task<ToolRelease> DenoAsync(CancellationToken stop)
    {
        const string home = "https://github.com/denoland/deno";
        var version = LastPart(await web.RedirectAsync(home + "/releases/latest", stop).ConfigureAwait(false));
        if (!DenoVersion().IsMatch(version)) throw new ToolException("Not a version of Deno: " + version);

        var target = (_processor == Architecture.Arm64 ? "aarch64" : "x86_64")
            + (_system == OSPlatform.Windows ? "-pc-windows-msvc" : _system == OSPlatform.OSX ? "-apple-darwin" : "-unknown-linux-gnu");
        var address = $"{home}/releases/download/{version}/deno-{target}.zip";
        // On Windows this file is what PowerShell prints, elsewhere the usual "hash  name". Both hold one hash.
        var text = Encoding.UTF8.GetString(await web.BytesAsync(address + ".sha256sum", stop).ConfigureAwait(false));
        return new ToolRelease(Tool.Deno, version[1..], [new ToolFile(address, OnlyHash(text))]);
    }

    private async Task<ToolRelease> FfmpegForWindowsAsync(CancellationToken stop)
    {
        // yt-dlp's own builds. The one with libraries is less than half the download of the other.
        const string folder = "https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/";
        var asset = _processor switch
        {
            Architecture.Arm64 => "ffmpeg-master-latest-winarm64-gpl-shared.zip",
            Architecture.X86 => "ffmpeg-master-latest-win32-gpl-shared.zip",
            _ => "ffmpeg-master-latest-win64-gpl-shared.zip",
        };
        var hash = HashOf(Encoding.UTF8.GetString(await web.BytesAsync(folder + "checksums.sha256", stop).ConfigureAwait(false)), asset);
        // These files keep their names and are replaced every day, so the hash is the version.
        return new ToolRelease(Tool.Ffmpeg, hash[..12], [new ToolFile(folder + asset, hash)]);
    }

    private async Task<ToolRelease> FfmpegForOthersAsync(CancellationToken stop)
    {
        // yt-dlp makes no builds for the Mac, and those for Linux come in a format .NET cannot open.
        var place = (_system == OSPlatform.OSX ? "macos/" : "linux/") + (_processor == Architecture.Arm64 ? "arm64" : "amd64");
        var files = new List<ToolFile>();
        var version = "";
        foreach (var name in new[] { "ffmpeg.zip", "ffprobe.zip" })
        {
            var address = await web.RedirectAsync($"https://ffmpeg.martin-riedl.de/redirect/latest/{place}/release/{name}", stop).ConfigureAwait(false);
            if (!address.StartsWith("https://ffmpeg.martin-riedl.de/", StringComparison.Ordinal)) throw new ToolException("FFmpeg moved to " + address);
            files.Add(new ToolFile(address, OnlyHash(Encoding.UTF8.GetString(await web.BytesAsync(address + ".sha256", stop).ConfigureAwait(false)))));
            version = address.Split('/')[^2];
        }
        return new ToolRelease(Tool.Ffmpeg, ToolStore.SafeVersion(version), files);
    }

    private static string LastPart(string address) => address[(address.LastIndexOf('/') + 1)..];

    internal static string HashOf(string list, string name)
    {
        foreach (var line in list.Split('\n'))
        {
            var parts = line.Trim().Split(' ', 2, StringSplitOptions.TrimEntries | StringSplitOptions.RemoveEmptyEntries);
            if (parts.Length == 2 && parts[1].TrimStart('*') == name && HashPattern().IsMatch(parts[0]) && parts[0].Length == 64) return parts[0].ToLowerInvariant();
        }
        throw new ToolException("No checksum for " + name);
    }

    internal static string OnlyHash(string text)
    {
        var found = HashPattern().Matches(text);
        return found.Count == 1 ? found[0].Value.ToLowerInvariant() : throw new ToolException("Not one checksum but " + found.Count);
    }
}
