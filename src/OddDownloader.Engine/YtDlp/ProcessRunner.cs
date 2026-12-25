using System.Diagnostics;
using System.Text;

namespace OddDownloader.Engine.YtDlp;

public sealed record RunResult(int ExitCode, IReadOnlyList<string> Output, IReadOnlyList<string> Errors);

/// <summary>Starts a program. Tests put recorded output in its place.</summary>
public interface IProgramRunner
{
    /// <param name="onOutput">Called for every line the program writes, while it runs.</param>
    Task<RunResult> RunAsync(string program, IReadOnlyList<string> arguments, Action<string>? onOutput, CancellationToken stop, bool keepOutput = true);
}

public sealed class ProgramRunner : IProgramRunner
{
    /// <summary>More lines than this are not kept: a broken program must not fill the memory.</summary>
    private const int MostLines = 4000;
    private const int MostOutputBytes = 256 * 1024 * 1024;

    /// <summary>The certificates this computer trusts: Debian and Arch, Fedora, openSUSE, Alpine and macOS keep them in different places.</summary>
    internal static string? Certificates { get; } = OperatingSystem.IsWindows() ? null : Array.Find(
        ["/etc/ssl/certs/ca-certificates.crt", "/etc/pki/tls/certs/ca-bundle.crt", "/etc/ssl/ca-bundle.pem", "/etc/ssl/cert.pem"], File.Exists);

    public async Task<RunResult> RunAsync(string program, IReadOnlyList<string> arguments, Action<string>? onOutput, CancellationToken stop, bool keepOutput = true)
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

        using var process = new Process { StartInfo = start, EnableRaisingEvents = true };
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
            if (e.Data is null) return;
            lock (errors)
            {
                if (errors.Count >= MostLines) errors.RemoveAt(0);
                errors.Add(e.Data);
            }
        };

        if (!process.Start()) throw new InvalidOperationException("The program did not start.");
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
