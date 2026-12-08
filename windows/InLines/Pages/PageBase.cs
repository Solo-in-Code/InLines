// SPDX-License-Identifier: GPL-3.0-or-later
using InLines.Services;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Navigation;

namespace InLines.Pages;

/// Pages rebuild their content from NodeService state whenever it changes.
public static class PageHelpers
{
    public static void Attach(Page page, System.Action render)
    {
        void handler() => render();
        page.Loaded += (_, _) => { NodeService.Instance.Changed += handler; render(); };
        page.Unloaded += (_, _) => NodeService.Instance.Changed -= handler;
    }
}
