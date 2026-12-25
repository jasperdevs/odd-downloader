using System.IO.Compression;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Serialization;
using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Engine.Tools;

/// <summary>
/// What is known about one helper. Written next to it as state.json. In types that are saved, properties have "set" and
/// not "init": otherwise a file from an older version, which lacks the newer ones, gives null instead of the default.
/// </summary>
public sealed record ToolState
{
    public string? Current { get; set; }

    /// <summary>The version before, kept until the new one has proved itself and after that until the next.</summary>
    public string? Previous { get; set; }

    /// <summary>True once the current version has done real work.</summary>
    public bool Proven { get; set; }

    /// <summary>Versions that were tried and did not work here. They are not fetched again.</summary>
    public IReadOnlyList<string> Bad { get; set; } = [];

    public DateTimeOffset? CheckedAt { get; set; }
    public DateTimeOffset? InstalledAt { get; set; }
}

[JsonSourceGenerationOptions(WriteIndented = true, PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase)]
[JsonSerializable(typeof(ToolState))]
internal sealed partial class ToolJson : JsonSerializerContext;

public readonly record struct ToolProgress(Tool Tool, long Bytes, long? Total, bool Unpacking);

/// <summary>
/// Keeps the helpers: each version in its own folder, checked before it is unpacked and tried before it is used.
/// The one that worked last stays until a newer one has worked.
/// </summary>
public sealed class ToolStore(string folder, ToolSources sources, IWeb web, IProgramRunner runner, TimeProvider? clock = null)
{
    private readonly TimeProvider _clock = clock ?? TimeProvider.System;
    private readonly Dictionary<Tool, SemaphoreSlim> _locks = Enum.GetValues<Tool>().ToDictionary(t => t, _ => new SemaphoreSlim(1, 1));
    private readonly Lock _files = new();

    /// <summary>Raised on any thread when a helper was installed, updated or put back.</summary>
    public event Action<Tool>? Changed;

    public string Folder => folder;

    public ToolState State(Tool tool)
    {
        lock (_files)
        {
            for (var turn = 1; ; turn++)
            {
                try
                {
                    var path = StatePath(tool);
                    if (!File.Exists(path)) return new ToolState();
                    return JsonSerializer.Deserialize(File.ReadAllText(path), ToolJson.Default.ToolState) ?? new ToolState();
                }
                // The window or a command line may be writing it right now.
                catch (Exception e) when (e is IOException or UnauthorizedAccessException && turn < 10) { Thread.Sleep(10); }
                catch (Exception e) when (e is IOException or JsonException or UnauthorizedAccessException) { return new ToolState(); }
            }
        }
    }

    /// <summary>The program to start, or null when it is not there.</summary>
    public string? Program(Tool tool)
    {
        var version = State(tool).Current;
        return version is null ? null : Find(tool, VersionFolder(tool, version));
    }

    public bool IsReady(Tool tool) => Program(tool) is not null;

    /// <summary>True when it is time to look for a new version again.</summary>
    public bool IsDue(Tool tool)
    {
        var state = State(tool);
        if (state.Current is null) return true;
        // Sites change every week, so yt-dlp is looked at every day. The others hardly matter by the month.
        var wait = tool switch { Tool.YtDlp => TimeSpan.FromHours(20), Tool.Deno => TimeSpan.FromDays(14), _ => TimeSpan.FromDays(90) };
        return state.CheckedAt is not { } last || _clock.GetUtcNow() - last > wait || last > _clock.GetUtcNow();
    }

    /// <summary>Who gets a helper that is missing, for those who ask first. Without it, <see cref="NeedAsync"/> does it at once.</summary>
    public Func<Tool, CancellationToken, Task>? Supply { get; set; }

    /// <summary>Makes sure the helper is there. Looks nowhere when it already is.</summary>
    public async Task<string> NeedAsync(Tool tool, Action<ToolProgress>? progress, CancellationToken stop)
    {
        if (Program(tool) is { } ready) return ready;
        if (Supply is { } supply) await supply(tool, stop).ConfigureAwait(false);
        else await UpdateAsync(tool, daily: false, progress, stop, onlyIfMissing: true).ConfigureAwait(false);
        return Program(tool) ?? throw new ToolException($"{tool} is not there after it was installed.");
    }

