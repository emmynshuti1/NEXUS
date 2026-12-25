# Moves the real mouse of Windows, for tests of windows that a page alone cannot test.
# mouse.ps1 idle                          seconds since the last input of a person
# mouse.ps1 click x y | drag x y x2 y2    in pixels of the screen
# mouse.ps1 keys a b c d                presses up to four keys together, by their codes
# mouse.ps1 windows <pid>                 visible windows of a process: left top right bottom class title
param([string]$What, [int]$A, [int]$B, [int]$C, [int]$D)
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class M {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rt, B; }
  [StructLayout(LayoutKind.Sequential)] public struct I { public uint cb, time; }
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool GetLastInputInfo(ref I i);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  public delegate bool E(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(E e, IntPtr l);
  public static uint Idle() { var i = new I { cb = 8 }; GetLastInputInfo(ref i); return unchecked((uint)Environment.TickCount - i.time) / 1000; }
  public static List<string> Windows(uint pid) {
    var v = new List<string>();
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p == pid && IsWindowVisible(h)) { R r; GetWindowRect(h, out r); var c = new StringBuilder(200); var t = new StringBuilder(200); GetClassName(h, c, 200); GetWindowText(h, t, 200); v.Add(r.L + " " + r.T + " " + r.Rt + " " + r.B + " " + c.ToString().Replace(' ', '_') + " " + t); } return true; }, IntPtr.Zero);
    return v;
  }
  public static void Down() { mouse_event(2, 0, 0, 0, UIntPtr.Zero); }
  public static void Up() { mouse_event(4, 0, 0, 0, UIntPtr.Zero); }
  public static void Step() { mouse_event(1, 1, 0, 0, UIntPtr.Zero); }
}
'@
[void][M]::SetProcessDpiAwarenessContext([IntPtr](-4))
switch ($What) {
  'idle' { [M]::Idle() }
  'windows' { [M]::Windows([uint32]$A) }
  'keys' { $all = @($A, $B, $C, $D) | ? { $_ }; foreach ($k in $all) { [M]::keybd_event($k, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }; [array]::Reverse($all); foreach ($k in $all) { [M]::keybd_event($k, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 20 } }
  'click' { [void][M]::SetCursorPos($A, $B); Start-Sleep -Milliseconds 120; [M]::Step(); Start-Sleep -Milliseconds 80; [M]::Down(); Start-Sleep -Milliseconds 60; [M]::Up() }
  'drag' {
    [void][M]::SetCursorPos($A, $B); Start-Sleep -Milliseconds 150; [M]::Down(); Start-Sleep -Milliseconds 120
    for ($i = 1; $i -le 20; $i++) { [void][M]::SetCursorPos($A + ($C - $A) * $i / 20, $B + ($D - $B) * $i / 20); [M]::Step(); Start-Sleep -Milliseconds 25 }
    Start-Sleep -Milliseconds 120; [M]::Up()
  }
}
