# 把目标 HWND 真正提到前台并点击客户区坐标（物理像素，相对窗口左上角）。
# 用法：powershell -File scripts/uia/click-hwnd.ps1 -Hwnd 123 -X 95 -Y 593
param(
    [Parameter(Mandatory = $true)][int64]$Hwnd,
    [Parameter(Mandatory = $true)][int]$X,
    [Parameter(Mandatory = $true)][int]$Y,
    [int]$SettleMs = 400
)

$ErrorActionPreference = 'Stop'
Add-Type @'
using System;
using System.Runtime.InteropServices;

public static class YohuClick {
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, IntPtr e);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, IntPtr pid);
    [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool attach);
    [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);

    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }

    /// 跨线程 AttachThreadInput 才能稳定抢到前台（SetForegroundWindow 单独调常被拒）。
    public static void ForceForeground(IntPtr h) {
        ShowWindow(h, 9);
        uint target = GetWindowThreadProcessId(h, IntPtr.Zero);
        uint self = GetCurrentThreadId();
        AttachThreadInput(self, target, true);
        BringWindowToTop(h);
        SetForegroundWindow(h);
        SetWindowPos(h, new IntPtr(-1), 0, 0, 0, 0, 0x0043);
        AttachThreadInput(self, target, false);
    }
}
'@

$h = [IntPtr]$Hwnd
[YohuClick]::ForceForeground($h)
Start-Sleep -Milliseconds 500

if ([YohuClick]::GetForegroundWindow() -ne $h) {
    Write-Warning "foreground is $([YohuClick]::GetForegroundWindow()), expected $h"
}

$r = New-Object YohuClick+RECT
if (-not [YohuClick]::GetWindowRect($h, [ref]$r)) { throw 'GetWindowRect failed' }

$sx = $r.Left + $X
$sy = $r.Top + $Y
[void][YohuClick]::SetCursorPos($sx, $sy)
Start-Sleep -Milliseconds 250
[YohuClick]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)   # LEFTDOWN
Start-Sleep -Milliseconds 70
[YohuClick]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)   # LEFTUP
Start-Sleep -Milliseconds $SettleMs

[void][YohuClick]::SetWindowPos($h, [IntPtr](-2), 0, 0, 0, 0, 0x0043)
"clicked client($X,$Y) -> screen($sx,$sy)"
