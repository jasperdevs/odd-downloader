using OddDownloader.Looks;
using System.Windows;
using Xunit;

namespace OddDownloader.Desktop.Tests;

/// <summary>Every window opens in the look of both systems, dark and light.</summary>
public class WindowLookTests
{
    public static TheoryData<string, bool, bool> All()
    {
        var all = new TheoryData<string, bool, bool>();
        foreach (var name in Scenes.Names)
            foreach (var mac in (bool[])[true, false])
                foreach (var dark in (bool[])[true, false])
                    if (Scenes.IsWanted($"{(mac ? "mac" : "linux")}-{(dark ? "dark" : "light")}-{name}")) all.Add(name, mac, dark);
        return all;
    }

    [Theory]
    [MemberData(nameof(All))]
    public void Opens(string name, bool mac, bool dark) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac, dark);
        using var scenes = new Scenes(AppThread.DataFolder, Path.Combine(AppContext.BaseDirectory, "Pictures"));
        var window = scenes.Open(name, Wait);
        Wait();
        AppThread.PutSidebarToTheEdges(window);
        AppThread.Save(window, $"{(mac ? "mac" : "linux")}-{(dark ? "dark" : "light")}-{name}");
        Assert.True(window.IsVisible);
        Assert.InRange(window.ActualWidth, 40, 1920);
        window.Close();
        AppThread.Settle();
    });

    /// <summary>What is looked up comes from another thread.</summary>
    private static void Wait()
    {
        for (int i = 0; i < 12; i++)
        {
            AppThread.Settle();
            Thread.Sleep(20);
        }
    }
}
