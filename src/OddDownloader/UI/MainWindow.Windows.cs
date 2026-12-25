using OddSnap.UI;

namespace OddDownloader.UI;

public partial class MainWindow
{
    partial void PrepareWindow() => WindowReveal.ShowWhenDrawn(this);
}