    /// <summary>Gets the newest version. Returns true when there was one and it works.</summary>
    public async Task<bool> UpdateAsync(Tool tool, bool daily, Action<ToolProgress>? progress, CancellationToken stop, bool onlyIfMissing = false)
    {
        await _locks[tool].WaitAsync(stop).ConfigureAwait(false);
        try
        {
            using var alone = await LockAsync(tool, stop).ConfigureAwait(false);
            if (onlyIfMissing && Program(tool) is not null) return false;

            var release = await sources.LatestAsync(tool, daily, stop).ConfigureAwait(false);
            var state = State(tool);
            var installed = Program(tool) is not null;
            if (installed && (release.Version == state.Current || state.Bad.Contains(release.Version) || IsOlder(tool, release.Version, state.Current!)))
            {
                Save(tool, state with { CheckedAt = _clock.GetUtcNow() });
                return false;
            }

            var made = await InstallAsync(release, progress, stop).ConfigureAwait(false);
            try
            {
                await TryItAsync(tool, made, stop).ConfigureAwait(false);
            }
            catch (Exception e) when (e is not OperationCanceledException)
            {
                DeleteFolder(VersionFolder(tool, release.Version));
                // The first one has nothing to fall back to, and may work the next time.
                if (installed) Save(tool, state with { Bad = [.. state.Bad.TakeLast(9), release.Version], CheckedAt = _clock.GetUtcNow() });
                throw new ToolException($"{tool} {release.Version} does not start here.", e);
            }

            Save(tool, new ToolState
            {
                Current = release.Version,
                // One that never worked is not worth going back to.
                Previous = installed ? (state.Proven || state.Previous is null ? state.Current : state.Previous) : null,
                Proven = false,
                Bad = state.Bad,
                CheckedAt = _clock.GetUtcNow(),
                InstalledAt = _clock.GetUtcNow(),
            });
            CleanUp(tool);
            Changed?.Invoke(tool);
            return true;
        }
        finally { _locks[tool].Release(); }
    }

    /// <summary>
    /// The window and a command line can want the same helper at the same moment. The second one waits, and then has it.
    /// The system lets go of the file when a program ends, however it ends.
    /// </summary>
    private async Task<FileStream> LockAsync(Tool tool, CancellationToken stop)
    {
        var home = Directory.CreateDirectory(Path.Combine(folder, tool.ToString().ToLowerInvariant())).FullName;
        while (true)
        {
            try { return new FileStream(Path.Combine(home, "installing"), FileMode.OpenOrCreate, FileAccess.ReadWrite, FileShare.None); }
            catch (IOException e) when ((e.HResult & 0xFFFF) is 32 or 33 or 11 or 35) { await Task.Delay(200, stop).ConfigureAwait(false); }
        }
    }

    /// <summary>The current version has done its work, so it is the one to go back to from now on.</summary>
    public void Prove(Tool tool)
    {
        var state = State(tool);
        if (state is { Current: not null, Proven: false }) Save(tool, state with { Proven = true });
    }

    public bool CanGoBack(Tool tool) => State(tool).Previous is { } previous && Find(tool, VersionFolder(tool, previous)) is not null;

    /// <summary>The program of the version before, to see whether that one still works.</summary>
    public string? PreviousProgram(Tool tool) => State(tool).Previous is { } previous ? Find(tool, VersionFolder(tool, previous)) : null;

    /// <summary>Goes back to the version before, and does not take the current one again.</summary>
    public bool GoBack(Tool tool)
    {
        var state = State(tool);
        if (state.Previous is null || Find(tool, VersionFolder(tool, state.Previous)) is null) return false;
        Save(tool, state with
        {
            Current = state.Previous,
            Previous = null,
            Proven = true,
            Bad = state.Current is null ? state.Bad : [.. state.Bad.TakeLast(9), state.Current],
            InstalledAt = _clock.GetUtcNow(),
        });
        Changed?.Invoke(tool);
        return true;
    }

