using System.Collections.Concurrent;
using System.Text.Json;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using OddDownloader.Looks;
using OddDownloader.Tests;
using OddDownloader.UI;
using Xunit;

namespace OddDownloader.Desktop.Tests;

/// <summary>The app at work, one picture for each thing that changes, for the films on the website. scripts/site/films.py adds
/// the pointer and makes films of them. Only when ODDDOWNLOADER_FILMS says where to: it takes a while.</summary>
public class Films
{
    private const double Scale = 1.6875;
    private static readonly string? Folder = Environment.GetEnvironmentVariable("ODDDOWNLOADER_FILMS");

    /// <summary>One film: its pictures, where the pointer goes before each of them, and how long each stays.</summary>
    private sealed class Film(string name, MainWindow window)
    {
        private readonly List<object> _steps = [];

        public MainWindow Window => window;

        /// <param name="at">What the pointer goes to and clicks, before this can be seen.</param>
        public void Show(int ms, double[]? at = null, bool click = true, bool menu = false)
        {
            // Without a system below it nothing calls this by itself.
            window.Tick();
            AppThread.Settle();
            string file = $"{_steps.Count:00}.png", folder = Path.Combine(Folder!, name);
            Directory.CreateDirectory(folder);
            AppThread.Save(window, _steps.Count.ToString("00"), Scale, folder);
            double[]? over = null;
            if (menu)
            {
                // A menu lies over the window, on a surface of its own.
                var popup = PopupSurface.All.Last();
                AppThread.Save(popup, Path.Combine(folder, "menu-" + file), Scale);
                var corner = Avalonia.VisualExtensions.TranslatePoint(popup.View, default, Avalonia.Controls.TopLevel.GetTopLevel(popup.View)!)!.Value;
                over = [corner.X, corner.Y];
            }

            _steps.Add(new { file, ms, at, click, menu = over });
        }

        public double[] Middle(FrameworkElement of)
        {
            var at = of.TranslatePoint(new Point(of.ActualWidth / 2, of.ActualHeight / 2), window.Surface!.Root);
            return [at.X, at.Y];
        }

        /// <summary>Goes to something, clicks it, and shows what comes of it.</summary>
        public void Click(FrameworkElement on, int ms, Action? instead = null, bool menu = false)
        {
            var at = Middle(on);
            if (instead is not null) instead();
            else on.RaiseEvent(new RoutedEventArgs(ButtonBase.ClickEvent));
            Wait();
            Show(ms, at, menu: menu);
        }

        public T Find<T>(Func<T, bool> which) where T : DependencyObject => Scenes.Find<T>(window).First(which);
        public FrameworkElement Button(string name) => Find<Wpf.Ui.Controls.Button>(b => b.IsVisible && (b.Content as string == name || AutomationProperties.GetName(b) == name));
        public ComboBox Quality => Find<ComboBox>(b => AutomationProperties.GetName(b) == "Quality");
        public CheckBox Box(string name) => Find<CheckBox>(b => AutomationProperties.GetName(b).Contains(name, StringComparison.Ordinal));
        public RadioButton Tab(string name) => Find<RadioButton>(b => b.IsVisible && b.Content as string == name);

        public void Say(Func<string, bool> which, string instead)
        {
            foreach (var text in Scenes.Find<TextBlock>(window).Where(b => which(b.Text)).ToList())
                text.Text = instead;
        }

        public void Tick(CheckBox box, int ms) => Click(box, ms, () =>
        {
            box.IsChecked = box.IsChecked != true;
            box.RaiseEvent(new RoutedEventArgs(ButtonBase.ClickEvent));
        });

        /// <summary>Opens the menu with the qualities and takes one of them.</summary>
        public void Choose(int index, int ms)
        {
            var box = Quality;
            var at = Middle(box);
            Click(box, 500, () => box.IsDropDownOpen = true, menu: true);
            box.IsDropDownOpen = false;
            box.SelectedIndex = index;
            Wait();
            Show(ms, [at[0] - 20, at[1] + 28 + index * 32], menu: false);
        }

        public void Paste(string text, int ms)
        {
            var paste = Middle(Button("Paste"));
            window.AddText(text, typed: false);
            Wait();
            Show(ms, paste);
        }

        public void End() => File.WriteAllText(Path.Combine(Folder!, name, "film.json"), JsonSerializer.Serialize(_steps));
    }

    /// <summary>yt-dlp, played: each download goes as far as it is told.</summary>
    private sealed class Loads
    {
        private readonly ConcurrentDictionary<string, (Action<string>? Say, string Folder, TaskCompletionSource Done)> _all = [];

        public async Task<Engine.YtDlp.RunResult> RunAsync(IReadOnlyList<string> args, Action<string>? say, CancellationToken stop)
        {
            var done = new TaskCompletionSource();
            string folder = args[args.ToList().IndexOf("--paths") + 1];
            // What was looked up before comes as the answer from then, and has the link in it.
            var link = args.ToList().IndexOf("--load-info-json") is >= 0 and var at
                ? JsonDocument.Parse(await File.ReadAllTextAsync(args[at + 1], stop)).RootElement.GetProperty("webpage_url").GetString()! : args[^1];
            _all[link] = (say, folder.StartsWith("home:", StringComparison.Ordinal) ? folder[5..] : folder, done);
            await done.Task.WaitAsync(stop);
            return FakeRunner.Good();
        }

        public void To(string link, double share, long bytes, double speed = 11_400_000)
        {
            if (_all.TryGetValue(link, out var load))
                load.Say?.Invoke(FormattableString.Invariant($"ODD-LOAD\tdownloading\t{(long)(share * bytes)}\t{bytes}\tNA\t{(long)speed}\t{(long)((1 - share) * bytes / speed)}\tNA\tNA"));
        }

