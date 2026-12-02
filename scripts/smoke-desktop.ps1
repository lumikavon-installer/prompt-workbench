param(
    [string]$Executable = (Join-Path $PSScriptRoot '../target/release/prompt-workbench.exe')
)
$ErrorActionPreference = 'Stop'
if (-not $IsWindows -and $env:OS -ne 'Windows_NT') { throw 'This native smoke test requires Windows.' }
$exe = (Resolve-Path $Executable).Path
if (Get-Process -Name 'prompt-workbench' -ErrorAction SilentlyContinue) {
    throw 'Exit the running Prompt Workbench first; this test never closes an existing user session.'
}
if (-not ('DesktopSmokeNative' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class DesktopSmokeNative {
    private delegate bool EnumProc(IntPtr window, IntPtr param);
    [DllImport("user32.dll")] private static extern bool EnumWindows(EnumProc callback, IntPtr param);
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] private static extern int GetWindowText(IntPtr window, StringBuilder text, int count);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr window);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int command);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr wParam, IntPtr lParam);
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
    [DllImport("user32.dll")] private static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] private static extern bool ClientToScreen(IntPtr window, ref Point point);
    public static int NativeTopInset(IntPtr window) {
        Rect rect;
        var origin = new Point();
        if (!GetWindowRect(window, out rect) || !ClientToScreen(window, ref origin)) throw new InvalidOperationException("Cannot inspect frame geometry");
        return origin.Y - rect.Top;
    }
    [DllImport("user32.dll")] private static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    public static IntPtr FindMainWindow(int processId) {
        IntPtr result = IntPtr.Zero;
        EnumWindows((window, param) => {
            uint pid;
            GetWindowThreadProcessId(window, out pid);
            if (pid != processId) return true;
            var title = new StringBuilder(256);
            GetWindowText(window, title, title.Capacity);
            if (title.ToString() == "\u63d0\u793a\u8bcd\u5de5\u4f5c\u53f0" || title.ToString() == "Prompt Workbench") {
                result = window;
                return false;
            }
            return true;
        }, IntPtr.Zero);
        return result;
    }
    public static void ToggleShortcut() {
        keybd_event(0x12, 0, 0, UIntPtr.Zero); // Alt
        keybd_event(0x10, 0, 0, UIntPtr.Zero); // Shift
        keybd_event(0x50, 0, 0, UIntPtr.Zero); // P
        keybd_event(0x50, 0, 2, UIntPtr.Zero);
        keybd_event(0x10, 0, 2, UIntPtr.Zero);
        keybd_event(0x12, 0, 2, UIntPtr.Zero);
    }
}
'@
}
function Assert-Eventually([scriptblock]$Condition, [string]$Name) {
    $deadline = (Get-Date).AddSeconds(15)
    do {
        if (& $Condition) { Write-Output "PASS $Name"; return }
        Start-Sleep -Milliseconds 100
    } while ((Get-Date) -lt $deadline)
    throw "FAIL $Name (15-second deadline)"
}
$oldDataDir = $env:PROMPT_WORKBENCH_DATA_DIR
$fixture = Join-Path ([IO.Path]::GetTempPath()) ('prompt-workbench-desktop-' + [guid]::NewGuid().ToString('N'))
$owned = @()
try {
    $env:PROMPT_WORKBENCH_DATA_DIR = Join-Path $fixture 'data'
    $app = Start-Process -FilePath $exe -ArgumentList '--silent' -PassThru
    $owned += $app.Id
    Assert-Eventually { [DesktopSmokeNative]::FindMainWindow($app.Id) -ne [IntPtr]::Zero } 'main window created'
    $window = [DesktopSmokeNative]::FindMainWindow($app.Id)
    if ([DesktopSmokeNative]::IsWindowVisible($window)) { throw 'FAIL --silent startup showed the window' }
    Write-Output 'PASS --silent startup stays hidden'

    # The HWND exists before WebView/plugin setup finishes. Inspect visibility
    # before retrying the initial key event; pre-registration events are ignored.
    $readyDeadline = (Get-Date).AddSeconds(15)
    while (-not [DesktopSmokeNative]::IsWindowVisible($window) -and (Get-Date) -lt $readyDeadline) {
        [DesktopSmokeNative]::ToggleShortcut()
        Start-Sleep -Milliseconds 250
    }
    Assert-Eventually { [DesktopSmokeNative]::IsWindowVisible($window) } 'Alt+Shift+P shows window'
    # Tao may retain WS_CAPTION for Windows shadow/Snap while extending the client
    # area over it. Measure the real non-client top inset, not that style bit.
    $topInset = [DesktopSmokeNative]::NativeTopInset($window)
    if ($topInset -gt 8) { throw "FAIL native title bar occupies $topInset pixels" }
    Write-Output "PASS native title bar removed (top inset $topInset px)"
    # Observe release before the next global key sequence.
    Start-Sleep -Milliseconds 150
    [DesktopSmokeNative]::ToggleShortcut()
    Assert-Eventually { -not [DesktopSmokeNative]::IsWindowVisible($window) } 'Alt+Shift+P hides window'
    Start-Sleep -Milliseconds 150
    [DesktopSmokeNative]::ToggleShortcut()
    Assert-Eventually { [DesktopSmokeNative]::IsWindowVisible($window) } 'shortcut restores hidden window'
    [DesktopSmokeNative]::ShowWindow($window, 6) | Out-Null
    Assert-Eventually { [DesktopSmokeNative]::IsIconic($window) } 'window minimized'
    Start-Sleep -Milliseconds 150
    [DesktopSmokeNative]::ToggleShortcut()
    Assert-Eventually { [DesktopSmokeNative]::IsWindowVisible($window) -and -not [DesktopSmokeNative]::IsIconic($window) } 'shortcut restores minimized window'
    [DesktopSmokeNative]::PostMessage($window, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
    Assert-Eventually { -not [DesktopSmokeNative]::IsWindowVisible($window) } 'native close hides to tray'
    $app.Refresh()
    if ($app.HasExited) { throw 'FAIL native close exited the process' }
    Write-Output 'PASS process stays resident after close'
    $second = Start-Process -FilePath $exe -PassThru
    $owned += $second.Id
    Assert-Eventually { $second.Refresh(); $second.HasExited } 'second instance exits'
    Assert-Eventually { [DesktopSmokeNative]::IsWindowVisible($window) } 'second launch reveals original window'
    Write-Output 'Desktop smoke checks passed. No autostart registration or model requests were performed.'
} finally {
    foreach ($ownedId in $owned) {
        $p = Get-Process -Id $ownedId -ErrorAction SilentlyContinue
        if ($p -and $p.Path -eq $exe) {
            Stop-Process -Id $ownedId -Force
            $p.WaitForExit(10000) | Out-Null
        }
    }
    $env:PROMPT_WORKBENCH_DATA_DIR = $oldDataDir
    if (Test-Path $fixture) {
        try { Remove-Item -LiteralPath $fixture -Recurse -Force }
        catch { Write-Warning "Temporary fixture retained for inspection: $fixture" }
    }
}
