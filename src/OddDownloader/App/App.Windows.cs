using Microsoft.Win32;
using OddSnap.Presentation;

namespace OddSnap;

public partial class App
{
    partial void FollowLook()
    {
        SystemEvents.UserPreferenceChanged += LookChanged;
        Exit += (_, _) => SystemEvents.UserPreferenceChanged -= LookChanged;
    }

    private void LookChanged(object sender, UserPreferenceChangedEventArgs e)
    {
        if (e.Category is UserPreferenceCategory.Color or UserPreferenceCategory.General or UserPreferenceCategory.VisualStyle or UserPreferenceCategory.Accessibility)
            Dispatcher.BeginInvoke(Theme.OnSystemThemeChanged);
    }
}
