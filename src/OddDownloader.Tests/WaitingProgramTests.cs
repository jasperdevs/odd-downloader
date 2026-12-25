using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Tests;

/// <summary>A yt-dlp that is started ahead, with a small script in its place that says back what it was told.</summary>
public sealed class WaitingProgramTests : IDisposable
{
    private readonly string _folder = Directory.CreateTempSubdirectory("odd-downloader-test-").FullName;
    private readonly string _program;
    private static CancellationToken Stop => TestContext.Current.CancellationToken;

    public WaitingProgramTests()
    {
        _program = Path.Combine(_folder, OperatingSystem.IsWindows() ? "echo.cmd" : "echo.sh");
        File.WriteAllText(_program, OperatingSystem.IsWindows()
            ? "@if \"%~2\"==\"--config-locations\" (echo Reading options from STDIN>&2& findstr \"^\") else (echo as usual)\r\n"
            : "#!/bin/sh\nif [ \"$2\" = --config-locations ]; then echo 'Reading options from STDIN' >&2; cat; else echo as usual; fi\n");
        if (!OperatingSystem.IsWindows()) File.SetUnixFileMode(_program, UnixFileMode.UserRead | UnixFileMode.UserWrite | UnixFileMode.UserExecute);
    }

    public void Dispose()
    {
        for (var turn = 0; ; turn++)
        {
            try { Directory.Delete(_folder, recursive: true); return; }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException && turn < 20) { Thread.Sleep(100); }
        }
    }

    [Fact]
    public async Task TheOneThatWaitsGetsTheOptions()
    {
        using var runner = new ProgramRunner();
        string[] options = ["--format", "b[x!='y']", "--", "https://a.example/?a=1&b=%20"];
        Assert.Equal("as usual", Assert.Single((await runner.RunAsync(_program, options, null, Stop)).Output));

        runner.Prepare(_program);
        runner.Prepare(_program);
        // Another question is not for it.
        Assert.Equal("as usual", Assert.Single((await runner.RunAsync(_program, ["--version"], null, Stop)).Output));
        var result = await runner.RunAsync(_program, options, null, Stop);
        Assert.Equal(["'--format'", """'b[x!='"'"'y'"'"']'""", "'https://a.example/?a=1&b=%20'"], result.Output);
        // What it says about waiting is no trouble with the link.
        Assert.Equal((0, 0, 1), (result.ExitCode, result.Errors.Count, runner.Taken));

        Assert.Equal("as usual", Assert.Single((await runner.RunAsync(_program, options, null, Stop)).Output));
        Assert.Equal(1, runner.Taken);
    }

    [Fact]
    public async Task ItDoesNotWaitLongAndEndsWithTheApp()
    {
        var usual = ProgramRunner.LongestWait;
        try
        {
            ProgramRunner.LongestWait = TimeSpan.FromMilliseconds(300);
            using var runner = new ProgramRunner();
            runner.Prepare(_program);
            await Task.Delay(900, Stop);
            await runner.RunAsync(_program, ["-q", "--", "https://a.example/"], null, Stop);
            Assert.Equal(0, runner.Taken);

            ProgramRunner.LongestWait = usual;
            runner.Prepare(_program);
            runner.Dispose();
            runner.Prepare(_program);
            await runner.RunAsync(_program, ["-q", "--", "https://a.example/"], null, Stop);
            Assert.Equal(0, runner.Taken);
        }
        finally { ProgramRunner.LongestWait = usual; }
    }

    [Fact]
    public void OnlyWhatEndsWithALinkIsWritten()
    {
        Assert.Null(YtDlpArgs.AsText(YtDlpArgs.Version()));
        Assert.Null(YtDlpArgs.AsText(["-a", "--", "-x"]));
        Assert.Null(YtDlpArgs.AsText(["a\0b", "--", "https://a.example/"]));
        Assert.DoesNotContain("'--'", YtDlpArgs.AsText(YtDlpArgs.Probe("https://a.example/v", new YtDlpSetup(), false)));
    }
}
