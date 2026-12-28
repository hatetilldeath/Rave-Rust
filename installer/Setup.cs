using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using System.Windows.Forms;
using Microsoft.Win32;

static class Native
{
    internal const int WM_NCLBUTTONDOWN = 0x00A1;
    internal const int HTCAPTION = 2;
    internal const int CS_DROPSHADOW = 0x00020000;
    internal const int DWMWA_WINDOW_CORNER_PREFERENCE = 33;
    internal const int DWMWA_BORDER_COLOR = 34;
    internal const int DWMWCP_ROUND = 2;
    internal const int DWMWA_USE_IMMERSIVE_DARK_MODE = 20;

    [DllImport("user32.dll")]
    internal static extern bool ReleaseCapture();

    [DllImport("user32.dll")]
    internal static extern IntPtr SendMessage(IntPtr hWnd, int msg, int wParam, int lParam);

    [DllImport("dwmapi.dll")]
    internal static extern int DwmSetWindowAttribute(IntPtr hwnd, int attr, ref int attrValue, int attrSize);

    [DllImport("user32.dll")]
    internal static extern bool SetProcessDPIAware();

    [DllImport("shcore.dll")]
    internal static extern int SetProcessDpiAwareness(int awareness);

    private static readonly bool win11 = DetectWin11();

    internal static bool IsWin11() { return win11; }

    private static bool DetectWin11()
    {
        try
        {
            using (RegistryKey k = Registry.LocalMachine.OpenSubKey(@"SOFTWARE\Microsoft\Windows NT\CurrentVersion"))
            {
                if (k != null)
                {
                    int build = 0;
                    if (int.TryParse(k.GetValue("CurrentBuildNumber") as string, out build))
                        return build >= 22000;
                }
            }
        }
        catch { }
        return false;
    }

    internal static void EnableDpiAwareness()
    {
        try
        {
            SetProcessDpiAwareness(1);
            return;
        }
        catch { }
        try { SetProcessDPIAware(); } catch { }
    }

    internal static void ApplyRoundedDarkFrame(IntPtr hwnd)
    {
        try
        {
            int dark = 1;
            DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, ref dark, sizeof(int));
        }
        catch { }
        try
        {
            int pref = DWMWCP_ROUND;
            DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, ref pref, sizeof(int));
        }
        catch { }
        try
        {
            int border = 0x001E1E1E;
            DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, ref border, sizeof(int));
        }
        catch { }
    }
}

static class Ui
{
    internal static readonly Color Bg = Color.FromArgb(10, 10, 10);
    internal static readonly Color Field = Color.FromArgb(20, 20, 20);
    internal static readonly Color FieldHover = Color.FromArgb(28, 28, 28);
    internal static readonly Color Border = Color.FromArgb(38, 38, 38);
    internal static readonly Color Text = Color.FromArgb(245, 245, 245);
    internal static readonly Color Muted = Color.FromArgb(136, 136, 136);
    internal static readonly Color Dim = Color.FromArgb(92, 92, 92);
    internal static readonly Color Danger = Color.FromArgb(229, 72, 77);
    internal static readonly Color DangerHover = Color.FromArgb(210, 56, 61);
    internal static readonly Color CloseHover = Color.FromArgb(196, 43, 28);
    internal static readonly Color Warn = Color.FromArgb(245, 194, 66);

    internal static GraphicsPath RoundedRect(RectangleF r, float radius)
    {
        GraphicsPath path = new GraphicsPath();
        float d = radius * 2f;
        if (d > r.Width) d = r.Width;
        if (d > r.Height) d = r.Height;
        if (d <= 0.1f)
        {
            path.AddRectangle(r);
            return path;
        }
        path.AddArc(r.X, r.Y, d, d, 180f, 90f);
        path.AddArc(r.Right - d, r.Y, d, d, 270f, 90f);
        path.AddArc(r.Right - d, r.Bottom - d, d, d, 0f, 90f);
        path.AddArc(r.X, r.Bottom - d, d, d, 90f, 90f);
        path.CloseFigure();
        return path;
    }

    private static readonly string fontReg = PickFont(new string[] { "Segoe UI Variable Text", "Segoe UI" });
    private static readonly string fontSemi = PickFont(new string[] { "Segoe UI Variable Text Semibold", "Segoe UI Semibold", "Segoe UI" });
    private static readonly string fontDisp = PickFont(new string[] { "Segoe UI Variable Display Semib", "Segoe UI Semibold", "Segoe UI" });

    private static string PickFont(string[] candidates)
    {
        try
        {
            using (InstalledFontCollection fc = new InstalledFontCollection())
            {
                FontFamily[] fams = fc.Families;
                for (int c = 0; c < candidates.Length; c++)
                {
                    for (int i = 0; i < fams.Length; i++)
                    {
                        if (string.Equals(fams[i].Name, candidates[c], StringComparison.OrdinalIgnoreCase))
                            return fams[i].Name;
                    }
                }
            }
        }
        catch { }
        return "Segoe UI";
    }

    internal static Font FontReg(float pt)
    {
        return new Font(fontReg, pt, FontStyle.Regular, GraphicsUnit.Point);
    }

    internal static Font FontSemi(float pt)
    {
        // Named *Semibold families are already weight 600; only add Bold if falling back to plain Segoe UI
        FontStyle st = (string.Equals(fontSemi, "Segoe UI", StringComparison.OrdinalIgnoreCase)) ? FontStyle.Bold : FontStyle.Regular;
        return new Font(fontSemi, pt, st, GraphicsUnit.Point);
    }

    internal static Font FontDisp(float pt)
    {
        FontStyle st = (string.Equals(fontDisp, "Segoe UI", StringComparison.OrdinalIgnoreCase)) ? FontStyle.Bold : FontStyle.Regular;
        return new Font(fontDisp, pt, st, GraphicsUnit.Point);
    }

    internal static void DrawText(Graphics g, string text, Font font, RectangleF rect, Color color, TextFormatFlags flags)
    {
        Rectangle r = new Rectangle((int)Math.Round(rect.X), (int)Math.Round(rect.Y), (int)Math.Round(rect.Width), (int)Math.Round(rect.Height));
        TextRenderer.DrawText(g, text, font, r, color, flags | TextFormatFlags.NoPrefix | TextFormatFlags.NoPadding);
    }

    internal static void DrawRaveLogo(Graphics g, float centerX, float topY, float height, Color color)
    {
        float s = height / 100f;
        float gap = 5f * s;
        float totalW = (60.8f + 100f + 67.4f + 93.8f) * s + gap * 3f;
        float x = centerX - totalW / 2f;

        GraphicsState state = g.Save();
        g.SmoothingMode = SmoothingMode.AntiAlias;
        using (SolidBrush br = new SolidBrush(color))
        using (GraphicsPath pr = BuildLetterR())
        using (GraphicsPath pa = BuildLetterUp())
        using (GraphicsPath pv = BuildLetterDown())
        using (GraphicsPath pe = BuildLetterE())
        {
            GraphicsPath[] parts = new GraphicsPath[] { pr, pa, pv, pe };
            float[] offsets = new float[] { -19.6f, 0f, -16.3f, -3.1f };
            float[] widths = new float[] { 60.8f, 100f, 67.4f, 93.8f };

            float curX = x;
            for (int i = 0; i < parts.Length; i++)
            {
                using (Matrix m = new Matrix())
                {
                    m.Translate(curX + offsets[i] * s, topY);
                    m.Scale(s, s);
                    parts[i].Transform(m);
                    g.FillPath(br, parts[i]);
                }
                curX += widths[i] * s + gap;
            }
        }
        g.Restore(state);
    }

