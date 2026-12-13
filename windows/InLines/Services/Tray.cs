// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Runtime.InteropServices;

namespace InLines.Services;

/// <summary>
/// InLines' icon in the notification area while it synchronizes in the background: a click opens
/// the window; its menu has Open InLines and Quit InLines. Clicks arrive on the main window's
/// window procedure, which this class hooks.
/// </summary>
public sealed class Tray : IDisposable
{
    private const uint CallbackMessage = Native.WM_APP + 1;
    private const uint IconId = 1;
    private const uint CmdOpen = 1, CmdQuit = 2;

    private readonly IntPtr _hwnd;
    private readonly Action _open;
    private readonly Action _quit;
    private readonly Native.WndProc _proc; // kept alive: Windows calls it
    private readonly IntPtr _previous;
    private readonly uint _taskbarCreated;
    private IntPtr _icon;
    private bool _shown;

    public Tray(IntPtr hwnd, Action open, Action quit)
    {
        _hwnd = hwnd;
        _open = open;
        _quit = quit;
        _proc = WindowProc;
        _previous = Native.SetWindowLongPtr(hwnd, Native.GWLP_WNDPROC, Marshal.GetFunctionPointerForDelegate(_proc));
        // Sent when Explorer restarts: the icon has to be added again.
        _taskbarCreated = Native.RegisterWindowMessageW("TaskbarCreated");
        var ico = Path.Combine(AppContext.BaseDirectory, "Assets", "InLines.ico");
        _icon = Native.LoadImageW(IntPtr.Zero, ico, Native.IMAGE_ICON,
            Native.GetSystemMetrics(Native.SM_CXSMICON), Native.GetSystemMetrics(Native.SM_CYSMICON), Native.LR_LOADFROMFILE);
    }

    private Native.NOTIFYICONDATAW Data() => new()
    {
        cbSize = (uint)Marshal.SizeOf<Native.NOTIFYICONDATAW>(),
        hWnd = _hwnd,
        uID = IconId,
        uFlags = Native.NIF_MESSAGE | Native.NIF_ICON | Native.NIF_TIP,
        uCallbackMessage = CallbackMessage,
        hIcon = _icon,
        szTip = "InLines",
        szInfo = "",
        szInfoTitle = "",
    };

    /// <summary>Shows or removes the icon.</summary>
    public void SetVisible(bool visible)
    {
        if (visible == _shown) return;
        var d = Data();
        Native.Shell_NotifyIconW(visible ? Native.NIM_ADD : Native.NIM_DELETE, ref d);
        _shown = visible;
    }

    private IntPtr WindowProc(IntPtr hwnd, uint msg, IntPtr wParam, IntPtr lParam)
    {
        if (msg == CallbackMessage)
        {
            var e = (uint)(lParam.ToInt64() & 0xFFFF);
            if (e == Native.WM_LBUTTONUP || e == Native.WM_LBUTTONDBLCLK) _open();
            else if (e == Native.WM_RBUTTONUP || e == Native.WM_CONTEXTMENU) ShowMenu();
            return IntPtr.Zero;
        }
        if (msg == _taskbarCreated && _shown)
        {
            _shown = false;
            SetVisible(true);
        }
        return Native.CallWindowProc(_previous, hwnd, msg, wParam, lParam);
    }

    private void ShowMenu()
    {
        var menu = Native.CreatePopupMenu();
        Native.AppendMenuW(menu, Native.MF_STRING, (UIntPtr)CmdOpen, L.Tr("Open InLines"));
        Native.AppendMenuW(menu, Native.MF_SEPARATOR, UIntPtr.Zero, null);
        Native.AppendMenuW(menu, Native.MF_STRING, (UIntPtr)CmdQuit, L.Tr("Quit InLines"));
        Native.GetCursorPos(out var p);
        // Without this the menu does not close when you click elsewhere.
        Native.SetForegroundWindow(_hwnd);
        var cmd = Native.TrackPopupMenuEx(menu,
            Native.TPM_RETURNCMD | Native.TPM_RIGHTBUTTON | Native.TPM_BOTTOMALIGN, p.X, p.Y, _hwnd, IntPtr.Zero);
        Native.DestroyMenu(menu);
        if (cmd == CmdOpen) _open();
        else if (cmd == CmdQuit) _quit();
    }

    public void Dispose()
    {
        SetVisible(false);
        if (_icon != IntPtr.Zero)
        {
            Native.DestroyIcon(_icon);
            _icon = IntPtr.Zero;
        }
    }
}
