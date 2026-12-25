using OddDownloader.Engine.Links;

namespace OddDownloader.Tests;

public class LinkTests
{
    [Theory]
    [InlineData("https://example.com/watch?v=1&t=2", "https://example.com/watch?v=1&t=2")]
    [InlineData("  look: https://example.com/a. Nice!", "https://example.com/a")]
    [InlineData("(https://example.com/Film_(2008))", "https://example.com/Film_(2008)")]
    [InlineData("<https://example.com/a>", "https://example.com/a")]
    [InlineData("example.com/video/1", "https://example.com/video/1")]
    [InlineData("HTTPS://EXAMPLE.com/A", "https://example.com/A")]
    [InlineData("https://пример.рф/видео", "https://пример.рф/%D0%B2%D0%B8%D0%B4%D0%B5%D0%BE")]
    [InlineData("See https://a.example/Rubik's_Cube.mp4", "https://a.example/Rubik's_Cube.mp4")]
    [InlineData("<a href='https://a.example/1'>x</a>", "https://a.example/1")]
    [InlineData("It's 'https://a.example/2'.", "https://a.example/2")]
    public void FindsTheLink(string text, string link) => Assert.Equal(new Uri(link).AbsoluteUri, Assert.Single(LinkReader.Find(text)));

    [Theory]
    [InlineData("")]
    [InlineData(null)]
    [InlineData("hello there")]
    [InlineData("--exec calc.exe")]
    [InlineData("-U")]
    [InlineData("ytsearch:cats")]
    [InlineData("file:///C:/Windows/win.ini")]
    [InlineData("C:\\Users\\me\\video.mp4")]
    [InlineData("javascript:alert(1)")]
    [InlineData("https://user:secret@example.com/")]
    [InlineData("https://")]
    public void RefusesWhatIsNoLink(string? text) => Assert.Empty(LinkReader.Find(text));

    [Theory]
    [InlineData("https://files.example/a/first try.mp4", "https://files.example/a/first%20try.mp4")]
    [InlineData(" https://files.example/My film 2.mkv \r\nhttps://b.example/x", "https://files.example/My%20film%202.mkv|https://b.example/x")]
    [InlineData("https://a.example/x and https://b.example/y.mp4", "https://a.example/x|https://b.example/y.mp4")]
    [InlineData("https://a.example/watch?v=1 look at this.mp4", "https://a.example/watch?v=1")]
    public void SpacesInTheNameOfAFileBelongToIt(string text, string links) => Assert.Equal(links.Split('|'), LinkReader.Find(text));

    [Fact]
    public void TakesManyAndEachOnce()
    {
        var links = LinkReader.Find("https://a.example/1\r\nhttps://a.example/2, https://a.example/1\thttps://b.example/3");
        Assert.Equal(["https://a.example/1", "https://a.example/2", "https://b.example/3"], links);
    }

    [Fact]
    public void StopsAtTheMost() => Assert.Equal(LinkReader.Most, LinkReader.Find(string.Join('\n', Enumerable.Range(0, 2000).Select(i => "https://a.example/" + i))).Count);

    [Theory]
    [InlineData("https://www.youtube.com/watch?v=abc&list=PL1", true)]
    [InlineData("https://youtu.be/abc?list=PL1", true)]
    [InlineData("https://www.youtube.com/playlist?list=PL1", false)]
    [InlineData("https://www.youtube.com/watch?v=abc", false)]
    public void KnowsAVideoThatWasOpenedFromAList(string link, bool expected) => Assert.Equal(expected, LinkReader.IsVideoInList(link));

    [Theory]
    [InlineData("https://m.youtube.com/watch?v=1", true)]
    [InlineData("https://notyoutube.com/watch", false)]
    [InlineData("https://youtube.com.example.org/", false)]
    public void KnowsWhereJavaScriptIsNeeded(string link, bool expected) => Assert.Equal(expected, LinkReader.NeedsJavaScript(link));
}