    private async Task<string> InstallAsync(ToolRelease release, Action<ToolProgress>? progress, CancellationToken stop)
    {
        var target = VersionFolder(release.Tool, release.Version);
        var work = Path.Combine(folder, release.Tool.ToString().ToLowerInvariant(), "new-" + Guid.NewGuid().ToString("N")[..8]);
        Directory.CreateDirectory(work);
        try
        {
            var unpacked = Path.Combine(work, "files");
            Directory.CreateDirectory(unpacked);
            long before = 0;
            for (var i = 0; i < release.Files.Count; i++)
            {
                var file = release.Files[i];
                var package = Path.Combine(work, $"package{i}.zip");
                var start = before;
                await SaveCheckedAsync(file, package, (done, total) => progress?.Invoke(new ToolProgress(release.Tool, start + done, total is null ? null : start + total, false)), stop).ConfigureAwait(false);
                before += new FileInfo(package).Length;
                progress?.Invoke(new ToolProgress(release.Tool, before, before, true));
                await UnpackAsync(package, unpacked, release.Tool, stop).ConfigureAwait(false);
                File.Delete(package);
            }

            if (Find(release.Tool, unpacked) is null) throw new ToolException($"{release.Tool} {release.Version} does not have the program in it.");
            DeleteFolder(target);
            await MoveFolderAsync(unpacked, target, stop).ConfigureAwait(false);
            return Find(release.Tool, target)!;
        }
        finally { DeleteFolder(work); }
    }

