using System.IO;
using Microsoft.Win32;
using OddDownloader.Services;
using Xunit;

namespace OddDownloader.Windows.Tests;

/// <summary>With a key of its own, so that the PATH of whoever runs the tests is left alone.</summary>
public class TerminalCommandTests
{
    [Fact]
    public void AddsItsFolderAndTakesOnlyThatAway()
    {
        const string key = @"Software\OddDownloaderTest";
        const string others = @"%USERPROFILE%\bin;C:\Tools";
        var (keyBefore, folderBefore) = (TerminalCommand.Key, TerminalCommand.Folder);
        try
        {
            (TerminalCommand.Key, TerminalCommand.Folder) = (key, @"C:\Apps\Odd");
            using (var made = Registry.CurrentUser.CreateSubKey(key)) made.SetValue("Path", others, RegistryValueKind.ExpandString);
            string Now() { using var k = Registry.CurrentUser.OpenSubKey(key)!; Assert.Equal(RegistryValueKind.ExpandString, k.GetValueKind("Path")); return (string)k.GetValue("Path", "", RegistryValueOptions.DoNotExpandEnvironmentNames)!; }

            Assert.False(TerminalCommand.IsOn);
            TerminalCommand.Set(true);
            TerminalCommand.Set(true);
            Assert.True(TerminalCommand.IsOn);
            Assert.Equal(others + @";C:\Apps\Odd", Now());
            TerminalCommand.Set(false);
            Assert.Equal(others, Now());
        }
        finally
        {
            (TerminalCommand.Key, TerminalCommand.Folder) = (keyBefore, folderBefore);
            Registry.CurrentUser.DeleteSubKeyTree(key, throwOnMissingSubKey: false);
        }
    }

    [Fact]
    public void TheLogSaysWhereAndNotWhat()
    {
        try { throw new FileNotFoundException(@"C:\Users\me\My private title.mp4"); }
        catch (FileNotFoundException e)
        {
            var text = Log.Describe(new InvalidOperationException("secret", e));
            Assert.Contains("FileNotFoundException", text);
            Assert.Contains(nameof(TheLogSaysWhereAndNotWhat), text);
            Assert.DoesNotContain("private", text);
            Assert.DoesNotContain("secret", text);
        }
    }
}
