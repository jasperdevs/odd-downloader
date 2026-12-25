using System.Diagnostics;
using System.Text;

namespace OddDownloader.Engine.YtDlp;

public sealed record RunResult(int ExitCode, IReadOnlyList<string> Output, IReadOnlyList<string> Errors);

/// <summary>Starts a program. Tests put recorded output in its place.</summary>
public interface IProgramRunner
{
    /// <param name="onOutput">Called for every line the program writes, while it runs.</param>
    Task<RunResult> RunAsync(string program, IReadOnlyList<string> arguments, Action<string>? onOutput, CancellationToken stop, bool keepOutput = true);

    /// <summary>Starts this yt-dlp already, so that the next run does not have to wait until it is up.</summary>
    void Prepare(string program) { }
}

/// <summary>
/// Starting yt-dlp takes longer than most of what it does. So one can be started ahead: it waits at the point where it
/// reads its options, and gets them as text when there is something to do. That halves the wait. When none is waiting, or
/// when the options are not for it, a program starts as usual.
/// </summary>
public sealed class ProgramRunner : IProgramRunner, IDisposable
{
    /// <summary>What a waiting yt-dlp says, which is not about the link.</summary>
    private const string WaitingNote = "Reading options from STDIN";

    /// <summary>It takes 60 MB while it waits, so not for long.</summary>
    internal static TimeSpan LongestWait { get; set; } = TimeSpan.FromMinutes(1);

    private readonly Lock _one = new();
    private (string Program, Process Process, Timer End)? _waiting;
    private bool _over;

    /// <summary>How many runs did not have to wait for the start. For the tests.</summary>
    internal int Taken { get; private set; }

    public void Prepare(string program)
    {
        lock (_one)
        {
            if (_over || _waiting is { } now && now.Program == program && !now.Process.HasExited) return;
            Drop();
            try
            {
                var process = Start(program, YtDlpArgs.Waiting);
                Timer? end = null;
                end = new Timer(_ => { lock (_one) if (_waiting?.End == end) Drop(); }, null, LongestWait, Timeout.InfiniteTimeSpan);
                _waiting = (program, process, end);
            }
            // Then the next one starts as usual, and says what is wrong.
            catch (Exception e) when (e is System.ComponentModel.Win32Exception or InvalidOperationException or IOException) { }
        }
    }

    private void Drop()
    {
        if (_waiting is not { } old) return;
        _waiting = null;
        old.End.Dispose();
        try { old.Process.Kill(entireProcessTree: true); } catch { /* Already gone. */ }
        old.Process.Dispose();
    }

    /// <summary>The one that waits, with its options, or null.</summary>
    private Process? Take(string program, IReadOnlyList<string> arguments)
    {
        if (YtDlpArgs.AsText(arguments) is not { } text) return null;
        lock (_one)
        {
            if (_waiting is not { } one || one.Program != program) return null;
            _waiting = null;
            one.End.Dispose();
            try
            {
                if (one.Process.HasExited) throw new IOException("It did not wait.");
                one.Process.StandardInput.BaseStream.Write(Encoding.UTF8.GetBytes(text));
                one.Process.StandardInput.Close();
                Taken++;
                return one.Process;
            }
            catch (Exception e) when (e is IOException or InvalidOperationException)
            {
                try { one.Process.Kill(entireProcessTree: true); } catch { /* Already gone. */ }
                one.Process.Dispose();
                return null;
            }
        }
    }

    public void Dispose()
    {
        lock (_one) { _over = true; Drop(); }
    }

    /// <summary>More lines than this are not kept: a broken program must not fill the memory.</summary>
    private const int MostLines = 4000;
    private const int MostOutputBytes = 256 * 1024 * 1024;

    /// <summary>The certificates this computer trusts: Debian and Arch, Fedora, openSUSE, Alpine and macOS keep them in different places.</summary>
    internal static string? Certificates { get; } = OperatingSystem.IsWindows() ? null : Array.Find(
        ["/etc/ssl/certs/ca-certificates.crt", "/etc/pki/tls/certs/ca-bundle.crt", "/etc/ssl/ca-bundle.pem", "/etc/ssl/cert.pem"], File.Exists);

    private static Process Start(string program, IReadOnlyList<string> arguments)
    {
        var start = new ProcessStartInfo
        {
            FileName = program,
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            RedirectStandardInput = true,
            StandardOutputEncoding = new UTF8Encoding(false),
            StandardErrorEncoding = new UTF8Encoding(false),
            WorkingDirectory = Path.GetDirectoryName(program) ?? "",
        };
        // Each argument on its own: no shell reads them, so quotes, spaces and ampersands in a link mean nothing.
        foreach (var argument in arguments) start.ArgumentList.Add(argument);
        start.Environment["PYTHONIOENCODING"] = "utf-8";
        start.Environment["PYTHONUTF8"] = "1";
        start.Environment["NO_COLOR"] = "1";
        // Deno must not look for a newer version of itself or tell anyone that it ran.
        start.Environment["DENO_NO_UPDATE_CHECK"] = "1";
        start.Environment["DENO_NO_PROMPT"] = "1";
        // The FFmpeg for Linux and macOS does not know where the certificates are, and refuses every https link without them.
        if (!start.Environment.ContainsKey("SSL_CERT_FILE") && Certificates is { } certificates) start.Environment["SSL_CERT_FILE"] = certificates;

        var process = new Process { StartInfo = start, EnableRaisingEvents = true };
        if (process.Start()) return process;
        process.Dispose();
        throw new InvalidOperationException("The program did not start.");
    }

    public async Task<RunResult> RunAsync(string program, IReadOnlyList<string> arguments, Action<string>? onOutput, CancellationToken stop, bool keepOutput = true)
    {
        using var process = Take(program, arguments) ?? Start(program, arguments);
        var output = new List<string>();
        var errors = new List<string>();
        long outputBytes = 0;

        process.OutputDataReceived += (_, e) =>
        {
            if (e.Data is null) return;
            if (keepOutput)
            {
                lock (output)
                {
                    outputBytes += e.Data.Length;
                    if (outputBytes <= MostOutputBytes) output.Add(e.Data);
                }
            }
            try { onOutput?.Invoke(e.Data); } catch { /* A listener's mistake must not stop the download. */ }
        };
        process.ErrorDataReceived += (_, e) =>
        {
            if (e.Data is null || e.Data.StartsWith(WaitingNote, StringComparison.Ordinal)) return;
            lock (errors)
            {
                if (errors.Count >= MostLines) errors.RemoveAt(0);
                errors.Add(e.Data);
            }
        };

        process.StandardInput.Close();
        process.BeginOutputReadLine();
        process.BeginErrorReadLine();

        try
        {
            await process.WaitForExitAsync(stop).ConfigureAwait(false);
        }
        catch (OperationCanceledException)
        {
            // yt-dlp starts ffmpeg and Deno; they go with it.
            try { process.Kill(entireProcessTree: true); } catch { /* Already gone. */ }
            try { await process.WaitForExitAsync(CancellationToken.None).WaitAsync(TimeSpan.FromSeconds(10)).ConfigureAwait(false); } catch { /* Give up waiting. */ }
            throw;
        }

        // The last lines arrive after the program has ended.
        process.WaitForExit();
        lock (output) lock (errors) return new RunResult(process.ExitCode, output.ToArray(), errors.ToArray());
    }
}