    private static GraphicsPath BuildLetterR()
    {
        GraphicsPath p = new GraphicsPath();
        p.StartFigure();
        p.AddBezier(74.8f, 28.3f, 76.2f, 28.4f, 77.6f, 28.7f, 79.0f, 29.1f);
        p.AddLine(79.0f, 29.1f, 80.4f, 0.8f);
        p.AddBezier(80.4f, 0.8f, 79.6f, 0.5f, 78.6f, 0.3f, 77.4f, 0.2f);
        p.AddBezier(77.4f, 0.2f, 76.1f, 0.1f, 74.8f, 0.0f, 73.5f, 0.0f);
        p.AddBezier(73.5f, 0.0f, 67.5f, 0.0f, 62.2f, 1.6f, 57.7f, 4.7f);
        p.AddBezier(57.7f, 4.7f, 53.1f, 7.8f, 49.6f, 11.9f, 47.2f, 16.9f);
        p.AddLine(47.2f, 16.9f, 46.8f, 16.9f);
        p.AddLine(46.8f, 16.9f, 46.8f, 2.9f);
        p.AddLine(46.8f, 2.9f, 19.6f, 2.9f);
        p.AddLine(19.6f, 2.9f, 19.6f, 100.0f);
        p.AddLine(19.6f, 100.0f, 48.0f, 100.0f);
        p.AddLine(48.0f, 100.0f, 48.0f, 50.1f);
        p.AddBezier(48.0f, 50.1f, 48.0f, 48.2f, 48.4f, 45.9f, 49.2f, 43.3f);
        p.AddBezier(49.2f, 43.3f, 50.0f, 40.7f, 51.2f, 38.3f, 53.0f, 36.1f);
        p.AddBezier(53.0f, 36.1f, 54.8f, 33.9f, 57.1f, 32.0f, 60.0f, 30.5f);
        p.AddBezier(60.0f, 30.5f, 62.9f, 28.9f, 66.5f, 28.2f, 70.8f, 28.2f);
        p.AddBezier(70.8f, 28.2f, 72.1f, 28.1f, 73.4f, 28.2f, 74.8f, 28.3f);
        p.CloseFigure();
        return p;
    }

    private static GraphicsPath BuildLetterUp()
    {
        GraphicsPath p = new GraphicsPath();
        p.AddPolygon(new PointF[]
        {
            new PointF(62.7f, 0.7f),
            new PointF(38.2f, 0.7f),
            new PointF(0.1f, 99.3f),
            new PointF(26.8f, 99.3f),
            new PointF(49.5f, 29.4f),
            new PointF(50.1f, 29.4f),
            new PointF(72.9f, 99.3f),
            new PointF(99.9f, 99.3f)
        });
        return p;
    }

    private static GraphicsPath BuildLetterDown()
    {
        GraphicsPath p = new GraphicsPath();
        p.AddPolygon(new PointF[]
        {
            new PointF(49.3f, 100.0f),
            new PointF(83.7f, 0.0f),
            new PointF(16.3f, 0.0f)
        });
        return p;
    }

    private static GraphicsPath BuildLetterE()
    {
        GraphicsPath p = new GraphicsPath(FillMode.Alternate);
        p.StartFigure();
        p.AddBezier(93.4f, 29.6f, 91.1f, 23.3f, 87.8f, 18.0f, 83.7f, 13.6f);
        p.AddBezier(83.7f, 13.6f, 79.5f, 9.2f, 74.6f, 5.8f, 68.8f, 3.5f);
        p.AddBezier(68.8f, 3.5f, 63.0f, 1.2f, 56.7f, 0.0f, 49.7f, 0.0f);
        p.AddBezier(49.7f, 0.0f, 42.5f, 0.0f, 35.9f, 1.2f, 29.7f, 3.6f);
        p.AddBezier(29.7f, 3.6f, 29.5f, 3.7f, 29.4f, 3.7f, 29.2f, 3.8f);
        p.AddLine(29.2f, 3.8f, 3.1f, 71.6f);
        p.AddBezier(3.1f, 71.6f, 5.8f, 77.7f, 9.5f, 82.9f, 14.2f, 87.1f);
        p.AddBezier(14.2f, 87.1f, 18.9f, 91.3f, 24.4f, 94.5f, 30.7f, 96.7f);
        p.AddBezier(30.7f, 96.7f, 37.0f, 98.9f, 43.7f, 100.0f, 50.7f, 100.0f);
        p.AddBezier(50.7f, 100.0f, 60.3f, 100.0f, 68.7f, 98.3f, 75.9f, 94.8f);
        p.AddBezier(75.9f, 94.8f, 83.1f, 91.3f, 88.9f, 86.4f, 93.4f, 80.0f);
        p.AddLine(93.4f, 80.0f, 71.8f, 66.4f);
        p.AddBezier(71.8f, 66.4f, 69.7f, 69.3f, 66.9f, 71.7f, 63.5f, 73.5f);
        p.AddBezier(63.5f, 73.5f, 60.1f, 75.3f, 56.0f, 76.2f, 51.0f, 76.2f);
        p.AddBezier(51.0f, 76.2f, 48.2f, 76.2f, 45.6f, 75.8f, 43.0f, 74.9f);
        p.AddBezier(43.0f, 74.9f, 40.4f, 74.0f, 38.1f, 72.8f, 36.0f, 71.2f);
        p.AddBezier(36.0f, 71.2f, 33.9f, 69.6f, 32.2f, 67.8f, 30.9f, 65.6f);
        p.AddBezier(30.9f, 65.6f, 29.6f, 63.5f, 28.8f, 61.1f, 28.5f, 58.4f);
        p.AddLine(28.5f, 58.4f, 96.6f, 58.4f);
        p.AddBezier(96.6f, 58.4f, 96.7f, 57.3f, 96.8f, 56.2f, 96.8f, 55.0f);
        p.AddLine(96.8f, 55.0f, 96.8f, 50.8f);
        p.AddBezier(96.8f, 50.8f, 96.9f, 42.9f, 95.7f, 35.8f, 93.4f, 29.6f);
        p.CloseFigure();

        p.StartFigure();
        p.AddBezier(28.6f, 39.2f, 28.7f, 36.8f, 29.4f, 34.5f, 30.5f, 32.3f);
        p.AddBezier(30.5f, 32.3f, 31.6f, 30.1f, 33.1f, 28.2f, 35.0f, 26.5f);
        p.AddBezier(35.0f, 26.5f, 36.9f, 24.9f, 39.1f, 23.6f, 41.6f, 22.6f);
        p.AddBezier(41.6f, 22.6f, 44.1f, 21.7f, 46.9f, 21.2f, 49.9f, 21.2f);
        p.AddBezier(49.9f, 21.2f, 56.1f, 21.2f, 60.7f, 23.0f, 63.8f, 26.5f);
        p.AddBezier(63.8f, 26.5f, 66.9f, 30.0f, 68.4f, 34.2f, 68.4f, 39.1f);
        p.AddLine(68.4f, 39.1f, 28.6f, 39.2f);
        p.CloseFigure();
        return p;
    }

