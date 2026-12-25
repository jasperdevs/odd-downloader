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
    public void SaysWhatMakesNoSense(params string[] words) => Assert.Throws<FormatException>(() => CommandLine.Read(words));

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
