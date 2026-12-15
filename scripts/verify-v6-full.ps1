# Yohu ADB Tools v6 — 全功能联调（需设备在线；真机桌面会话运行）
# 用法（应用需关闭）：
#   powershell -ExecutionPolicy Bypass -File scripts/verify-v6-full.ps1
# 覆盖：启动 / 设备扫描 / 终端（库加载/执行/命令管理）/ 文件（浏览/传输/删除）/
#       日志（多会话/过滤/导出）/ 投屏（P0–P3 交互与剪贴板）/ 设置；退出后检查 crash 日志。
# 投屏条目对应 docs/architecture/投屏交互-v6.md §14 的 P0-a…P3-n（共 56 个 id）。
# 65 步里 52 步是投屏：46 步单 id、3 步各覆盖两个 id（P1-c/d、P2-j/k、P3-b/c）、3 步是 P0 前提/开关这类无 id 的铺垫。
# 只靠单测（观察面 ①，无真机动作）的条目不在本脚本里造步骤：
#   P0-e/P0-f（世代丢弃）、P0-g（空批/超长批）、P0-i（控制通道满不阻塞）。
# 需要外部注入手段的条目在检查文本里注明「无手段则记未验证」，不伪装通过：
#   P1-q（adb shell getevent）、P2-l（注入未知 DeviceMessage）、P2-n（需 Android 6 设备）。

param(
    [string]$Exe = (Join-Path $PSScriptRoot "..\target\release\YohuAdbTools.exe")
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $Exe)) {
    throw "未找到 $Exe — 请先 cargo tauri build --no-bundle（在 app/yohu-adbtools 下）"
}

# 共享库：数据目录名（= PRODUCT_NAME / DATA_DIR_NAME）单源
. (Join-Path $PSScriptRoot "verify-lib.ps1")

$logsDir = Join-Path (Join-Path $env:LOCALAPPDATA $ProductDataDir) "logs"
Remove-Item (Join-Path $logsDir "panic-*.log") -ErrorAction SilentlyContinue

Write-Host "== Yohu ADB Tools v6 全功能联调 =="
Write-Host "请确保至少 1 台设备 USB 连接且已授权（adb devices 显示 device）。"
Write-Host ""

