using System.IO;
using System.Windows;
using OddDownloader.Services;
using OddSnap.Toolkit;
using OddSnap.UI;
using static OddDownloader.UI.Parts;

namespace OddSnap;

public partial class App
{
    /// <summary>The resources of the app take some of theirs from the look of the system, so that comes first.</summary>
    static partial void PrepareSystem()
    {
        // On a new account the folder for settings may not be there yet, and then .NET gives no path for it at all.
        Directory.CreateDirectory(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData, Environment.SpecialFolderOption.DoNotVerify));
        try
        {
            Desktop.Current = Platform.Systems.Open();
        }
        catch (InvalidOperationException ex)
        {
            // Without a screen there is only the terminal to say it in.
            Console.Error.WriteLine(ex.Message);
            Environment.Exit(1);
        }

        Theme.OnSystemThemeChanged();
        ApplyFluentControlTheme();
    }

    /// <summary>A Mac only finds the command after a line in a file of the person, so it asks.</summary>
    partial void OfferTerminal()
    {
        if (!TerminalCommand.IsOn || !TerminalCommand.NeedsProfile
            || !ThemedConfirmDialog.Confirm(_window, T("Use it in the terminal too?"), T("Then you can type odddownloader in any new terminal. It needs one new line in ~/.zprofile."), "Add the line", "Not now", danger: false))
            return;
        try { TerminalCommand.AddToProfile(); }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { Log.Write("WARN", "terminal", "The line could not be added.", e); }
    }

    static partial void RunWithoutWindow(string[] args)
    {
        if (args is ["cli", ..])
            Environment.Exit(OddDownloader.Cli.Runner.RunAsync(args[1..]).GetAwaiter().GetResult());
    }

    partial void FollowLook() => Desktop.Current.LookChanged += () => Dispatcher.BeginInvoke(Theme.OnSystemThemeChanged);

    /// <summary>A click on the icon in the Dock of a Mac.</summary>
    partial void ListenForReopen()
    {
        if (Avalonia.Application.Current?.TryGetFeature(typeof(Avalonia.Controls.ApplicationLifetimes.IActivatableLifetime)) is Avalonia.Controls.ApplicationLifetimes.IActivatableLifetime lifetime)
            lifetime.Activated += (_, e) =>
            {
                if (e.Kind == Avalonia.Controls.ApplicationLifetimes.ActivationKind.Reopen)
                    Dispatcher.BeginInvoke(ShowWindow);
            };
    }

    /// <summary>The controls look like those of the system, in its light or dark mode and its accent.</summary>
    internal static void ApplyFluentControlTheme()
    {
        SystemLook.Apply(Theme.IsDark, Theme.AccentFill);
        if (Current is null)
            return;
        Current.Resources[Look.OutlineKey] = Look.Outline;
        Theme.ApplyTo(Current.Resources);
    }
}