    internal static void DrawButton(Graphics g, RectangleF r, float radius, string text, Font font, Color bg, Color fg, Color borderCol)
    {
        using (GraphicsPath path = RoundedRect(r, radius))
        {
            using (SolidBrush br = new SolidBrush(bg))
                g.FillPath(br, path);
            if (borderCol.A > 0)
            {
                using (Pen pen = new Pen(borderCol, 1f))
                    g.DrawPath(pen, path);
            }
        }
        DrawText(g, text, font, r, fg, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine);
    }

    internal static void DrawCheckbox(Graphics g, RectangleF box, float radius, bool isChecked, bool hover, float strokeW)
    {
        using (GraphicsPath path = RoundedRect(box, radius))
        {
            if (isChecked)
            {
                using (SolidBrush br = new SolidBrush(Color.White))
                    g.FillPath(br, path);
            }
            else
            {
                using (SolidBrush br = new SolidBrush(hover ? FieldHover : Field))
                    g.FillPath(br, path);
                using (Pen pen = new Pen(hover ? Color.FromArgb(120, 120, 120) : Color.FromArgb(66, 66, 66), 1.2f))
                    g.DrawPath(pen, path);
            }
        }
        if (isChecked)
        {
            float cx = box.X + box.Width * 0.5f;
            float cy = box.Y + box.Height * 0.5f;
            float s = box.Width * 0.28f;
            using (Pen pen = new Pen(Bg, strokeW))
            {
                pen.StartCap = LineCap.Round;
                pen.EndCap = LineCap.Round;
                pen.LineJoin = LineJoin.Round;
                g.DrawLines(pen, new PointF[]
                {
                    new PointF(cx - s * 0.9f, cy + s * 0.05f),
                    new PointF(cx - s * 0.2f, cy + s * 0.72f),
                    new PointF(cx + s * 0.95f, cy - s * 0.68f)
                });
            }
        }
    }

    internal static void DrawCross(Graphics g, RectangleF box, float size, Color col, float strokeW)
    {
        float cx = box.X + box.Width / 2f;
        float cy = box.Y + box.Height / 2f;
        float h = size / 2f;
        using (Pen p = new Pen(col, strokeW))
        {
            p.StartCap = LineCap.Round;
            p.EndCap = LineCap.Round;
            g.DrawLine(p, cx - h, cy - h, cx + h, cy + h);
            g.DrawLine(p, cx + h, cy - h, cx - h, cy + h);
        }
    }

    internal static void DrawMinimize(Graphics g, RectangleF box, float size, Color col, float strokeW)
    {
        float cx = box.X + box.Width / 2f;
        float cy = box.Y + box.Height / 2f;
        float h = size / 2f;
        using (Pen p = new Pen(col, strokeW))
        {
            p.StartCap = LineCap.Round;
            p.EndCap = LineCap.Round;
            g.DrawLine(p, cx - h, cy, cx + h, cy);
        }
    }
}

enum InstallMode
{
    Install,
    Upgrade,
    Reinstall
}

static class Program
{
    internal const string AppName = "Rave-Rust";
    internal const string AppVersion = BuildMeta.Version;
    internal const string WebView2DownloadUrl = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";

