# Yohu ADB Tools v6 — UIA 驱动 WebView2 无障碍树的共享助手
# 供 scripts/verify-v6-real.ps1 与 scripts/verify-v6-e2e.ps1 用 dot-source 复用。
# 共享交互契约：窗口绑定、稳定名称查找和可重试的 WebView2 UIA 操作。
#
# 原理：SPI_SETSCREENREADER 强制激活 WebView2 无障碍树 -> UIA 枚举 DOM 元素并按名交互。
# 依赖：UIAutomationClient / UIAutomationTypes（Add-Type）。

Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class SysParam {
    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool SystemParametersInfo(uint uiAction, uint uiParam, IntPtr pvParam, uint fWinIni);
}
"@

if (-not ("YoUiaNative" -as [type])) {
    Add-Type @"
    using System;
    using System.Runtime.InteropServices;
    public static class YoUiaNative {
        [DllImport("user32.dll")]
        public static extern bool EnumWindows(EnumProc callback, IntPtr state);
        [DllImport("user32.dll")]
        public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint processId);
        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool IsWindowVisible(IntPtr hwnd);
        public delegate bool EnumProc(IntPtr hwnd, IntPtr state);
        public static IntPtr FindProcessWindow(int processId) {
            IntPtr found = IntPtr.Zero;
            EnumWindows((hwnd, state) => {
                uint owner;
                GetWindowThreadProcessId(hwnd, out owner);
                if (owner == processId && IsWindowVisible(hwnd)) { found = hwnd; return false; }
                return true;
            }, IntPtr.Zero);
            return found;
        }
    }
"@
}

# 断言计数/失败列表（dot-source 后在调用脚本的 script 作用域内）。
$script:checks = 0
$script:fails = @()

function Assert($name, [bool]$ok) {
    $script:checks++
    if ($ok) { Write-Host "  OK：$name" } else { Write-Host "  FAIL：$name"; $script:fails += $name }
}

function Set-ReaderFlag([bool]$on) {
    [SysParam]::SystemParametersInfo(0x0046, [uint32]$(if ($on) { 1 } else { 0 }), [IntPtr]::Zero, 0) | Out-Null
}

function Wait-AppRoot([int]$procId, [int]$timeoutSec = 30) {
    $deadline = (Get-Date).AddSeconds($timeoutSec)
    while ((Get-Date) -lt $deadline) {
        $windowHandle = [YoUiaNative]::FindProcessWindow($procId)
        if ($windowHandle -ne [IntPtr]::Zero) {
            try {
                $window = [System.Windows.Automation.AutomationElement]::FromHandle($windowHandle)
                $document = $window.FindFirst(
                    [System.Windows.Automation.TreeScope]::Descendants,
                    (New-Object System.Windows.Automation.PropertyCondition(
                        [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
                        [System.Windows.Automation.ControlType]::Document))
                )
                if ($document -and $document.Current.Name -eq "Yohu ADB Tools") { return $document }
            } catch {
                # Window recreation is expected during navigation. Rebind on the next pass.
            }
        }
        Start-Sleep -Milliseconds 500
    }
    throw "WebView2 document not found"
}

function Find-ByName($scope, [string]$name, [bool]$contains = $false, [int]$timeoutSec = 10) {
    $deadline = (Get-Date).AddSeconds($timeoutSec)
    while ((Get-Date) -lt $deadline) {
        $all = $scope.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
        foreach ($e in $all) {
            $n = $e.Current.Name
            if (-not $n) { continue }
            if ($contains -and $n.Contains($name)) { return $e }
            if (-not $contains -and $n -eq $name) { return $e }
        }
        Start-Sleep -Milliseconds 400
    }
    return $null
}

function Find-ButtonNow($scope, [string]$name) {
    $all = $scope.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    foreach ($e in $all) {
        if ($e.Current.Name -eq $name -and $e.Current.ControlType.ProgrammaticName -eq "ControlType.Button") {
            return $e
        }
    }
    return $null
}

function Find-Button($scope, [string]$name, [int]$timeoutSec = 10) {
    $deadline = (Get-Date).AddSeconds($timeoutSec)
    while ((Get-Date) -lt $deadline) {
        $btn = Find-ButtonNow $scope $name
        if ($btn) { return $btn }
        Start-Sleep -Milliseconds 350
    }
    return $null
}

function Find-Edit($scope, [string]$name, [bool]$contains = $false, [int]$timeoutSec = 8) {
    $deadline = (Get-Date).AddSeconds($timeoutSec)
    while ((Get-Date) -lt $deadline) {
        $all = $scope.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
        foreach ($e in $all) {
            if ($e.Current.ControlType.ProgrammaticName -ne "ControlType.Edit") { continue }
            $n = $e.Current.Name
            if (-not $n) { continue }
            if ($contains -and $n.Contains($name)) { return $e }
            if (-not $contains -and $n -eq $name) { return $e }
        }
        Start-Sleep -Milliseconds 350
    }
    return $null
}

function Find-TreeItem($scope, [string]$name, [bool]$contains = $false, [int]$timeoutSec = 10) {
    $deadline = (Get-Date).AddSeconds($timeoutSec)
    while ((Get-Date) -lt $deadline) {
        $all = $scope.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
        foreach ($e in $all) {
            if ($e.Current.ControlType.ProgrammaticName -ne "ControlType.TreeItem") { continue }
            $n = $e.Current.Name
            if (-not $n) { continue }
            if (($contains -and $n.Contains($name)) -or (-not $contains -and $n -eq $name)) { return $e }
        }
        Start-Sleep -Milliseconds 350
    }
    return $null
}

function Expand-TreeGroup($scope, [string]$name, [int]$timeoutSec = 8) {
    $deadline = (Get-Date).AddSeconds($timeoutSec)
    while ((Get-Date) -lt $deadline) {
        $all = $scope.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
        foreach ($e in $all) {
            if ($e.Current.ControlType.ProgrammaticName -ne "ControlType.TreeItem") { continue }
            $n = $e.Current.Name
            if (-not $n -or -not $n.Contains($name)) { continue }
            $expandPattern = $null
            if ($e.TryGetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$expandPattern)) {
                $state = $expandPattern.Current.ExpandCollapseState
                if ($state -eq [System.Windows.Automation.ExpandCollapseState]::Expanded) { return $true }
                if ($state -eq [System.Windows.Automation.ExpandCollapseState]::Collapsed) {
                    try {
                        $expandPattern.Expand()
                        return $true
                    } catch {
                        # DOM 更新中元素可能失效，下一轮重新查找。
                    }
                }
            }
            $buttons = $e.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
            foreach ($button in $buttons) {
                if ($button.Current.ControlType.ProgrammaticName -eq "ControlType.Button" -and $button.Current.Name -eq "展开") {
                    Invoke-Click $button
                    return $true
                }
            }
        }
        Start-Sleep -Milliseconds 350
    }
    return $false
}

