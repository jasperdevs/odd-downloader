using System.Globalization;

namespace OddDownloader.Engine.Media;

/// <summary>Which videos of a list: "1-5,8".</summary>
public static class ItemNumbers
{
    public static HashSet<int> Read(string text)
    {
        var numbers = new HashSet<int>();
        foreach (var piece in text.Split(',', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries))
        {
            var ends = piece.Split('-');
            if (ends.Length > 2 || !int.TryParse(ends[0], NumberStyles.AllowLeadingWhite | NumberStyles.AllowTrailingWhite, CultureInfo.InvariantCulture, out var first)
                || !int.TryParse(ends[^1], NumberStyles.AllowLeadingWhite | NumberStyles.AllowTrailingWhite, CultureInfo.InvariantCulture, out var last)
                || first < 1 || last < first || last > 100000)
                throw new FormatException($"\"{text}\" is not a list of numbers such as 1-5,8.");
            for (var i = first; i <= last; i++) numbers.Add(i);
        }
        return numbers.Count > 0 ? numbers : throw new FormatException("Numbers such as 1-5,8 are needed.");
    }
}