    internal static string DefaultInstallDir = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "Programs", "Rave-Rust");
    internal static string SessionDataDir = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "Rave-Rust");
    internal static string DesktopLink = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "Rave-Rust.lnk");
    internal static string StartMenuDir = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.StartMenu), "Programs", "Rave-Rust");
    internal static string StartMenuLink = Path.Combine(StartMenuDir, "Rave-Rust.lnk");

    [STAThread]
    static int Main(string[] args)
    {
        bool uninstall = false;
        bool silent = false;
        bool purge = false;
        bool wantDesktop = true;
        bool wantLaunch = false;
        string customDir = null;

        for (int i = 0; i < args.Length; i++)
        {
            string a = args[i];
            if (string.Equals(a, "--uninstall", StringComparison.OrdinalIgnoreCase))
                uninstall = true;
            else if (string.Equals(a, "--silent", StringComparison.OrdinalIgnoreCase) || string.Equals(a, "/S", StringComparison.OrdinalIgnoreCase))
                silent = true;
            else if (string.Equals(a, "--purge", StringComparison.OrdinalIgnoreCase))
                purge = true;
            else if (string.Equals(a, "--no-desktop", StringComparison.OrdinalIgnoreCase))
                wantDesktop = false;
            else if (string.Equals(a, "--desktop", StringComparison.OrdinalIgnoreCase))
                wantDesktop = true;
            else if (string.Equals(a, "--launch", StringComparison.OrdinalIgnoreCase))
                wantLaunch = true;
            else if (string.Equals(a, "--no-launch", StringComparison.OrdinalIgnoreCase))
                wantLaunch = false;
            else if (a.StartsWith("--dir=", StringComparison.OrdinalIgnoreCase))
                customDir = a.Substring(6).Trim('"');
            else if (string.Equals(a, "--dir", StringComparison.OrdinalIgnoreCase) && i + 1 < args.Length)
                customDir = args[++i].Trim('"');
        }

        if (silent)
        {
            try
            {
                string dir = string.IsNullOrWhiteSpace(customDir) ? GetSavedInstallDir() : customDir;
                if (uninstall)
                {
                    RunUninstall(dir, !purge);
                    return 0;
                }
                PerformInstall(dir, wantDesktop, wantLaunch, GetEmbeddedExeSize(), null);
                return 0;
            }
            catch
            {
                return 1;
            }
        }

        Native.EnableDpiAwareness();
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);

        if (uninstall)
            Application.Run(new UninstallForm());
        else
            Application.Run(new SetupForm());
        return 0;
    }

    internal static string GetSavedInstallDir()
    {
        try
        {
            using (RegistryKey key = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\Rave-Rust"))
            {
                if (key != null)
                {
                    string loc = key.GetValue("InstallLocation") as string;
                    if (!string.IsNullOrWhiteSpace(loc)) return loc;
                }
            }
        }
        catch { }
        return DefaultInstallDir;
    }

    internal static string GetInstalledVersion(string installDir)
    {
        if (string.IsNullOrWhiteSpace(installDir)) return null;
        string exePath = Path.Combine(installDir, "Rave-Rust.exe");
        if (!File.Exists(exePath)) return null;

        try
        {
            using (RegistryKey key = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\Rave-Rust"))
            {
                if (key != null)
                {
                    string loc = key.GetValue("InstallLocation") as string;
                    string ver = key.GetValue("DisplayVersion") as string;
                    if (!string.IsNullOrWhiteSpace(loc) &&
                        string.Equals(Path.GetFullPath(loc).TrimEnd('\\'), Path.GetFullPath(installDir).TrimEnd('\\'), StringComparison.OrdinalIgnoreCase) &&
                        !string.IsNullOrWhiteSpace(ver))
                    {
                        return NormalizeVersion(ver);
                    }
                }
            }
        }
        catch { }

        try
        {
            FileVersionInfo fvi = FileVersionInfo.GetVersionInfo(exePath);
            if (!string.IsNullOrWhiteSpace(fvi.ProductVersion))
                return NormalizeVersion(fvi.ProductVersion);
            if (!string.IsNullOrWhiteSpace(fvi.FileVersion))
                return NormalizeVersion(fvi.FileVersion);
        }
        catch { }

        return "";
    }

    internal static InstallMode DetectMode(string installedVer)
    {
        if (installedVer == null) return InstallMode.Install;
        if (installedVer.Length == 0) return InstallMode.Reinstall;
        return CompareVersions(installedVer, AppVersion) < 0 ? InstallMode.Upgrade : InstallMode.Reinstall;
    }

    private static string NormalizeVersion(string raw)
    {
        string s = raw.Trim();
        if (s.StartsWith("v", StringComparison.OrdinalIgnoreCase))
            s = s.Substring(1);
        int plus = s.IndexOf('+');
        if (plus > 0) s = s.Substring(0, plus);
        int dash = s.IndexOf('-');
        if (dash > 0) s = s.Substring(0, dash);
        string[] parts = s.Split('.');
        if (parts.Length >= 3)
            return parts[0] + "." + parts[1] + "." + parts[2];
        return s;
    }

    private static int CompareVersions(string a, string b)
    {
        int[] pa = ParseVerParts(a);
        int[] pb = ParseVerParts(b);
        for (int i = 0; i < 3; i++)
        {
            if (pa[i] != pb[i]) return pa[i].CompareTo(pb[i]);
        }
        return 0;
    }

    private static int[] ParseVerParts(string v)
    {
        int[] res = new int[] { 0, 0, 0 };
        if (string.IsNullOrWhiteSpace(v)) return res;
        string[] parts = NormalizeVersion(v).Split('.');
        for (int i = 0; i < 3 && i < parts.Length; i++)
        {
            int n = 0;
            if (int.TryParse(parts[i], out n)) res[i] = n;
        }
        return res;
    }

    internal static bool IsWebView2Installed()
    {
        string[] paths = new string[]
        {
            @"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
            @"SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
        };
        RegistryKey[] roots = new RegistryKey[] { Registry.LocalMachine, Registry.CurrentUser };
        for (int r = 0; r < roots.Length; r++)
        {
            for (int p = 0; p < paths.Length; p++)
            {
                try
                {
                    using (RegistryKey k = roots[r].OpenSubKey(paths[p]))
                    {
                        if (k != null)
                        {
                            string pv = k.GetValue("pv") as string;
                            if (!string.IsNullOrEmpty(pv) && pv != "0.0.0.0")
                                return true;
                        }
                    }
                }
                catch { }
            }
        }
        return false;
    }

    internal static long GetEmbeddedExeSize()
    {
        try
        {
            using (Stream s = Assembly.GetExecutingAssembly().GetManifestResourceStream("Rave-Rust.exe"))
            {
                if (s != null) return s.Length;
            }
        }
        catch { }
        return 3172352L;
    }

    internal static void CreateShortcut(string linkPath, string targetPath, string iconPath, string workDir)
    {
        Type shellType = Type.GetTypeFromProgID("WScript.Shell");
        object shell = Activator.CreateInstance(shellType);
        object sc = shellType.InvokeMember("CreateShortcut", BindingFlags.InvokeMethod, null, shell, new object[] { linkPath });
        Type scType = sc.GetType();
        scType.InvokeMember("TargetPath", BindingFlags.SetProperty, null, sc, new object[] { targetPath });
        scType.InvokeMember("WorkingDirectory", BindingFlags.SetProperty, null, sc, new object[] { workDir });
        scType.InvokeMember("IconLocation", BindingFlags.SetProperty, null, sc, new object[] { iconPath + ",0" });
        scType.InvokeMember("Description", BindingFlags.SetProperty, null, sc, new object[] { "Rave-Rust Desktop Client" });
        scType.InvokeMember("Save", BindingFlags.InvokeMethod, null, sc, null);
    }

    internal static void RegisterProtocol(string exePath)
    {
        using (RegistryKey root = Registry.CurrentUser.CreateSubKey(@"Software\Classes\rave"))
        {
            root.SetValue("", "URL:Rave Protocol");
            root.SetValue("URL Protocol", "");
        }
        using (RegistryKey ico = Registry.CurrentUser.CreateSubKey(@"Software\Classes\rave\DefaultIcon"))
            ico.SetValue("", "\"" + exePath + "\",0");
        using (RegistryKey cmd = Registry.CurrentUser.CreateSubKey(@"Software\Classes\rave\shell\open\command"))
            cmd.SetValue("", "\"" + exePath + "\" \"%1\"");
    }

    internal static void RegisterUninstallEntry(string installDir, string exePath, string uninstallExePath, long exeSize)
    {
        using (RegistryKey key = Registry.CurrentUser.CreateSubKey(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\Rave-Rust"))
        {
            key.SetValue("DisplayName", AppName);
            key.SetValue("DisplayVersion", AppVersion);
            key.SetValue("Publisher", "Rave-Rust");
            key.SetValue("DisplayIcon", exePath + ",0");
            key.SetValue("InstallLocation", installDir);
            key.SetValue("UninstallString", "\"" + uninstallExePath + "\" --uninstall");
            key.SetValue("EstimatedSize", (int)Math.Max(1024, exeSize / 1024L), RegistryValueKind.DWord);
            key.SetValue("NoModify", 1, RegistryValueKind.DWord);
            key.SetValue("NoRepair", 1, RegistryValueKind.DWord);
        }
    }

    internal static void KillRunningCopies()
    {
        try
        {
            Process[] procs = Process.GetProcessesByName("Rave-Rust");
            for (int i = 0; i < procs.Length; i++)
            {
                try { procs[i].Kill(); procs[i].WaitForExit(3000); } catch { }
            }
        }
        catch { }
    }

    internal static void PerformInstall(string targetDir, bool wantDesktop, bool wantLaunch, long exeSize, Action<float, string> onProgress)
    {
        string exePath = Path.Combine(targetDir, "Rave-Rust.exe");
        string uninstallExePath = Path.Combine(targetDir, "Uninstall.exe");

        if (onProgress != null) onProgress(15f, "Подготовка…");
        KillRunningCopies();

        if (onProgress != null) onProgress(30f, "Создание папки…");
        Directory.CreateDirectory(targetDir);

        if (onProgress != null) onProgress(55f, "Копирование файлов…");
        using (Stream src = Assembly.GetExecutingAssembly().GetManifestResourceStream("Rave-Rust.exe"))
        {
            if (src == null) throw new Exception("Встроенный Rave-Rust.exe не найден.");
            using (FileStream dst = new FileStream(exePath, FileMode.Create, FileAccess.Write))
                src.CopyTo(dst);
        }

        if (onProgress != null) onProgress(75f, "Настройка…");
        if (!string.Equals(Path.GetFullPath(Application.ExecutablePath), Path.GetFullPath(uninstallExePath), StringComparison.OrdinalIgnoreCase))
            File.Copy(Application.ExecutablePath, uninstallExePath, true);

        Directory.CreateDirectory(StartMenuDir);
        CreateShortcut(StartMenuLink, exePath, exePath, targetDir);
        if (wantDesktop)
            CreateShortcut(DesktopLink, exePath, exePath, targetDir);

        RegisterProtocol(exePath);
        RegisterUninstallEntry(targetDir, exePath, uninstallExePath, exeSize);

        if (onProgress != null) onProgress(100f, "Готово");

        if (wantLaunch)
        {
            Process.Start(new ProcessStartInfo
            {
                FileName = exePath,
                WorkingDirectory = targetDir,
                UseShellExecute = true
            });
        }
    }

    internal static void RunUninstall(string installDir, bool keepSession)
    {
        KillRunningCopies();
        try { if (File.Exists(DesktopLink)) File.Delete(DesktopLink); } catch { }
        try { if (Directory.Exists(StartMenuDir)) Directory.Delete(StartMenuDir, true); } catch { }
        try { Registry.CurrentUser.DeleteSubKeyTree(@"Software\Classes\rave", false); } catch { }
        try { Registry.CurrentUser.DeleteSubKeyTree(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\Rave-Rust", false); } catch { }
        if (!keepSession)
        {
            try { if (Directory.Exists(SessionDataDir)) Directory.Delete(SessionDataDir, true); } catch { }
        }
        try
        {
            string exePath = Path.Combine(installDir, "Rave-Rust.exe");
            if (File.Exists(exePath)) File.Delete(exePath);
            Process.Start(new ProcessStartInfo
            {
                FileName = "cmd.exe",
                Arguments = "/c timeout /t 2 /nobreak >nul & rmdir /s /q \"" + installDir + "\"",
                CreateNoWindow = true,
                UseShellExecute = false
            });
        }
        catch { }
    }
}

sealed class SetupForm : Form
{
    private enum Stage { Ready, Installing, Done, Error }

    private Stage stage = Stage.Ready;
    private InstallMode mode = InstallMode.Install;
    private string installedVersion = null;
    private float dpiScale = 1f;
    private string installDir;
    private long appSizeBytes = 0;
    private bool webView2Ok = true;
    private bool autoLaunched = false;

    private bool optDesktop = true;
    private bool optLaunch = true;

    private float progressTarget = 0f;
    private float progressDisplay = 0f;
    private string statusText = "";
    private string errorText = "";

    private string hoveredId = "";
    private string pressedId = "";

    private readonly Timer animTimer;
    private readonly Dictionary<string, RectangleF> hits = new Dictionary<string, RectangleF>();

    private const int LogicalW = 456;
    private const int LogicalH = 348;

    protected override CreateParams CreateParams
    {
        get
        {
            CreateParams cp = base.CreateParams;
            cp.ClassStyle |= Native.CS_DROPSHADOW;
            return cp;
        }
    }

    public SetupForm()
    {
        AutoScaleMode = AutoScaleMode.None;
        FormBorderStyle = FormBorderStyle.None;
        StartPosition = FormStartPosition.CenterScreen;
        DoubleBuffered = true;
        SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
        KeyPreview = true;
        Text = "Rave-Rust Setup";
        BackColor = Ui.Bg;
        ForeColor = Ui.Text;

        try { Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath); } catch { }

        using (Graphics g = CreateGraphics())
            dpiScale = Math.Max(1f, g.DpiX / 96f);

        ClientSize = new Size(S(LogicalW), S(LogicalH));

        installDir = Program.GetSavedInstallDir();
        if (string.IsNullOrEmpty(installDir)) installDir = Program.DefaultInstallDir;
        appSizeBytes = Program.GetEmbeddedExeSize();
        RefreshEnvironment();

        animTimer = new Timer();
        animTimer.Interval = 16;
        animTimer.Tick += delegate
        {
            float diff = progressTarget - progressDisplay;
            if (Math.Abs(diff) < 0.25f)
            {
                progressDisplay = progressTarget;
                animTimer.Stop();
            }
            else
            {
                progressDisplay += diff * 0.2f;
            }
            Invalidate();
        };
    }

    private void RefreshEnvironment()
    {
        webView2Ok = Program.IsWebView2Installed();
        installedVersion = Program.GetInstalledVersion(installDir);
        mode = Program.DetectMode(installedVersion);
    }

    protected override void OnActivated(EventArgs e)
    {
        base.OnActivated(e);
        if (stage == Stage.Ready)
        {
            bool nowOk = Program.IsWebView2Installed();
            if (nowOk != webView2Ok)
            {
                webView2Ok = nowOk;
                Invalidate();
            }
        }
    }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        Native.ApplyRoundedDarkFrame(Handle);
    }

    protected override void OnFormClosed(FormClosedEventArgs e)
    {
        animTimer.Stop();
        animTimer.Dispose();
        base.OnFormClosed(e);
    }

    private int S(float v) { return (int)Math.Round(v * dpiScale); }
    private float F(float v) { return v * dpiScale; }

    protected override void OnPaint(PaintEventArgs e)
    {
        Graphics g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.PixelOffsetMode = PixelOffsetMode.HighQuality;
        g.TextRenderingHint = TextRenderingHint.ClearTypeGridFit;
        g.Clear(Ui.Bg);

        hits.Clear();
        int w = ClientSize.Width;
        int h = ClientSize.Height;
        float pad = F(28f);
        float innerW = w - pad * 2f;

        // Minimal caption controls
        RectangleF minBtn = new RectangleF(w - F(74f), F(8f), F(32f), F(26f));
        RectangleF closeBtn = new RectangleF(w - F(40f), F(8f), F(32f), F(26f));
        hits["min"] = minBtn;
        hits["close"] = closeBtn;

        if (hoveredId == "min")
        {
            using (GraphicsPath mp = Ui.RoundedRect(minBtn, F(5f)))
            using (SolidBrush mb = new SolidBrush(Color.FromArgb(26, 26, 26)))
                g.FillPath(mb, mp);
        }
        Ui.DrawMinimize(g, minBtn, F(9f), hoveredId == "min" ? Ui.Text : Ui.Muted, F(1.3f));

        if (hoveredId == "close")
        {
            using (GraphicsPath cp = Ui.RoundedRect(closeBtn, F(5f)))
            using (SolidBrush cb = new SolidBrush(Ui.CloseHover))
                g.FillPath(cb, cp);
        }
        Ui.DrawCross(g, closeBtn, F(8.5f), hoveredId == "close" ? Color.White : Ui.Muted, F(1.3f));

        // Logo + single quiet version line
        Ui.DrawRaveLogo(g, w / 2f, F(46f), F(34f), Color.White);

        string metaText = "v" + Program.AppVersion;
        if (mode == InstallMode.Upgrade && !string.IsNullOrEmpty(installedVersion))
            metaText = "v" + installedVersion + " → v" + Program.AppVersion;
        else if (mode == InstallMode.Reinstall)
            metaText = "v" + Program.AppVersion + " · установлена";

        using (Font fMeta = Ui.FontReg(8.5f))
            Ui.DrawText(g, metaText, fMeta, new RectangleF(pad, F(88f), innerW, F(20f)), Ui.Muted, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine);

        // Only show WebView2 link if actually missing
        if (!webView2Ok && stage == Stage.Ready)
        {
            using (Font fW = Ui.FontReg(8.2f))
            {
                string txt = "Нужен Microsoft WebView2 — скачать";
                Size sz = TextRenderer.MeasureText(g, txt, fW, new Size(int.MaxValue, int.MaxValue), TextFormatFlags.NoPadding);
                RectangleF wRect = new RectangleF(w / 2f - sz.Width / 2f - F(4f), F(109f), sz.Width + F(8f), F(18f));
                hits["webview2"] = wRect;
                Ui.DrawText(g, txt, fW, wRect, hoveredId == "webview2" ? Color.White : Ui.Warn, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine);
            }
        }

        if (stage == Stage.Ready)
            DrawReady(g, pad, innerW, w, h);
        else if (stage == Stage.Installing)
            DrawInstalling(g, pad, innerW, w, h);
        else if (stage == Stage.Done)
            DrawDone(g, pad, innerW, w, h);
        else
            DrawError(g, pad, innerW, w, h);

        if (!Native.IsWin11())
        {
            using (Pen pen = new Pen(Ui.Border, 1f))
                g.DrawRectangle(pen, 0, 0, w - 1, h - 1);
        }
    }

    private void DrawReady(Graphics g, float pad, float innerW, int w, int h)
    {
        // Single flat path bar
        float pathY = F(136f);
        float pathH = F(40f);
        RectangleF pathBar = new RectangleF(pad, pathY, innerW, pathH);
        using (GraphicsPath pp = Ui.RoundedRect(pathBar, F(8f)))
        {
            using (SolidBrush pb = new SolidBrush(Ui.Field))
                g.FillPath(pb, pp);
            using (Pen pen = new Pen(Ui.Border, 1f))
                g.DrawPath(pen, pp);
        }

        RectangleF browseBtn = new RectangleF(pathBar.Right - F(40f), pathBar.Y + F(4f), F(36f), pathBar.Height - F(8f));
        hits["browse"] = browseBtn;
        if (hoveredId == "browse")
        {
            using (GraphicsPath bp = Ui.RoundedRect(browseBtn, F(5f)))
            using (SolidBrush bb = new SolidBrush(Color.FromArgb(42, 42, 42)))
                g.FillPath(bb, bp);
        }

        using (Font fPath = Ui.FontReg(9.0f))
        {
            Ui.DrawText(g, installDir, fPath, new RectangleF(pathBar.X + F(13f), pathBar.Y, innerW - F(58f), pathBar.Height), Ui.Text, TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine | TextFormatFlags.PathEllipsis);
            Ui.DrawText(g, "…", fPath, browseBtn, hoveredId == "browse" ? Color.White : Ui.Muted, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine);
        }

        // Two minimal checkboxes
        float chkY = pathY + pathH + F(18f);
        DrawCheckRow(g, "opt_desktop", new RectangleF(pad, chkY, innerW, F(28f)), optDesktop, "Создать ярлык на рабочем столе");
        DrawCheckRow(g, "opt_launch", new RectangleF(pad, chkY + F(32f), innerW, F(28f)), optLaunch, "Запустить после установки");

        // One confident white button
        string action = "Установить";
        if (mode == InstallMode.Upgrade) action = "Обновить";
        else if (mode == InstallMode.Reinstall) action = "Переустановить";

        RectangleF btn = new RectangleF(pad, h - pad - F(42f), innerW, F(42f));
        hits["install"] = btn;
        Color btnBg = Color.White;
        if (pressedId == "install") btnBg = Color.FromArgb(208, 208, 208);
        else if (hoveredId == "install") btnBg = Color.FromArgb(232, 232, 232);

        using (Font fBtn = Ui.FontSemi(9.6f))
            Ui.DrawButton(g, btn, F(9f), action, fBtn, btnBg, Ui.Bg, Color.Transparent);
    }

    private void DrawCheckRow(Graphics g, string id, RectangleF row, bool isChecked, string label)
    {
        hits[id] = row;
        float boxS = F(16f);
        RectangleF box = new RectangleF(row.X, row.Y + (row.Height - boxS) / 2f, boxS, boxS);
        Ui.DrawCheckbox(g, box, F(4f), isChecked, hoveredId == id, F(1.9f));

        using (Font f = Ui.FontReg(9.2f))
            Ui.DrawText(g, label, f, new RectangleF(box.Right + F(10f), row.Y, row.Width - box.Width - F(10f), row.Height), hoveredId == id ? Color.White : Color.FromArgb(214, 214, 214), TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine);
    }

    private void DrawInstalling(Graphics g, float pad, float innerW, int w, int h)
    {
        float barY = F(206f);
        float barH = F(6f);
        RectangleF track = new RectangleF(pad, barY, innerW, barH);
        using (GraphicsPath tp = Ui.RoundedRect(track, barH / 2f))
        using (SolidBrush tb = new SolidBrush(Color.FromArgb(34, 34, 34)))
            g.FillPath(tb, tp);

        float pct = Math.Max(0f, Math.Min(100f, progressDisplay));
        if (pct > 1f)
        {
            float fw = Math.Max(barH, track.Width * (pct / 100f));
            using (GraphicsPath fp = Ui.RoundedRect(new RectangleF(track.X, track.Y, fw, barH), barH / 2f))
            using (SolidBrush fb = new SolidBrush(Color.White))
                g.FillPath(fb, fp);
        }

        using (Font f = Ui.FontReg(8.8f))
        {
            Ui.DrawText(g, statusText, f, new RectangleF(pad, barY - F(24f), innerW - F(50f), F(20f)), Ui.Muted, TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine);
            Ui.DrawText(g, ((int)Math.Round(pct)).ToString() + "%", f, new RectangleF(w - pad - F(48f), barY - F(24f), F(48f), F(20f)), Ui.Text, TextFormatFlags.Right | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine);
        }
    }

    private void DrawDone(Graphics g, float pad, float innerW, int w, int h)
    {
        string title = "Rave-Rust установлен";
        if (mode == InstallMode.Upgrade) title = "Rave-Rust обновлён";
        else if (mode == InstallMode.Reinstall) title = "Готово";

        using (Font fTitle = Ui.FontDisp(11.5f))
        using (Font fSub = Ui.FontReg(8.6f))
        using (Font fBtn = Ui.FontSemi(9.6f))
        {
            float cs = F(34f);
            RectangleF cr = new RectangleF(w / 2f - cs / 2f, F(142f), cs, cs);
            using (SolidBrush cb = new SolidBrush(Color.White))
                g.FillEllipse(cb, cr);
            float cx = cr.X + cs * 0.5f;
            float cy = cr.Y + cs * 0.5f;
            float r = cs * 0.24f;
            using (Pen cp = new Pen(Ui.Bg, F(2.4f)))
            {
                cp.StartCap = LineCap.Round;
                cp.EndCap = LineCap.Round;
                cp.LineJoin = LineJoin.Round;
                g.DrawLines(cp, new PointF[]
                {
                    new PointF(cx - r * 0.9f, cy + r * 0.05f),
                    new PointF(cx - r * 0.2f, cy + r * 0.72f),
                    new PointF(cx + r * 0.95f, cy - r * 0.68f)
                });
            }

            Ui.DrawText(g, title, fTitle, new RectangleF(pad, F(188f), innerW, F(24f)), Ui.Text, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine);

            string folderTxt = "Открыть папку установки";
            Size fsz = TextRenderer.MeasureText(g, folderTxt, fSub, new Size(int.MaxValue, int.MaxValue), TextFormatFlags.NoPadding);
            RectangleF fRect = new RectangleF(w / 2f - fsz.Width / 2f - F(4f), F(216f), fsz.Width + F(8f), F(20f));
            hits["open_folder"] = fRect;
            Ui.DrawText(g, folderTxt, fSub, fRect, hoveredId == "open_folder" ? Ui.Text : Ui.Muted, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine);

            string primaryLbl = autoLaunched ? "Закрыть" : "Запустить";
            string primaryId = autoLaunched ? "close" : "launch";
            RectangleF btn = new RectangleF(pad, h - pad - F(42f), innerW, F(42f));
            hits[primaryId] = btn;
            Color bg = pressedId == primaryId ? Color.FromArgb(208, 208, 208) : (hoveredId == primaryId ? Color.FromArgb(232, 232, 232) : Color.White);
            Ui.DrawButton(g, btn, F(9f), primaryLbl, fBtn, bg, Ui.Bg, Color.Transparent);
        }
    }

    private void DrawError(Graphics g, float pad, float innerW, int w, int h)
    {
        using (Font fTitle = Ui.FontSemi(10.5f))
        using (Font fErr = Ui.FontReg(8.8f))
        using (Font fBtn = Ui.FontSemi(9.6f))
        {
            Ui.DrawText(g, "Ошибка установки", fTitle, new RectangleF(pad, F(148f), innerW, F(24f)), Ui.Danger, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine);
            Ui.DrawText(g, errorText, fErr, new RectangleF(pad, F(178f), innerW, F(76f)), Ui.Muted, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.WordBreak);

            RectangleF btn = new RectangleF(pad, h - pad - F(42f), innerW, F(42f));
            hits["install"] = btn;
            Color bg = hoveredId == "install" ? Color.FromArgb(232, 232, 232) : Color.White;
            Ui.DrawButton(g, btn, F(9f), "Повторить", fBtn, bg, Ui.Bg, Color.Transparent);
        }
    }

    private string HitTest(Point pt)
    {
        foreach (KeyValuePair<string, RectangleF> kv in hits)
        {
            if (kv.Value.Contains(pt)) return kv.Key;
        }
        return "";
    }

    protected override void OnMouseMove(MouseEventArgs e)
    {
        base.OnMouseMove(e);
        string id = HitTest(e.Location);
        if (id != hoveredId)
        {
            hoveredId = id;
            Cursor = string.IsNullOrEmpty(id) ? Cursors.Default : Cursors.Hand;
            Invalidate();
        }
    }

    protected override void OnMouseLeave(EventArgs e)
    {
        base.OnMouseLeave(e);
        if (!string.IsNullOrEmpty(hoveredId) || !string.IsNullOrEmpty(pressedId))
        {
            hoveredId = "";
            pressedId = "";
            Cursor = Cursors.Default;
            Invalidate();
        }
    }

    protected override void OnMouseDown(MouseEventArgs e)
    {
        base.OnMouseDown(e);
        if (e.Button != MouseButtons.Left) return;
        string id = HitTest(e.Location);
        if (!string.IsNullOrEmpty(id))
        {
            pressedId = id;
            Invalidate();
            return;
        }
        Native.ReleaseCapture();
        Native.SendMessage(Handle, Native.WM_NCLBUTTONDOWN, Native.HTCAPTION, 0);
    }

    protected override void OnMouseUp(MouseEventArgs e)
    {
        base.OnMouseUp(e);
        string prev = pressedId;
        pressedId = "";
        Invalidate();
        if (e.Button != MouseButtons.Left || string.IsNullOrEmpty(prev)) return;
        if (HitTest(e.Location) != prev) return;

        if (prev == "min") { WindowState = FormWindowState.Minimized; return; }
        if (prev == "close") { if (stage != Stage.Installing) Close(); return; }
        if (prev == "opt_desktop") { optDesktop = !optDesktop; Invalidate(); return; }
        if (prev == "opt_launch") { optLaunch = !optLaunch; Invalidate(); return; }
        if (prev == "browse") { ChooseFolder(); return; }
        if (prev == "webview2")
        {
            try { Process.Start(new ProcessStartInfo { FileName = Program.WebView2DownloadUrl, UseShellExecute = true }); } catch { }
            return;
        }
        if (prev == "install") { StartInstall(); return; }
        if (prev == "launch") { LaunchApp(); Close(); return; }
        if (prev == "open_folder")
        {
            try { Process.Start("explorer.exe", "\"" + installDir + "\""); } catch { }
        }
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);
        if (e.KeyCode == Keys.Escape && stage != Stage.Installing)
            Close();
        else if (e.KeyCode == Keys.Enter)
        {
            if (stage == Stage.Ready) StartInstall();
            else if (stage == Stage.Done)
            {
                if (!autoLaunched) LaunchApp();
                Close();
            }
        }
    }

    private void ChooseFolder()
    {
        using (FolderBrowserDialog dlg = new FolderBrowserDialog())
        {
            dlg.Description = "Выберите папку для установки Rave-Rust";
            dlg.SelectedPath = Directory.Exists(installDir) ? installDir : Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            dlg.ShowNewFolderButton = true;
            if (dlg.ShowDialog(this) == DialogResult.OK && !string.IsNullOrWhiteSpace(dlg.SelectedPath))
            {
                string sel = dlg.SelectedPath;
                if (!sel.EndsWith("Rave-Rust", StringComparison.OrdinalIgnoreCase))
                    sel = Path.Combine(sel, "Rave-Rust");
                installDir = sel;
                RefreshEnvironment();
                Invalidate();
            }
        }
    }

    private void LaunchApp()
    {
        try
        {
            string exePath = Path.Combine(installDir, "Rave-Rust.exe");
            Process.Start(new ProcessStartInfo
            {
                FileName = exePath,
                WorkingDirectory = installDir,
                UseShellExecute = true
            });
        }
        catch { }
    }

    private async void StartInstall()
    {
        stage = Stage.Installing;
        progressDisplay = 0f;
        progressTarget = 10f;
        statusText = "Подготовка…";
        hoveredId = "";
        pressedId = "";
        if (!animTimer.Enabled) animTimer.Start();
        Invalidate();

        string targetDir = installDir;
        bool wantDesktop = optDesktop;
        bool wantLaunch = optLaunch;
        long sizeBytes = appSizeBytes;

        try
        {
            await Task.Run(delegate
            {
                Program.PerformInstall(targetDir, wantDesktop, false, sizeBytes, delegate(float pct, string msg)
                {
                    if (InvokeRequired)
                        BeginInvoke(new Action(delegate { progressTarget = pct; statusText = msg; if (!animTimer.Enabled) animTimer.Start(); }));
                });
                System.Threading.Thread.Sleep(260);
            });

            autoLaunched = false;
            if (wantLaunch)
            {
                LaunchApp();
                autoLaunched = true;
            }
            stage = Stage.Done;
            animTimer.Stop();
            Invalidate();
        }
        catch (Exception ex)
        {
            errorText = ex.Message;
            stage = Stage.Error;
            animTimer.Stop();
            Invalidate();
        }
    }
}

sealed class UninstallForm : Form
{
    private enum Stage { Confirm, Removing, Done }

    private Stage stage = Stage.Confirm;
    private float dpiScale = 1f;
    private string installDir;
    private bool keepSession = true;
    private string hoveredId = "";
    private string pressedId = "";
    private readonly Dictionary<string, RectangleF> hits = new Dictionary<string, RectangleF>();

    protected override CreateParams CreateParams
    {
        get
        {
            CreateParams cp = base.CreateParams;
            cp.ClassStyle |= Native.CS_DROPSHADOW;
            return cp;
        }
    }

    public UninstallForm()
    {
        AutoScaleMode = AutoScaleMode.None;
        FormBorderStyle = FormBorderStyle.None;
        StartPosition = FormStartPosition.CenterScreen;
        DoubleBuffered = true;
        SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
        Text = "Удаление Rave-Rust";
        BackColor = Ui.Bg;
        ForeColor = Ui.Text;
        try { Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath); } catch { }

        using (Graphics g = CreateGraphics())
            dpiScale = Math.Max(1f, g.DpiX / 96f);

        ClientSize = new Size(S(380), S(236));
        installDir = Program.GetSavedInstallDir();
    }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        Native.ApplyRoundedDarkFrame(Handle);
    }

    private int S(float v) { return (int)Math.Round(v * dpiScale); }
    private float F(float v) { return v * dpiScale; }

    protected override void OnPaint(PaintEventArgs e)
    {
        Graphics g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.TextRenderingHint = TextRenderingHint.ClearTypeGridFit;
        g.Clear(Ui.Bg);
        hits.Clear();

        int w = ClientSize.Width;
        int h = ClientSize.Height;
        float pad = F(26f);
        float innerW = w - pad * 2f;

        RectangleF closeBtn = new RectangleF(w - F(40f), F(8f), F(32f), F(26f));
        hits["close"] = closeBtn;
        if (hoveredId == "close")
        {
            using (GraphicsPath cp = Ui.RoundedRect(closeBtn, F(5f)))
            using (SolidBrush cb = new SolidBrush(Ui.CloseHover))
                g.FillPath(cb, cp);
        }
        Ui.DrawCross(g, closeBtn, F(8.5f), hoveredId == "close" ? Color.White : Ui.Muted, F(1.3f));

        Ui.DrawRaveLogo(g, w / 2f, F(34f), F(24f), Color.White);

        using (Font fTitle = Ui.FontDisp(11f))
        using (Font fRow = Ui.FontReg(9f))
        using (Font fBtn = Ui.FontSemi(9.4f))
        {
            if (stage == Stage.Confirm)
            {
                Ui.DrawText(g, "Удалить Rave-Rust?", fTitle, new RectangleF(pad, F(74f), innerW, F(26f)), Ui.Text, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine);

                RectangleF row = new RectangleF(pad, F(116f), innerW, F(28f));
                hits["keep"] = row;
                float bs = F(16f);
                RectangleF box = new RectangleF(row.X, row.Y + (row.Height - bs) / 2f, bs, bs);
                Ui.DrawCheckbox(g, box, F(4f), keepSession, hoveredId == "keep", F(1.9f));
                Ui.DrawText(g, "Сохранить сессию и настройки", fRow, new RectangleF(box.Right + F(10f), row.Y, row.Width - bs - F(10f), row.Height), hoveredId == "keep" ? Color.White : Color.FromArgb(204, 204, 204), TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine);

                float btnY = h - pad - F(40f);
                RectangleF btnDel = new RectangleF(pad, btnY, innerW, F(40f));
                hits["remove"] = btnDel;
                Color bg = hoveredId == "remove" ? Ui.DangerHover : Ui.Danger;
                Ui.DrawButton(g, btnDel, F(9f), "Удалить", fBtn, bg, Color.White, Color.Transparent);
            }
            else if (stage == Stage.Removing)
            {
                Ui.DrawText(g, "Удаление…", fTitle, new RectangleF(pad, F(110f), innerW, F(26f)), Ui.Muted, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine);
            }
            else
            {
                Ui.DrawText(g, "Rave-Rust удалён", fTitle, new RectangleF(pad, F(98f), innerW, F(26f)), Ui.Text, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine);
                RectangleF btnOk = new RectangleF(pad, h - pad - F(40f), innerW, F(40f));
                hits["close"] = btnOk;
                Color bg = hoveredId == "close" ? Color.FromArgb(232, 232, 232) : Color.White;
                Ui.DrawButton(g, btnOk, F(9f), "Закрыть", fBtn, bg, Ui.Bg, Color.Transparent);
            }
        }

        if (!Native.IsWin11())
        {
            using (Pen pen = new Pen(Ui.Border, 1f))
                g.DrawRectangle(pen, 0, 0, w - 1, h - 1);
        }
    }

    private string HitTest(Point pt)
    {
        foreach (KeyValuePair<string, RectangleF> kv in hits)
        {
            if (kv.Value.Contains(pt)) return kv.Key;
        }
        return "";
    }

    protected override void OnMouseMove(MouseEventArgs e)
    {
        base.OnMouseMove(e);
        string id = HitTest(e.Location);
        if (id != hoveredId)
        {
            hoveredId = id;
            Cursor = string.IsNullOrEmpty(id) ? Cursors.Default : Cursors.Hand;
            Invalidate();
        }
    }

    protected override void OnMouseDown(MouseEventArgs e)
    {
        base.OnMouseDown(e);
        if (e.Button != MouseButtons.Left) return;
        string id = HitTest(e.Location);
        if (!string.IsNullOrEmpty(id)) { pressedId = id; Invalidate(); return; }
        Native.ReleaseCapture();
        Native.SendMessage(Handle, Native.WM_NCLBUTTONDOWN, Native.HTCAPTION, 0);
    }

    protected override async void OnMouseUp(MouseEventArgs e)
    {
        base.OnMouseUp(e);
        string prev = pressedId;
        pressedId = "";
        Invalidate();
        if (e.Button != MouseButtons.Left || string.IsNullOrEmpty(prev)) return;
        if (HitTest(e.Location) != prev) return;

        if (prev == "close") { if (stage != Stage.Removing) Close(); return; }
        if (prev == "keep") { keepSession = !keepSession; Invalidate(); return; }
        if (prev == "remove")
        {
            stage = Stage.Removing;
            Invalidate();
            string dir = installDir;
            bool keep = keepSession;
            await Task.Run(delegate
            {
                Program.RunUninstall(dir, keep);
                System.Threading.Thread.Sleep(280);
            });
            stage = Stage.Done;
            Invalidate();
        }
    }
}