function Select-Device($scope, [string]$model, [string]$serial = "", [int]$timeoutSec = 10) {
    # 串号是唯一身份，优先于可能重复的型号。型号只作 UI 未暴露串号时的回退。
    $tokens = @($serial, $model) | Where-Object { $_ -and $_.Length -gt 0 }
    $deadline = (Get-Date).AddSeconds($timeoutSec)
    while ((Get-Date) -lt $deadline) {
        $all = $scope.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
        foreach ($e in $all) {
            if ($e.Current.ControlType.ProgrammaticName -ne "ControlType.ListItem") { continue }
            $n = $e.Current.Name
            if (-not $n) { continue }
            $normalized = ($n -replace '[^\p{L}\p{Nd}]', '').ToUpperInvariant()
            foreach ($token in $tokens) {
                $want = ($token -replace '[^\p{L}\p{Nd}]', '').ToUpperInvariant()
                if ($want -and ($normalized -eq $want -or $normalized.Contains($want) -or $want.Contains($normalized))) {
                    Invoke-Click $e
                    return $true
                }
            }
        }
        Start-Sleep -Milliseconds 350
    }
    return $false
}

function Find-FileEntry($scope, [string]$name, [int]$timeoutSec = 10) {
    $deadline = (Get-Date).AddSeconds($timeoutSec)
    while ((Get-Date) -lt $deadline) {
        $all = $scope.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
        foreach ($e in $all) {
            $type = $e.Current.ControlType.ProgrammaticName
            if ($type -notin @("ControlType.DataItem", "ControlType.ListItem", "ControlType.Custom", "ControlType.Group")) { continue }
            if ($e.Current.Name -eq $name) { return $e }
        }
        Start-Sleep -Milliseconds 350
    }
    return $null
}

function Find-AllByName($scope, [string]$name, [bool]$contains = $false) {
    $out = @()
    $all = $scope.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    foreach ($e in $all) {
        $n = $e.Current.Name
        if ($n -and (($contains -and $n.Contains($name)) -or (-not $contains -and $n -eq $name))) { [void]($out += $e) }
    }
    return ,$out
}

function Invoke-Click($element) {
    $pattern = $null
    if ($element.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) {
        try {
            [void]$pattern.Invoke()
            return
        } catch {
            throw "UIA invoke failed for '$($element.Current.Name)': $($_.Exception.Message)"
        }
    }
    if ($element.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$pattern)) {
        try {
            [void]$pattern.Select()
            return
        } catch {
            throw "UIA selection failed for '$($element.Current.Name)': $($_.Exception.Message)"
        }
    }
    throw "element not invokable: $($element.Current.Name)"
}

function Invoke-ContextMenu($element) {
    if (-not $element) { return $false }
    try {
        $element.SetFocus()
        Add-Type -AssemblyName System.Windows.Forms
        [System.Windows.Forms.SendKeys]::SendWait("+{F10}")
        return $true
    } catch {
        return $false
    }
}

function Set-Value($element, [string]$text) {
    $pattern = $null
    if (-not $element.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$pattern)) {
        throw "element does not support ValuePattern: $($element.Current.ControlType.ProgrammaticName) name=$($element.Current.Name)"
    }
    $pattern.SetValue($text)
}

function Invoke-DialogButton($scope, [string]$dialogName, [string]$buttonName) {
    $hits = Find-AllByName $scope $dialogName
    foreach ($hit in $hits) {
        $btn = Find-ButtonNow $hit $buttonName
        if ($btn) { Invoke-Click $btn; return $true }
    }
    return $false
}
