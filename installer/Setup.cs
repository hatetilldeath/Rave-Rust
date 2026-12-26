using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using System.Windows.Forms;
using Microsoft.Win32;

[assembly: AssemblyTitle("Rave-Rust Setup")]
[assembly: AssemblyProduct("Rave-Rust")]
[assembly: AssemblyVersion("0.40.0.0")]

static class Program
{
    internal const string AppName = "Rave-Rust";
    internal const string AppVersion = "0.40.0";
    internal static string InstallDir = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "Programs", "Rave-Rust");
    internal static string ExePath = Path.Combine(InstallDir, "Rave-Rust.exe");
    internal static string UninstallExePath = Path.Combine(InstallDir, "Uninstall.exe");
    internal static string DesktopLink = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "Rave-Rust.lnk");
    internal static string StartMenuDir = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.StartMenu), "Programs", "Rave-Rust");
    internal static string StartMenuLink = Path.Combine(StartMenuDir, "Rave-Rust.lnk");

    [STAThread]
    static void Main(string[] args)
    {
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);

        bool uninstall = false;
        foreach (var a in args)
        {
            if (string.Equals(a, "--uninstall", StringComparison.OrdinalIgnoreCase))
                uninstall = true;
        }

        if (uninstall)
        {
            var res = MessageBox.Show(
                "Удалить Rave-Rust с компьютера?\n(Ваша сохранённая сессия в AppData останется нетронутой.)",
                "Удаление Rave-Rust",
                MessageBoxButtons.YesNo,
                MessageBoxIcon.Question);
            if (res == DialogResult.Yes)
            {
                RunUninstall();
                MessageBox.Show("Rave-Rust удалён.", "Готово", MessageBoxButtons.OK, MessageBoxIcon.Information);
            }
            return;
        }

        Application.Run(new SetupForm());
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

    internal static void RegisterProtocol()
    {
        using (var root = Registry.CurrentUser.CreateSubKey(@"Software\Classes\rave"))
        {
            root.SetValue("", "URL:Rave Protocol");
            root.SetValue("URL Protocol", "");
        }
        using (var ico = Registry.CurrentUser.CreateSubKey(@"Software\Classes\rave\DefaultIcon"))
            ico.SetValue("", "\"" + ExePath + "\",0");
        using (var cmd = Registry.CurrentUser.CreateSubKey(@"Software\Classes\rave\shell\open\command"))
            cmd.SetValue("", "\"" + ExePath + "\" \"%1\"");
    }

    internal static void RegisterUninstallEntry()
    {
        using (var key = Registry.CurrentUser.CreateSubKey(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\Rave-Rust"))
        {
            key.SetValue("DisplayName", AppName);
            key.SetValue("DisplayVersion", AppVersion);
            key.SetValue("Publisher", "Rave-Rust");
            key.SetValue("DisplayIcon", ExePath + ",0");
            key.SetValue("InstallLocation", InstallDir);
            key.SetValue("UninstallString", "\"" + UninstallExePath + "\" --uninstall");
            key.SetValue("NoModify", 1, RegistryValueKind.DWord);
            key.SetValue("NoRepair", 1, RegistryValueKind.DWord);
        }
    }

    internal static void RunUninstall()
    {
        try
        {
            foreach (var p in Process.GetProcessesByName("Rave-Rust"))
            {
                try { p.Kill(); p.WaitForExit(3000); } catch { }
            }
        }
        catch { }
        try { if (File.Exists(DesktopLink)) File.Delete(DesktopLink); } catch { }
        try { if (Directory.Exists(StartMenuDir)) Directory.Delete(StartMenuDir, true); } catch { }
        try { Registry.CurrentUser.DeleteSubKeyTree(@"Software\Classes\rave", false); } catch { }
        try { Registry.CurrentUser.DeleteSubKeyTree(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\Rave-Rust", false); } catch { }
        try
        {
            if (File.Exists(ExePath)) File.Delete(ExePath);
            Process.Start(new ProcessStartInfo
            {
                FileName = "cmd.exe",
                Arguments = "/c timeout /t 2 /nobreak >nul & rmdir /s /q \"" + InstallDir + "\"",
                CreateNoWindow = true,
                UseShellExecute = false
            });
        }
        catch { }
    }
}

sealed class SetupForm : Form
{
    private readonly CheckBox chkDesktop;
    private readonly CheckBox chkProtocol;
    private readonly CheckBox chkLaunch;
    private readonly ProgressBar bar;
    private readonly Label lblStatus;
    private readonly Button btnInstall;

    public SetupForm()
    {
        Text = "Установка Rave-Rust v" + Program.AppVersion;
        Size = new Size(460, 340);
        StartPosition = FormStartPosition.CenterScreen;
        FormBorderStyle = FormBorderStyle.FixedSingle;
        MaximizeBox = false;
        BackColor = Color.FromArgb(15, 14, 22);
        ForeColor = Color.White;
        Font = new Font("Segoe UI", 9.5f);

        try { Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath); } catch { }

        var pic = new PictureBox
        {
            Location = new Point(28, 24),
            Size = new Size(56, 56),
            SizeMode = PictureBoxSizeMode.StretchImage,
            BackColor = Color.Transparent
        };
        try { if (Icon != null) pic.Image = Icon.ToBitmap(); } catch { }

        var title = new Label
        {
            Text = "rave-rust",
            Location = new Point(98, 22),
            AutoSize = true,
            Font = new Font("Segoe UI", 22f, FontStyle.Bold),
            ForeColor = Color.White
        };

        var sub = new Label
        {
            Text = "Лёгкий клиент Rave · v" + Program.AppVersion + " · Windows x64",
            Location = new Point(100, 62),
            AutoSize = true,
            Font = new Font("Segoe UI", 9.2f),
            ForeColor = Color.FromArgb(190, 190, 210)
        };

        var pathLbl = new Label
        {
            Text = "Папка установки:\n" + Program.InstallDir,
            Location = new Point(28, 98),
            Size = new Size(400, 38),
            ForeColor = Color.FromArgb(170, 170, 192)
        };

        chkDesktop = new CheckBox
        {
            Text = "Создать ярлык на рабочем столе",
            Location = new Point(30, 146),
            AutoSize = true,
            Checked = true,
            ForeColor = Color.White
        };
        chkProtocol = new CheckBox
        {
            Text = "Открывать ссылки rave://mesh/... в Rave-Rust",
            Location = new Point(30, 174),
            AutoSize = true,
            Checked = true,
            ForeColor = Color.White
        };
        chkLaunch = new CheckBox
        {
            Text = "Запустить после установки",
            Location = new Point(30, 202),
            AutoSize = true,
            Checked = true,
            ForeColor = Color.White
        };

        lblStatus = new Label
        {
            Text = "Готово к установке (права администратора не требуются)",
            Location = new Point(28, 232),
            Size = new Size(400, 20),
            ForeColor = Color.FromArgb(155, 220, 190),
            Font = new Font("Segoe UI", 8.8f)
        };

        bar = new ProgressBar
        {
            Location = new Point(28, 256),
            Size = new Size(276, 28),
            Style = ProgressBarStyle.Continuous
        };

        btnInstall = new Button
        {
            Text = "Установить",
            Location = new Point(316, 252),
            Size = new Size(112, 34),
            FlatStyle = FlatStyle.Flat,
            BackColor = Color.White,
            ForeColor = Color.FromArgb(18, 16, 26),
            Font = new Font("Segoe UI", 9.8f, FontStyle.Bold),
            Cursor = Cursors.Hand
        };
        btnInstall.FlatAppearance.BorderSize = 0;
        btnInstall.Click += OnInstallClick;

        Controls.AddRange(new Control[] { pic, title, sub, pathLbl, chkDesktop, chkProtocol, chkLaunch, lblStatus, bar, btnInstall });
    }

    private async void OnInstallClick(object sender, EventArgs e)
    {
        btnInstall.Enabled = false;
        chkDesktop.Enabled = false;
        chkProtocol.Enabled = false;
        chkLaunch.Enabled = false;

        bool wantDesktop = chkDesktop.Checked;
        bool wantProto = chkProtocol.Checked;
        bool wantLaunch = chkLaunch.Checked;

        try
        {
            await Task.Run(() =>
            {
                SetProgress(10, "Остановка запущенных копий…");
                foreach (var p in Process.GetProcessesByName("Rave-Rust"))
                {
                    try { p.Kill(); p.WaitForExit(3000); } catch { }
                }

                SetProgress(25, "Создание папки…");
                Directory.CreateDirectory(Program.InstallDir);

                SetProgress(45, "Распаковка Rave-Rust.exe…");
                using (Stream src = Assembly.GetExecutingAssembly().GetManifestResourceStream("Rave-Rust.exe"))
                {
                    if (src == null) throw new Exception("Встроенный Rave-Rust.exe не найден.");
                    using (var dst = new FileStream(Program.ExePath, FileMode.Create, FileAccess.Write))
                        src.CopyTo(dst);
                }

                SetProgress(68, "Создание деинсталлятора…");
                File.Copy(Application.ExecutablePath, Program.UninstallExePath, true);

                SetProgress(80, "Создание ярлыков…");
                Directory.CreateDirectory(Program.StartMenuDir);
                Program.CreateShortcut(Program.StartMenuLink, Program.ExePath, Program.ExePath, Program.InstallDir);
                if (wantDesktop)
                    Program.CreateShortcut(Program.DesktopLink, Program.ExePath, Program.ExePath, Program.InstallDir);

                if (wantProto)
                {
                    SetProgress(90, "Регистрация rave:// протокола…");
                    Program.RegisterProtocol();
                }

                Program.RegisterUninstallEntry();
                SetProgress(100, "Установка завершена!");
            });

            if (wantLaunch)
                Process.Start(new ProcessStartInfo { FileName = Program.ExePath, WorkingDirectory = Program.InstallDir, UseShellExecute = true });

            Close();
        }
        catch (Exception ex)
        {
            SetProgress(0, "Ошибка установки");
            MessageBox.Show("Не удалось установить Rave-Rust:\n" + ex.Message, "Ошибка", MessageBoxButtons.OK, MessageBoxIcon.Error);
            btnInstall.Enabled = true;
            chkDesktop.Enabled = true;
            chkProtocol.Enabled = true;
            chkLaunch.Enabled = true;
        }
    }

    private void SetProgress(int value, string text)
    {
        if (InvokeRequired)
        {
            BeginInvoke(new Action(() => SetProgress(value, text)));
            return;
        }
        bar.Value = Math.Max(0, Math.Min(100, value));
        lblStatus.Text = text;
    }
}
