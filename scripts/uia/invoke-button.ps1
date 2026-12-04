# 用 UI Automation 直接 Invoke 指定名字的按钮（绕开 DPI / 前台 / 鼠标坐标）。
#
# 必须按 ClassName='Tauri Window' 选窗：同一进程还有一个
# `Tao Thread Event Target`（22x22 的事件靶窗），按 ProcessId 取第一个会选到它。
#
# 用法：powershell -File scripts/uia/invoke-button.ps1 -Name "开始"
param(
    [Parameter(Mandatory = $true)][string]$Name,
    [string]$ProcessName = 'yohu-adbtools'
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

$proc = Get-Process $ProcessName -ErrorAction SilentlyContinue |
    Where-Object { $_.MainWindowHandle -ne 0 } |
    Select-Object -First 1
if (-not $proc) { throw "process $ProcessName not found" }

$root = [System.Windows.Automation.AutomationElement]::RootElement
$pidCond = New-Object System.Windows.Automation.PropertyCondition(
    [System.Windows.Automation.AutomationElement]::ProcessIdProperty, $proc.Id)
$wins = $root.FindAll([System.Windows.Automation.TreeScope]::Children, $pidCond)

$win = $wins | Where-Object { $_.Current.ClassName -eq 'Tauri Window' } | Select-Object -First 1
if (-not $win) { throw 'Tauri Window not found via UIA' }

$btnCond = New-Object System.Windows.Automation.AndCondition(
    (New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
        [System.Windows.Automation.ControlType]::Button)),
    (New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::NameProperty, $Name)))

$btn = $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $btnCond)
if (-not $btn) { throw "button '$Name' not found" }

$pattern = $btn.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
$pattern.Invoke()
"invoked '$Name'"