    /// <summary>A virus scanner that is still reading the new files keeps the folder from being renamed for a moment.</summary>
    private static async Task MoveFolderAsync(string from, string to, CancellationToken stop)
    {
        for (var turn = 1; ; turn++)
        {
            try { Directory.Move(from, to); return; }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException && turn < 12) { await Task.Delay(250 * turn, stop).ConfigureAwait(false); }
        }
    }

    private async Task SaveCheckedAsync(ToolFile file, string path, Action<long, long?> progress, CancellationToken stop)
    {
        if (!file.Address.StartsWith("https://", StringComparison.Ordinal)) throw new ToolException("Not HTTPS: " + file.Address);
        for (var turn = 1; ; turn++)
        {
            try
            {
                await web.SaveAsync(file.Address, path, progress, stop).ConfigureAwait(false);
                string hash;
                await using (var saved = File.OpenRead(path)) hash = Convert.ToHexString(await SHA256.HashDataAsync(saved, stop).ConfigureAwait(false));
                if (hash.Equals(file.Hash, StringComparison.OrdinalIgnoreCase)) return;
                throw new ToolException("The download does not match its checksum: " + file.Address);
            }
            catch (Exception e) when (turn < 3 && e is (HttpRequestException or ToolException) && !stop.IsCancellationRequested)
            {
                await Task.Delay(TimeSpan.FromSeconds(turn * 2), _clock, stop).ConfigureAwait(false);
            }
        }
    }

    private async Task UnpackAsync(string package, string target, Tool tool, CancellationToken stop)
    {
        if (OperatingSystem.IsMacOS())
        {
            // The Mac's own tool keeps the links inside a framework, which .NET turns into files.
            var result = await runner.RunAsync("/usr/bin/ditto", ["-x", "-k", package, target], null, stop).ConfigureAwait(false);
            if (result.ExitCode != 0) throw new ToolException("ditto: " + string.Join(' ', result.Errors));
        }
        else
        {
            var root = Path.GetFullPath(target) + Path.DirectorySeparatorChar;
            using var zip = ZipFile.OpenRead(package);
            foreach (var entry in zip.Entries)
            {
                stop.ThrowIfCancellationRequested();
                if (entry.FullName.EndsWith('/') || !IsNeeded(tool, entry.FullName)) continue;
                var name = tool == Tool.Ffmpeg ? entry.Name : entry.FullName;
                var path = Path.GetFullPath(Path.Combine(target, name));
                if (!path.StartsWith(root, StringComparison.Ordinal)) throw new ToolException("A file that wants to leave its folder: " + entry.FullName);
                Directory.CreateDirectory(Path.GetDirectoryName(path)!);
                entry.ExtractToFile(path, overwrite: true);
            }
        }

        if (!OperatingSystem.IsWindows() && Find(tool, target) is { } program)
        {
            const UnixFileMode run = UnixFileMode.UserRead | UnixFileMode.UserWrite | UnixFileMode.UserExecute | UnixFileMode.GroupRead | UnixFileMode.GroupExecute | UnixFileMode.OtherRead | UnixFileMode.OtherExecute;
            File.SetUnixFileMode(program, run);
        }
        if (!OperatingSystem.IsWindows() && tool == Tool.Ffmpeg)
        {
            foreach (var file in Directory.EnumerateFiles(target, "ff*"))
                File.SetUnixFileMode(file, UnixFileMode.UserRead | UnixFileMode.UserWrite | UnixFileMode.UserExecute);
        }
    }

    /// <summary>Of FFmpeg only the two programs and their libraries: not the player, the manual and the headers.</summary>
    private static bool IsNeeded(Tool tool, string name)
    {
        if (tool != Tool.Ffmpeg) return true;
        var file = name[(name.LastIndexOf('/') + 1)..];
        if (file is "ffmpeg" or "ffprobe" or "ffmpeg.exe" or "ffprobe.exe" or "LICENSE.txt") return true;
        return name.Contains("/bin/", StringComparison.Ordinal) && file.EndsWith(".dll", StringComparison.OrdinalIgnoreCase);
    }

    private async Task TryItAsync(Tool tool, string program, CancellationToken stop)
    {
        using var limit = CancellationTokenSource.CreateLinkedTokenSource(stop);
        // The first start is slow on a Mac and with a virus scanner, which both read every file.
        limit.CancelAfter(TimeSpan.FromMinutes(3));
        try
        {
            IReadOnlyList<string> question = tool switch { Tool.YtDlp => YtDlpArgs.Version(), Tool.Ffmpeg => ["-version"], _ => ["--version"] };
            var result = await runner.RunAsync(program, question, null, limit.Token).ConfigureAwait(false);
            if (result.ExitCode != 0 || result.Output.Count == 0) throw new ToolException($"{program} ended with {result.ExitCode}: {string.Join(' ', result.Errors.TakeLast(3))}");
        }
        catch (OperationCanceledException) when (!stop.IsCancellationRequested) { throw new ToolException(program + " did not answer."); }
    }

    private static string? Find(Tool tool, string place)
    {
        if (!Directory.Exists(place)) return null;
        string[] names = tool switch
        {
            Tool.YtDlp => ["yt-dlp.exe", "yt-dlp_x86.exe", "yt-dlp_arm64.exe", "yt-dlp_macos", "yt-dlp_linux", "yt-dlp_linux_aarch64", "yt-dlp_musllinux", "yt-dlp_musllinux_aarch64", "yt-dlp"],
            Tool.Ffmpeg => ["ffmpeg.exe", "ffmpeg"],
            _ => ["deno.exe", "deno"],
        };
        return names.Select(name => Path.Combine(place, name)).FirstOrDefault(File.Exists);
    }

    /// <summary>A daily yt-dlp is newer than the monthly one, and must not be replaced by it.</summary>
    internal static bool IsOlder(Tool tool, string offered, string current)
    {
        if (tool == Tool.Ffmpeg) return false;
        return Version.TryParse(offered, out var a) && Version.TryParse(current, out var b) && a < b;
    }

    /// <summary>Removes versions nobody needs any more, and leftovers of an install that was cut off.</summary>
    private void CleanUp(Tool tool)
    {
        var state = State(tool);
        var home = Path.Combine(folder, tool.ToString().ToLowerInvariant());
        if (!Directory.Exists(home)) return;
        foreach (var place in Directory.EnumerateDirectories(home))
        {
            var name = Path.GetFileName(place);
            if (name != state.Current && name != state.Previous) DeleteFolder(place);
        }
    }

    internal static string SafeVersion(string version)
    {
        var safe = new string(version.Where(c => char.IsAsciiLetterOrDigit(c) || c is '.' or '_' or '-').ToArray()).Trim('.');
        return safe.Length is 0 or > 60 ? throw new ToolException("Not a version: " + version) : safe;
    }

    private string VersionFolder(Tool tool, string version) => Path.Combine(folder, tool.ToString().ToLowerInvariant(), SafeVersion(version));

    private string StatePath(Tool tool) => Path.Combine(folder, tool.ToString().ToLowerInvariant(), "state.json");

    private void Save(Tool tool, ToolState state)
    {
        lock (_files) Files.SafeFile.WriteText(StatePath(tool), JsonSerializer.Serialize(state, ToolJson.Default.ToolState));
    }

    private static void DeleteFolder(string path)
    {
        // A version that is still running stays until the next time.
        try { if (Directory.Exists(path)) Directory.Delete(path, recursive: true); }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
    }
}
