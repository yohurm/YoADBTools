# 抓取指定 HWND 的窗口截图（PrintWindow 优先，失败回退 BitBlt）。
# 用法：pwsh -File scripts/uia/capture-hwnd.ps1 -Hwnd 12345 -Out shot.png
param(
    [Parameter(Mandatory = $true)][int64]$Hwnd,
    [Parameter(Mandatory = $true)][string]$Out
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;

public static class YohuCap {
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);

    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }
}
'@

$h = [IntPtr]$Hwnd
[void][YohuCap]::ShowWindow($h, 9)                                     # SW_RESTORE
[void][YohuCap]::SetWindowPos($h, [IntPtr](-1), 0, 0, 0, 0, 0x0043)    # HWND_TOPMOST | NOMOVE | NOSIZE | SHOWWINDOW
Start-Sleep -Milliseconds 700

$r = New-Object YohuCap+RECT
if (-not [YohuCap]::GetWindowRect($h, [ref]$r)) { throw 'GetWindowRect failed' }
$w = $r.Right - $r.Left
$ht = $r.Bottom - $r.Top
if ($w -le 0 -or $ht -le 0) { throw "empty window rect ${w}x${ht}" }

$bmp = New-Object System.Drawing.Bitmap $w, $ht
$g = [System.Drawing.Graphics]::FromImage($bmp)
$hdc = $g.GetHdc()
$printed = [YohuCap]::PrintWindow($h, $hdc, 2)                          # PW_RENDERFULLCONTENT
$g.ReleaseHdc($hdc)

if (-not $printed) {
    $g.CopyFromScreen($r.Left, $r.Top, 0, 0, (New-Object System.Drawing.Size($w, $ht)))
}
$g.Dispose()
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()

[void][YohuCap]::SetWindowPos($h, [IntPtr](-2), 0, 0, 0, 0, 0x0043)    # HWND_NOTOPMOST
"PrintWindow=$printed rect=$($r.Left),$($r.Top) ${w}x${ht} -> $Out"
