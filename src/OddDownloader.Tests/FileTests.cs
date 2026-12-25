using System.Text;
using OddDownloader.Engine.Files;

namespace OddDownloader.Tests;

public sealed class FileTests : IDisposable
{
    private readonly string _folder = Directory.CreateTempSubdirectory("odd-downloader-test-").FullName;
    public void Dispose() => Directory.Delete(_folder, recursive: true);

    [Theory]
    [InlineData("A normal title", "A normal title")]
    [InlineData("What? 1/2: \"Yes\" <b> | *", "What 1-2 - 'Yes' (b)")]
    [InlineData("..\\..\\Windows\\evil", "Windows-evil")]
    [InlineData("../../etc/passwd", "etc-passwd")]
    [InlineData("line one\nline two\t end. ", "line one line two end")]
    [InlineData("CON", "_CON")]
    [InlineData("nul.mp4", "_nul.mp4")]
    [InlineData("", "abc123")]
    [InlineData("???", "abc123")]
    [InlineData("...", "abc123")]
    [InlineData("exe.\u202Egpj", "exe.gpj")]
    [InlineData("日本語のタイトル 🎬", "日本語のタイトル 🎬")]
    [InlineData("%TEMP% $HOME `x` & del", "%TEMP% $HOME `x` & del")]
    [InlineData("-rf", "rf")]
    [InlineData("Live 2026-12-25 05:44", "Live 2026-12-25 05.44")]
    public void MakesAName(string title, string expected) => Assert.Equal(expected, FileNames.From(title, "abc123"));

    [Theory]
    [InlineData("a")]
    [InlineData("é")]
    [InlineData("日")]
    [InlineData("👨‍👩‍👧‍👦")]
    public void LongTitlesFitEverywhereAndCharactersStayWhole(string letter)
    {
        var name = FileNames.From(string.Concat(Enumerable.Repeat(letter, 500)));
        Assert.InRange(Encoding.UTF8.GetByteCount(name), 100, FileNames.LongestBytes);
        Assert.Empty(name.TrimEnd('…').Replace(letter, ""));
        Assert.EndsWith(" (2)", FileNames.WithNumber(name, 2));
        File.Create(Path.Combine(_folder, FileNames.WithNumber(name, 9999) + ".mp4")).Dispose();
    }

    [Fact]
    public void AHalfCharacterDoesNotBreakIt() => Assert.Equal("ab", FileNames.From("a\ud83db"));

    [Fact]
    public void NeverReplacesAFile()
    {
        var target = Path.Combine(_folder, "target");
        Directory.CreateDirectory(target);
        File.WriteAllText(Path.Combine(target, "Film.mp4"), "mine");
        for (var i = 2; i <= 3; i++)
        {
            var from = Path.Combine(_folder, "work" + i);
            File.WriteAllText(from, "new" + i);
            Assert.Equal(Path.Combine(target, $"Film ({i}).mp4"), SafeFile.MoveIntoPlace(from, target, "Film", ".mp4"));
            Assert.False(File.Exists(from));
        }
        Assert.Equal("mine", File.ReadAllText(Path.Combine(target, "Film.mp4")));
    }

    [Fact]
    public void WritesAndReplacesItsOwnFiles()
    {
        var path = Path.Combine(_folder, "deep", "state.json");
        SafeFile.WriteText(path, "1");
        SafeFile.WriteText(path, "2");
        Assert.Equal("2", File.ReadAllText(path));
        Assert.Single(Directory.GetFiles(Path.GetDirectoryName(path)!));
    }
}
