using OddDownloader.Cli;
using OddDownloader.Engine.Media;

namespace OddDownloader.Tests;

public class CommandLineTests
{
    [Fact]
    public void ReadsWhatWasTyped()
    {
        var line = CommandLine.Read(["https://a.example/1", "-a", "m4a", "--from", "1:20", "--to", "2:05", "--speed", "2M", "-f", "out", "--at-once", "3"]);
        Assert.Equal(Command.Download, line.Command);
        Assert.True(line.Choice.AudioOnly);
        Assert.Equal(AudioKind.M4a, line.Choice.Audio);
        Assert.Equal((80d, 125d), (line.Choice.Part!.Start!.Value, line.Choice.Part.End!.Value));
        Assert.Equal(2_000_000, line.SpeedLimit);
        Assert.Equal(["https://a.example/1"], CommandLine.Read(["-a", "https://a.example/1"]).Links);
    }

    [Theory]
    [InlineData("--exec", "x")]
    [InlineData("not a link")]
    [InlineData("https://a.example/", "-q", "big")]
    [InlineData("https://a.example/", "--from", "2:00", "--to", "1:00")]
    [InlineData("https://a.example/", "--items", "5-2")]
    [InlineData("https://a.example/", "--sign-in", "netscape")]
    [InlineData("https://a.example/", "--from", "1:00", "--chapter", "x")]
    [InlineData("-a")]
    [InlineData("https://a.example/", "--folder", "")]
    [InlineData("https://a.example/", "--name", " ")]
    [InlineData("open", "nothing")]
    public void SaysWhatMakesNoSense(params string[] words) => Assert.Throws<FormatException>(() => CommandLine.Read(words));

    [Fact]
    public void ReadsTheOtherWaysToSayIt()
    {
        Assert.True(CommandLine.Read(["https://a.example/1", "-q", "best"]).Choice.AnyCodec);
        Assert.Equal(720, CommandLine.Read(["https://a.example/1", "-q", "720p"]).Choice.MaxHeight);
        Assert.Equal("-", CommandLine.Read(["-", "--json"]).LinksFrom);
        Assert.Equal("https://a.example/1", Assert.Single(CommandLine.Read(["open", "https://a.example/1"]).Links));
        Assert.Empty(CommandLine.Read(["open"]).Links);
    }

    [Fact]
    public void WritesALineForAProgram()
    {
        using var done = System.Text.Json.JsonDocument.Parse(Runner.OneLine("https://a.example/1", "A \"film\"", ["/x/ä.mp4"], null));
        Assert.True(done.RootElement.GetProperty("done").GetBoolean());
        Assert.Equal("/x/ä.mp4", done.RootElement.GetProperty("files")[0].GetString());
        var missing = Runner.OneLine("https://a.example/1", "", [], new Engine.YtDlp.Failure(Engine.YtDlp.FailureKind.Private, Engine.YtDlp.Remedy.None, "x"));
        Assert.Contains("\"done\":false", missing);
        Assert.Contains("\"reason\":\"Private\"", missing);
        Assert.DoesNotContain('\n', missing);
    }

    [Fact]
    public void TwoAtOnceDoNotShareAFolder()
    {
        var root = Directory.CreateTempSubdirectory("odd-downloader-test-").FullName;
        try
        {
            string first;
            using (var one = CommandLineRun.Start(root))
            using (var two = CommandLineRun.Start(root)) { first = one.Folder; Assert.NotEqual(one.Folder, two.Folder); }
            using var again = CommandLineRun.Start(root);
            Assert.Equal(first, again.Folder);
        }
        finally { Directory.Delete(root, recursive: true); }
    }

    [Theory]
    [InlineData("90", 90d)]
    [InlineData("1:30.5", 90.5)]
    [InlineData("1:02:03", 3723d)]
    [InlineData("1:60", null)]
    [InlineData("-5", null)]
    [InlineData("abc", null)]
    [InlineData("1:2:3:4", null)]
    public void ReadsTimes(string text, double? seconds) => Assert.Equal(seconds, Times.Read(text));
}
