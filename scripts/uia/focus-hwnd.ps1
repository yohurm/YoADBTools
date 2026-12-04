# 把目标 HWND 提到前台并按 **DPI 感知** 的物理像素点击客户区坐标。
#
# 为什么必须 DPI 感知：本机 150% 缩放，非感知进程拿到的窗口矩形是虚拟化后的
# 1215x809，而真实客户区是 1822x1213；按虚拟坐标点击会横向偏 ~490px。
# 传入的 -X/-Y 用**截图里的像素**（即虚拟坐标），本脚本负责换算到物理像素。
#
# 用法：powershell -File scripts/uia/focus-hwnd.ps1 -Hwnd 123 [-X 95 -Y 593]
param(
    [Parameter(Mandatory = $true)][int64]$Hwnd,
    [int]$X = -1,
    [int]$Y = -1,
    [int]$SettleMs = 500
)

$ErrorActionPreference = 'Stop'
Add-Type @'
using System;
using System.Runtime.InteropServices;

public static class YohuFocus {
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, IntPtr e);
    [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, IntPtr extra);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();

    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }

    public const byte VK_MENU = 0x12;
    public const uint KEYEVENTF_KEYUP = 0x0002;

    /// 先敲一下 ALT：系统认为「用户刚有输入」，随后 SetForegroundWindow 才不被拒。
    public static bool ForceForeground(IntPtr h) {
        ShowWindow(h, 9);
        keybd_event(VK_MENU, 0, 0, IntPtr.Zero);
        keybd_event(VK_MENU, 0, KEYEVENTF_KEYUP, IntPtr.Zero);
        BringWindowToTop(h);
        SetWindowPos(h, new IntPtr(-1), 0, 0, 0, 0, 0x0043);
        SetForegroundWindow(h);
        SetWindowPos(h, new IntPtr(-2), 0, 0, 0, 0, 0x0043);
        return GetForegroundWindow() == h;
    }
}
'@

# 必须在任何 GetWindowRect 之前调用：否则拿到的是 DPI 虚拟化矩形。
[void][YohuFocus]::SetProcessDPIAware()

$h = [IntPtr]$Hwnd
$dpi = [YohuFocus]::GetDpiForWindow($h)
$scale = if ($dpi -gt 0) { $dpi / 96.0 } else { 1.0 }

$ok = [YohuFocus]::ForceForeground($h)
Start-Sleep -Milliseconds $SettleMs
if (-not $ok) { Write-Warning "foreground=$([YohuFocus]::GetForegroundWindow()) expected=$h" }

if ($X -ge 0 -and $Y -ge 0) {
    $r = New-Object YohuFocus+RECT
    if (-not [YohuFocus]::GetWindowRect($h, [ref]$r)) { throw 'GetWindowRect failed' }
    # -X/-Y 是截图（虚拟）像素 → 乘缩放比得到物理像素。
    $sx = $r.Left + [int][Math]::Round($X * $scale)
    $sy = $r.Top + [int][Math]::Round($Y * $scale)
    [void][YohuFocus]::SetCursorPos($sx, $sy)
    Start-Sleep -Milliseconds 250
    [YohuFocus]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 70
    [YohuFocus]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds $SettleMs
    "clicked client($X,$Y) scale=$scale -> screen($sx,$sy)"
}

"dpi=$dpi scale=$scale foreground_ok=$ok foreground=$([YohuFocus]::GetForegroundWindow()) target=$h"