$steps = @(
    @{ Name = "启动与设备"; Check = "应用启动；左侧设备栏出现设备卡片（绿点在线 + 型号/串号）；状态栏显示在线数" },
    @{ Name = "设置"; Check = "导航到「设置」；分组卡片带生效徽章（立即/重启/下次采集）；修改 ADB 路径留空并保存（toast 提示已保存）；密度切换立即生效" },
    @{ Name = "终端-库"; Check = "「命令终端」：左侧命令库树显示默认库（组节点带命令数徽章；命令节点悬停显示模板）" },
    @{ Name = "终端-执行"; Check = "选中「型号」点执行 → 结果卡片（命令名 + 通过徽章 + 用时），输出可折叠；选中「查询属性」→ 弹输入框 → 填 ro.product.model → 通过（输出默认展开）" },
    @{ Name = "终端-组"; Check = "选中「设备信息」组点执行 → 3 条命令逐条出结果卡片；多设备时按设备分组（组头汇总徽章）；状态栏任务出现又消失" },
    @{ Name = "终端-管理"; Check = "命令管理：改命令名 → 保存 → 树刷新；再打开改坏正则 → 保存 → 报错且不落盘；取消 → 原库不变" },
    @{ Name = "文件-浏览"; Check = "「文件管理」：面包屑路径栏（/ ▸ sdcard 逐级可点）；双栏：目录（点击下钻）| 文件（名称/大小/修改时间等宽对齐）" },
    @{ Name = "文件-传输"; Check = "上传一个小文件 → 传输卡片（方向图标 + 进度 + 速度）→ 完成徽章 3s 后淡出；下载/新建目录/删除确认框均生效" },
    @{ Name = "日志-采集"; Check = "「日志分析」：点开始 → 状态行采集指示绿点 + 缓冲行数增长；列表滚动出现 logcat 行（级别着色 + 3px 级别左条；点击行选中高亮）" },
    @{ Name = "日志-过滤"; Check = "级别选 W → 列表只剩 W/E/F；Tag 填 ActivityManager → 进一步过滤；关键字高亮命中且检索框 accent 边框" },
    @{ Name = "日志-多会话"; Check = "Ctrl+T 新建按包名会话（选 com.android.systemui）→ 新 Tab 仅该包 PID 行；Tab 右键：重命名/复制会话/关闭其他生效；Ctrl+Tab 切换；Ctrl+W 关闭" },
    @{ Name = "日志-导出"; Check = "导出 → 提示路径 → 用资源管理器打开 txt 内容与过滤一致" },
    @{ Name = "日志-停止"; Check = "点停止 → 采集停止、缓冲保留可继续过滤" },
    # ── 投屏 P0：输入入口与世代 ────────────────────────────────────────────
    @{ Name = "投屏-P0 出画"; Check = "「投屏显示」：选设备点开始 → 舞台出现设备画面（P0 前提：会话 Live）" },
    @{ Name = "投屏-P0-a 点按"; Check = "在舞台单击一个可点控件（如设置齿轮）→ 设备响应一次（Touch DOWN/MOVE/UP；P0-a）" },
    @{ Name = "投屏-P0-b 悬停不注入"; Check = "鼠标在舞台上只移动不按下 → 设备画面**无任何**变化（不发 Touch MOVE；P0-b）" },
    @{ Name = "投屏-P0-d 设备键钮"; Check = "点右侧操作栏「Home」→ 设备回桌面（Key{keycode=3} down+up；P0-d）" },
    @{ Name = "投屏-P0-c 拖动节流"; Check = "按住左键在设备桌面连续拖动 2 秒 → 画面跟手无卡顿、无「设备停在按下」（60Hz 拖动 ≤120 包；P0-c）" },
    @{ Name = "投屏-P0-h 非 Live 静默"; Check = "点「停止」后（会话非 Live）在舞台上狂点/拖动 → **不弹任何 toast、不报错**，只安静无响应（P0-h）" },
    @{ Name = "投屏-P0-j 失控制抬全部"; Check = "按住左键不放 → 点页眉「仅显示」关控制通道 → 设备**不停在按下**（松手后设备可正常点按；P0-j）" },
    # ── 投屏 P1：鼠标 ────────────────────────────────────────────────────
    @{ Name = "投屏-P1-a 右键返回"; Check = "屏亮时右键单击舞台 → 设备页面后退一层（BackOrScreenOn；P1-a）" },
    @{ Name = "投屏-P1-b 右键点亮"; Check = "设备灭屏后右键单击 → 屏幕点亮且**不**后退（P1-b）" },
    @{ Name = "投屏-P1-e 中键 Home"; Check = "中键单击舞台 → 设备回桌面（P1-e）" },
    @{ Name = "投屏-P1-f 第4键"; Check = "鼠标第 4 键单击 → 设备打开多任务/最近任务（APP_SWITCH；P1-f）" },
    @{ Name = "投屏-P1-g 第5键"; Check = "第 5 键单击 → 下拉通知面板；**快速双击** → 展开快捷设置面板（P1-g）" },
    @{ Name = "投屏-P1-c/d 右键策略"; Check = "设置里「鼠标右键」改「转发次级按钮」→ 右键舞台出现设备侧次级按钮效果（Touch action_button=2）；改「忽略」→ 右键无任何效果（P1-c/P1-d）" },
    @{ Name = "投屏-P1-h Shift+右键"; Check = "Shift+右键单击舞台 → 出现设备侧次级按钮效果，且**本页菜单不出现**（P1-h）" },
    @{ Name = "投屏-P1-i 滚轮"; Check = "在设备纵向列表页滚轮向上滚一格 → 列表向上移动（P1-i；滚轮一格行数见 P1-i 实测值）" },
    @{ Name = "投屏-P1-j 微抖不发"; Check = "触控板轻轻蹭一下（远小于一格）→ 设备列表**不动**（小于 1/8 格被吃掉；P1-j）" },
    @{ Name = "投屏-P1-k 饱和"; Check = "触控板连续快滚 20 格以上 → 设备列表按一次大位移滚动且不越界/不反向（Scroll 饱和到 ±WHEEL_MAX_UNITS；P1-k）" },
    @{ Name = "投屏-P1-l letterbox"; Check = "把指针移到画面黑边上滚轮/点击 → 设备**无任何**响应（P1-l）" },
    @{ Name = "投屏-P1-m 设置热更新"; Check = "设置里把「鼠标右键」改为「忽略」并保存（不重启投屏）→ 再右键舞台无任何效果（P1-m）" },
    @{ Name = "投屏-P1-n 仅显示菜单"; Check = "点页眉「仅显示」→ 页眉「更多」里返回/Home/多任务/复制/剪切/粘贴/键盘六项灰掉，点击不生效（P1-n）" },
    @{ Name = "投屏-P1-o 舞台菜单"; Check = "仅显示状态下右键舞台 → 出现本页菜单（截图/全屏可用，控制项灰掉；P1-o）" },
    @{ Name = "投屏-P1-p 菜单抑制"; Check = "可操作状态下右键（含 Shift+右键）→ **不出现** WebView 原生菜单，也不出现本页菜单（P1-p）" },
    @{ Name = "投屏-P1-q toolType"; Check = "（需 adb shell getevent）左键拖动记为 SOURCE_TOUCHSCREEN；右键改为「转发次级按钮」后右键记为 SOURCE_MOUSE（P1-q）" },
    # ── 投屏 P2：剪贴板 ──────────────────────────────────────────────────
    @{ Name = "投屏-P2-a 设备→本机"; Check = "投屏激活时在设备上复制一段文字 → 本机 Ctrl+V 粘出同一段（P2-a）" },
    @{ Name = "投屏-P2-b 开关关"; Check = "设置里关掉「同步设备文本剪贴板」→ 设备复制后本机剪贴板**不变**（P2-b）" },
    @{ Name = "投屏-P2-c 未激活"; Check = "切到别的模块（投屏不激活）→ 设备复制后本机剪贴板不变（P2-c）" },
    @{ Name = "投屏-P2-d 他机复制"; Check = "两台设备时，舞台绑定 A，在 **B** 上复制一段文字 → 本机剪贴板不变（P2-d）" },
    @{ Name = "投屏-P2-o 同文不重复"; Check = "设备上连续两次复制**同一段**文字 → 只弹一次同步 toast，第二次本机剪贴板不变（内容幂等去环；P2-o）" },
    @{ Name = "投屏-P2-e 本机→设备"; Check = "本机复制一段文字 → 投屏捕获开时按 Ctrl+V → 设备输入框出现该文字**且只出现一次**（P2-e）" },
    @{ Name = "投屏-P2-n SDK<24"; Check = "（若有 Android 6 及以下设备）该设备上粘贴 → 与高版本行为一致：只设设备剪贴板 + 转发 Ctrl+V，界面**不宣称**「已粘贴成功」（P2-n）" },
    @{ Name = "投屏-P2-f 空剪贴板"; Check = "清空本机剪贴板后触发粘贴 → 提示「剪贴板没有可粘贴的文本」，设备无变化（P2-f）" },
    @{ Name = "投屏-P2-h 占用失败"; Check = "另一个程序占住剪贴板时设备复制 → 弹出错误语气 toast「剪贴板被占用，未同步」（P2-h）" },
    @{ Name = "投屏-P2-i 载荷无正文"; Check = "（DevTools）订阅 mirror/clipboard → 事件只含 serial/direction/chars/ok/truncated，**无 text**（P2-i）" },
    @{ Name = "投屏-P2-g 超长截断"; Check = "本机复制一段 > 262130 字节的文本（约 9 万汉字）→ 粘贴到设备后提示「已截断到 N 字」，设备收到的内容不超过上限且无乱码（P2-g）" },
    @{ Name = "投屏-P2-j/k ack 与 uhid"; Check = "设备侧回推 ack / uhid 消息后会话仍 Live（不 Failed；P2-j/P2-k）" },
    @{ Name = "投屏-P2-l 未知类型"; Check = "（需注入未知 DeviceMessage type）会话转 Failed 且记录 ProtocolFault，不再解析后续字节（P2-l；无注入手段时跳过并记未验证）" },
    @{ Name = "投屏-P2-m 不阻塞日志"; Check = "粘贴大段文本的同时日志页仍在按节流刷新（剪贴板不阻塞事件分发；P2-m）" },
    # ── 投屏 P3：键盘 ────────────────────────────────────────────────────
    @{ Name = "投屏-P3 捕获开关"; Check = "点页眉「键盘」→ 按钮高亮；再点一次 → 取消高亮（捕获开关）" },
    @{ Name = "投屏-P3-a 字母键"; Check = "捕获开时在设备搜索框按 A → 设备出现 a（Key{keycode=29} down+up；P3-a）" },
    @{ Name = "投屏-P3-b/c 修饰键"; Check = "捕获开时按 Shift+A → 大写 A；按 Ctrl+A → 设备全选（meta_state 生效；P3-b/P3-c）" },
    @{ Name = "投屏-P3-d 重复键"; Check = "捕获开时长按某字母 → 设备连续输入（repeat 非 0；P3-d）" },
    @{ Name = "投屏-P3-e 长文本"; Check = "捕获开时粘贴 350 字节以上 ASCII → 设备完整收到（自动按 300 字节分片；P3-e）" },
    @{ Name = "投屏-P3-f 多字节边界"; Check = "捕获开时粘贴一段含中文、长度正好卡在 300 字节边界的内容 → 设备收到的中文无乱码、无缺字（切点落在字符边界；P3-f）" },
    @{ Name = "投屏-P3-g IME 中文"; Check = "捕获开时用中文输入法上屏「测试」→ 设备输入框出现「测试」（走剪贴板粘贴，非 INJECT_TEXT；P3-g）" },
    @{ Name = "投屏-P3-h 组合期"; Check = "输入法还在候选状态（未上屏）时按其他键 → 设备**无**按键注入（P3-h）" },
    @{ Name = "投屏-P3-i 捕获关放行"; Check = "捕获关时在舞台按 Ctrl+T → 工作台切 Tab，设备无按键（P3-i）" },
    @{ Name = "投屏-P3-j Esc 两段"; Check = "捕获开时按 Esc → 捕获关闭且设备无 Esc；再按一次 Esc → 退出面板内全屏（P3-j）" },
    @{ Name = "投屏-P3-k 失焦抬全部"; Check = "捕获开时按住某键，切到别的窗口 → 回到应用后设备无「按住的键」（P3-k）" },
    @{ Name = "投屏-P3-m 复制注入"; Check = "捕获开时在设备选中文字并按 Ctrl+Alt+C → 设备剪贴板收到选中内容（GetClipboard{copy_key=1}；P3-m）" },
    @{ Name = "投屏-P3-l mac 命令键"; Check = "（macOS）捕获开时按 Cmd+V → 与 Windows 的 Ctrl+V 同一路径，设备粘出本机剪贴板内容（isModKey；P3-l）" },
    @{ Name = "投屏-P3-n 舞台焦点 Ctrl+V"; Check = "不开键盘捕获、焦点在舞台时本机复制一段文字 → 按 Ctrl+V → 设备输入框出现该文字且只出现一次（走 clipboard.paste；控制通道无 Key{keycode=V}；P3-n）" },
    # ── 投屏收尾 ────────────────────────────────────────────────────────
    @{ Name = "投屏-停止"; Check = "点「停止」→ 画面收起为空态、设备侧 scrcpy-server 退出；再点开始可重新出画" }
)

$failures = @()
foreach ($step in $steps) {
    $answer = Read-Host "检查「$($step.Name)」：$($step.Check) [y/N]"
    if ($answer -notmatch '^y') {
        $failures += $step.Name
    }
}

Write-Host ""
$appProcesses = @(Get-Process -Name "YohuAdbTools" -ErrorAction SilentlyContinue)
foreach ($p in $appProcesses) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
Start-Sleep -Seconds 2

$panics = @(Get-ChildItem $logsDir -Filter "panic-*.log" -ErrorAction SilentlyContinue)

Write-Host "== 结果 =="
if ($failures.Count -eq 0 -and $panics.Count -eq 0) {
    Write-Host "v6 全功能联调全绿 （$($steps.Count) 项检查通过，无 crash 日志）"
} else {
    if ($failures.Count -gt 0) {
        Write-Host "未通过项：$($failures -join '、')"
    }
    if ($panics.Count -gt 0) {
        Write-Host "crash 日志：$($panics.Name -join '、')"
    }
    exit 1
}