        public void End(string link, long bytes, string title, string kind = "mp4")
        {
            var load = _all[link];
            var path = Path.Combine(load.Folder, "00001-0-x." + kind);
            using (var file = File.Create(path))
                file.SetLength(bytes);
            load.Say?.Invoke($"ODD-FILE\t{JsonSerializer.Serialize(path)}\t{JsonSerializer.Serialize(title)}\tNA\tNA\tNA\t\"x\"\tNA");
            load.Done.SetResult();
        }
    }

    public static readonly TheoryData<string> Names = ["hero", "quality", "sound", "part", "list", "many", "queue", "failed", "files", "sites", "general", "again"];

    [Theory]
    [MemberData(nameof(Names))]
    public void Make(string name)
    {
        Assert.SkipWhen(Folder is null, "Only for the website.");
        AppThread.Run(() =>
        {
            AppThread.UseLook(mac: true, dark: true);
            var loads = new Loads();
            using var scenes = new Scenes(AppThread.DataFolder, Path.Combine(AppContext.BaseDirectory, "Pictures"), loads.RunAsync);
            var window = new MainWindow(scenes.Host) { ShowActivated = false };
            window.Show();
            // On a Mac the menu of the system is there, and the title is not.
            ((TextBlock)window.FindName("TitleText")).Visibility = Visibility.Collapsed;
            Wait();
            var film = new Film(name, window);
            Play(name, film, loads, scenes);
            film.End();
            window.Close();
            AppThread.Settle();
        });
    }

    private static void Play(string name, Film film, Loads loads, Scenes scenes)
    {
        const string link = Scenes.Elephants;
        const long bytes = 158_600_000;
        void Load(string of, double from, double to, int steps, int ms, long size = bytes)
        {
            for (int i = 0; i <= steps; i++)
            {
                loads.To(of, from + (to - from) * i / steps, size);
                Wait(24);
                film.Show(ms, click: false);
            }
        }

        switch (name)
        {
            case "hero":
                film.Show(900);
                film.Paste(link, 1300);
                film.Choose(3, 900);
                film.Click(film.Button("Download"), 300);
                Load(link, 0.02, 0.98, 14, 160, 81_600_000);
                loads.End(link, 81_600_000, "Elephants Dream");
                Wait(24);
                film.Show(2200);
                break;
            case "quality":
                film.Paste(link, 900);
                film.Choose(0, 2000);
                film.Choose(2, 2000);
                break;
            case "sound":
                film.Paste(link, 900);
                film.Click(film.Tab("Audio"), 1300, () => film.Tab("Audio").IsChecked = true);
                film.Choose(1, 1000);
                film.Choose(2, 1700);
                break;
            case "part":
                film.Paste(link, 800);
                film.Click(film.Button("Only a part"), 1000);
                film.Tick(film.Box("telephone"), 700);
                film.Tick(film.Box("birds"), 1900);
                break;
            case "list":
                film.Paste("https://videos.example/open-films", 1000);
                film.Tick(film.Box("Llamigos"), 600);
                film.Tick(film.Box("making of"), 900);
                film.Click(film.Button("Download 3 videos"), 1800);
                break;
            case "many":
                film.Show(700);
                film.Paste(string.Join('\n', Enumerable.Range(1, 12).Select(n => "https://videos.example/" + n)), 1100);
                film.Click(film.Tab("Audio"), 1900, () => film.Tab("Audio").IsChecked = true);
                break;
            case "queue":
                scenes.FillQueue();
                Wait(30);
                string first = "https://videos.example/elephants-dream", second = "https://videos.example/gran-dillama";
                for (int i = 0; i < 9; i++)
                {
                    loads.To(first, 0.31 + i * 0.021, bytes);
                    loads.To(second, 0.12 + i * 0.045, 44_000_000, 5_200_000);
                    Wait(24);
                    film.Show(200, click: false);
                }

                film.Click(film.Button("Pause all"), 1300);
                film.Click(film.Button("Resume all"), 1300);
                break;
            case "failed":
                film.Paste("https://videos.example/gone", 1900);
                film.Click(film.Button("Show details"), 2200);
                break;
            case "files" or "sites" or "general":
                string page = char.ToUpperInvariant(name[0]) + name[1..];
                film.Show(700);
                film.Click(film.Tab(page), 1500, () =>
                {
                    film.Window.Open(page);
                    Wait();
                    // The films show a Mac, wherever they are made.
                    film.Say(text => text.Contains("odddownloader-look", StringComparison.Ordinal), "/Users/alex/Downloads");
                    film.Say(text => text.Contains("this works with Firefox", StringComparison.Ordinal), "For videos you can only see when you are signed in.");
                });
                if (name == "files")
                {
                    var on = film.Find<Wpf.Ui.Controls.ToggleSwitch>(b => AutomationProperties.GetName(b) == "Subtitles");
                    film.Click(on, 1900, () => on.IsChecked = true);
                }

                break;
            case "again":
                film.Paste("https://videos.example/open-films", 800);
                film.Click(film.Button("None"), 500);
                film.Tick(film.Box("Llamigos"), 500);
                film.Click(film.Button("Download 1 video"), 600);
                loads.To("https://videos.example/llamigos", 0.5, 46_000_000);
                Wait(24);
                loads.End("https://videos.example/llamigos", 46_000_000, "Caminandes 3: Llamigos");
                Wait(24);
                film.Show(1100, click: false);
                film.Paste("https://videos.example/open-films", 2400);
                break;
        }
    }

    private static void Wait(int turns = 12)
    {
        for (int i = 0; i < turns; i++)
        {
            AppThread.Settle();
            Thread.Sleep(20);
        }
    }
}
