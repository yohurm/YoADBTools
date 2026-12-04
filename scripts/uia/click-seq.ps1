# 按名字点按钮，并等待，然后报告进程响应性。用于交互回归。
param(
    [Parameter(Mandatory = $true)][string[]]$Names,
    [int]$WaitMs = 1500
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

$proc = Get-Process yohu-adbtools -ErrorAction SilentlyContinue |
    Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $proc) { throw 'app not running' }

$root = [System.Windows.Automation.AutomationElement]::RootElement
$pidCond = New-Object System.Windows.Automation.PropertyCondition(
    [System.Windows.Automation.AutomationElement]::ProcessIdProperty, $proc.Id)
$wins = $root.FindAll([System.Windows.Automation.TreeScope]::Children, $pidCond)
$win = $wins | Where-Object { $_.Current.ClassName -eq 'Tauri Window' } | Select-Object -First 1

foreach ($n in $Names) {
    $btnCond = New-Object System.Windows.Automation.AndCondition(
        (New-Object System.Windows.Automation.PropertyCondition(
            [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
            [System.Windows.Automation.ControlType]::Button)),
        (New-Object System.Windows.Automation.PropertyCondition(
            [System.Windows.Automation.AutomationElement]::NameProperty, $n)))
    $btn = $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $btnCond)
    if (-not $btn) { "MISS '$n'"; continue }
    try {
        $btn.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
        "OK   '$n'"
    } catch {
        "FAIL '$n': $($_.Exception.Message)"
    }
    Start-Sleep -Milliseconds $WaitMs
}
$proc.Refresh()
"responding=$($proc.Responding)"
