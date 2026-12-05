using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;

static class Program
{
    [STAThread]
    static void Main()
    {
        bool created;
        using (var mtx = new Mutex(true, "HoverDictSingleInstance", out created))
        {
            if (!created) return;
            Application.SetHighDpiMode(HighDpiMode.PerMonitorV2);
            Application.EnableVisualStyles();
            Application.Run(new App());
        }
    }
}

class Popup : Form
{
    const int W = 440;
    Dictionary<string, string> tr;
    public Point Anchor;
    public bool Pinned;
    public bool UserPinned;
    public Action OnOpenMain;
    public Result Cur;
    public Func<string, Task> OnSearch;
    public Action<double> OnZoom;
    public Action OnSpeak;
    public Action OnSave;
    public double Zoom = 1.0;
    readonly Panel head = new Panel();
    readonly TextBox box = new TextBox();
    readonly Label lblCount = new Label();
    readonly Button bSave = new Button();
    readonly Panel scroll = new Panel();
    readonly ToolTip tt = new ToolTip { InitialDelay = 250, AutoPopDelay = 8000 };
    readonly FlowLayoutPanel flow = new FlowLayoutPanel();
    static Color Bg { get { return Th.Bg; } }
    static Color HeadC { get { return Th.Head; } }
    static Color PosC { get { return Th.Pos; } }
    static Color TransC { get { return Th.Trans; } }
    static Color Dim { get { return Th.Dim; } }
    static Color TextC { get { return Th.ResText; } }

    protected override bool ShowWithoutActivation => true;
    protected override CreateParams CreateParams
    {
        get { var cp = base.CreateParams; cp.ExStyle |= 0x80 | 0x8; return cp; }
    }

    public Popup()
    {
        FormBorderStyle = FormBorderStyle.None;
        ShowInTaskbar = false;
        TopMost = true;
        StartPosition = FormStartPosition.Manual;
        BackColor = Bg;
        Padding = new Padding(12);
        head.Size = new Size(W, 70);
        box.Location = new Point(0, 0);
        box.Size = new Size(W - 36, 30);
        box.Font = new Font("Segoe UI", 12f);
        box.BackColor = Color.FromArgb(46, 50, 60);
        box.ForeColor = Color.White;
        box.BorderStyle = BorderStyle.FixedSingle;
        box.KeyDown += (o, e) =>
        {
            if (e.KeyCode == Keys.Enter) { e.SuppressKeyPress = true; Pinned = true; if (OnSearch != null) OnSearch(box.Text); }
            else if (e.KeyCode == Keys.Escape) { e.SuppressKeyPress = true; Hide(); }
        };
        head.Controls.Add(box);
        head.Controls.Add(Btn("\u2715", W - 30, 0, (o, e) => Hide()));
        lblCount.AutoSize = true;
        lblCount.Location = new Point(0, 42);
        lblCount.ForeColor = Dim;
        lblCount.Font = new Font("Segoe UI Semibold", 10f);
        head.Controls.Add(lblCount);
        head.Controls.Add(Btn("\u2605", W - 30, 36, (o, e) => { if (OnSave != null) OnSave(); }, bSave));
        head.Controls.Add(Btn("\U0001F50A", W - 64, 36, (o, e) => { if (OnSpeak != null) OnSpeak(); }));
        head.Controls.Add(Btn("\U0001F4CC", W - 166, 36, (o, e) => { UserPinned = !UserPinned; }));
        head.Controls.Add(Btn("\u2922", W - 200, 36, (o, e) => { if (OnOpenMain != null) OnOpenMain(); }));
        head.Controls.Add(Btn("A+", W - 98, 36, (o, e) => SetZoom(Zoom + 0.15)));
        head.Controls.Add(Btn("A\u2212", W - 132, 36, (o, e) => SetZoom(Zoom - 0.15)));
        foreach (Control hc in head.Controls)
        {
            var hb = hc as Button;
            if (hb == null) continue;
            string tip = hb.Text == "\u2715" ? "Close (Esc)" : hb.Text == "\u2605" ? "Save this word" : hb.Text == "\U0001F50A" ? "Pronounce the word" : hb.Text == "\U0001F4CC" ? "Pin: keep this panel open" : hb.Text == "\u2922" ? "Open in the main window" : hb.Text == "A+" ? "Bigger text (Ctrl +)" : hb.Text == "A\u2212" ? "Smaller text (Ctrl -)" : null;
            if (tip != null) tt.SetToolTip(hb, tip);
        }
        flow.FlowDirection = FlowDirection.TopDown;
        flow.WrapContents = false;
        flow.AutoSize = true;
        flow.AutoSizeMode = AutoSizeMode.GrowAndShrink;
        flow.BackColor = Bg;
        scroll.AutoScroll = true;
        scroll.BackColor = Bg;
        scroll.Controls.Add(flow);
        Controls.Add(scroll);
        Controls.Add(head);
        head.Dock = DockStyle.Top;
        scroll.Dock = DockStyle.Fill;
        scroll.BringToFront();
        MouseWheel += OnWheel;
        scroll.MouseWheel += OnWheel;
        flow.MouseWheel += OnWheel;
        KeyPreview = true;
        KeyDown += (o, e) =>
        {
            if (e.KeyCode == Keys.Escape) Hide();
            else if (e.Control && (e.KeyCode == Keys.Oemplus || e.KeyCode == Keys.Add)) SetZoom(Zoom + 0.15);
            else if (e.Control && (e.KeyCode == Keys.OemMinus || e.KeyCode == Keys.Subtract)) SetZoom(Zoom - 0.15);
        };
    }

    void OnWheel(object o, MouseEventArgs e)
    {
        if ((ModifierKeys & Keys.Control) != 0) SetZoom(Zoom + (e.Delta > 0 ? 0.1 : -0.1));
    }

    void SetZoom(double z)
    {
        Zoom = Math.Max(0.7, Math.Min(2.4, z));
        if (OnZoom != null) OnZoom(Zoom);
        if (Cur != null) Present(Cur, Anchor, false);
    }

    Button Btn(string t, int x, int y, EventHandler click, Button reuse = null)
    {
        var b = reuse ?? new Button();
        b.Text = t;
        b.Location = new Point(x, y);
        b.Size = new Size(30, 28);
        b.FlatStyle = FlatStyle.Flat;
        b.FlatAppearance.BorderSize = 0;
        b.BackColor = Color.FromArgb(46, 50, 60);
        b.ForeColor = Color.White;
        b.Font = new Font("Segoe UI Emoji", 9f);
        b.TabStop = false;
        b.Click += click;
        return b;
    }

    Label Mk(string t, float size, Color c, FontStyle st = FontStyle.Regular, int indent = 0)
    {
        bool rtl = Util.IsArabic(t);
        var f = new Font("Segoe UI", (float)(size * Zoom), st);
        int w = W - indent;
        var sz = TextRenderer.MeasureText(t, f, new Size(w, 0), TextFormatFlags.WordBreak | (rtl ? TextFormatFlags.RightToLeft : 0));
        var l = new Label { Text = t, Font = f, ForeColor = c, AutoSize = false, Width = w, Height = sz.Height + 6, Margin = new Padding(indent, 0, 0, 2), BackColor = Bg };
        if (rtl) l.RightToLeft = RightToLeft.Yes;
        l.MouseWheel += OnWheel;
        return l;
    }

    static Label Sep(int w)
    {
        return new Label { AutoSize = false, Width = w, Height = 1, BackColor = Th.Sep, Margin = new Padding(0, 4, 0, 6) };
    }

    void AddTr(string key, int indent)
    {
        string t;
        if (tr != null && key != null && tr.TryGetValue(key, out t)) flow.Controls.Add(Mk(t, 11.5f, TransC, FontStyle.Regular, indent));
    }

    void AddLines(string text)
    {
        foreach (var raw in text.Split('\n'))
        {
            var ln = raw.Trim();
            if (ln.Length == 0) continue;
            if (ln[0] == '[' && ln.IndexOf(']') > 0)
            {
                int c = ln.IndexOf(']');
                flow.Controls.Add(Mk(ln.Substring(0, c + 1), 10.5f, PosC, FontStyle.Bold, 14));
                var rest = ln.Substring(c + 1).Trim();
                if (rest.Length > 0) { flow.Controls.Add(Mk(rest, 12f, Util.IsArabic(rest) ? TransC : TextC, FontStyle.Regular, 24)); AddTr(rest, 34); }
            }
            else if (ln[0] == '=') flow.Controls.Add(Mk(ln, 10.5f, Dim, FontStyle.Regular, 24));
            else if (ln[0] == '"') { flow.Controls.Add(Mk(ln, 10.5f, Dim, FontStyle.Italic, 24)); AddTr(ln, 34); }
            else flow.Controls.Add(Mk(ln, 12f, Util.IsArabic(ln) ? TransC : TextC, FontStyle.Regular, 14));
        }
    }

    public void Present(Result r, Point anchor, bool reposition = true)
    {
        Cur = r;
        Anchor = anchor;
        tr = r.Tr;
        if (!box.Focused) box.Text = r.Word;
        bSave.Text = "\u2605";
        int n = r.Offline.Count + (r.Translation != null ? 1 : 0) + r.Defs.Count;
        lblCount.Text = r.Loading ? "..." : n + (n == 1 ? " match" : " matches");
        scroll.SuspendLayout();
        flow.SuspendLayout();
        foreach (Control c in flow.Controls.Cast<Control>().ToList()) { flow.Controls.Remove(c); c.Dispose(); }
        if (!string.IsNullOrEmpty(r.Phonetic)) flow.Controls.Add(Mk(r.Phonetic + (r.Lemma != null ? "   (" + r.Lemma + ")" : ""), 10.5f, Dim));
        foreach (var e in r.Offline)
        {
            flow.Controls.Add(Mk("\u2022 " + e.Head, 13f, HeadC, FontStyle.Bold));
            AddLines(e.Text);
            if (!string.IsNullOrEmpty(e.Example)) flow.Controls.Add(Mk(e.Example, 10.5f, Dim, FontStyle.Italic, 14));
            flow.Controls.Add(Mk("[" + e.Dict + "]", 8.5f, Dim, FontStyle.Regular, 14));
            flow.Controls.Add(Sep(W));
        }
        if (r.Translation != null)
        {
            flow.Controls.Add(Mk("\u2022 " + r.Word, 13f, HeadC, FontStyle.Bold));
            flow.Controls.Add(Mk(r.Translation, 14f, TransC, FontStyle.Regular, 14));
            flow.Controls.Add(Sep(W));
        }
        foreach (var d in r.Defs)
        {
            flow.Controls.Add(Mk("[" + d.Pos + "]", 10.5f, PosC, FontStyle.Bold));
            flow.Controls.Add(Mk(d.Text, 11.5f, TextC, FontStyle.Regular, 14));
            AddTr(d.Text, 24);
            if (!string.IsNullOrEmpty(d.Example)) flow.Controls.Add(Mk("\u201C" + d.Example + "\u201D", 10.5f, Dim, FontStyle.Italic, 14));
            AddTr(d.Example, 24);
        }
        if (r.Examples.Count > 0)
        {
            flow.Controls.Add(Sep(W));
            flow.Controls.Add(Mk("Examples", 10.5f, PosC, FontStyle.Bold));
            foreach (var ex in r.Examples)
            {
                flow.Controls.Add(Mk(ex[0], 10.5f, TextC, FontStyle.Regular, 8));
                flow.Controls.Add(Mk(ex[1], 11f, TransC, FontStyle.Regular, 8));
            }
        }
        if (n == 0 && !r.Loading) flow.Controls.Add(Mk("No result (offline). Check the connection or add a dictionary.", 10.5f, Dim));
        flow.ResumeLayout(true);
        var pref = flow.GetPreferredSize(Size.Empty);
        int sh = Math.Min(pref.Height + 4, 460);
        scroll.ResumeLayout(true);
        ClientSize = new Size(W + 24 + (pref.Height + 4 > 460 ? 20 : 0), 70 + sh + 24);
        Region = new Region(Round(new Rectangle(0, 0, Width, Height), 12));
        if (reposition)
        {
            var wa = Screen.FromPoint(anchor).WorkingArea;
            int x = anchor.X + 16, y = anchor.Y + 22;
            if (x + Width > wa.Right) x = anchor.X - Width - 16;
            if (y + Height > wa.Bottom) y = anchor.Y - Height - 16;
            x = Math.Max(wa.Left, x);
            y = Math.Max(wa.Top, y);
            Location = new Point(x, y);
        }
        if (!Visible) Show();
    }

    static GraphicsPath Round(Rectangle r, int rad)
    {
        var p = new GraphicsPath();
        int d = rad * 2;
        p.AddArc(r.X, r.Y, d, d, 180, 90);
        p.AddArc(r.Right - d, r.Y, d, d, 270, 90);
        p.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
        p.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
        p.CloseFigure();
        return p;
    }

    public void MarkSaved() { bSave.Text = "\u2714"; }
}

class App : ApplicationContext
{
    public static string Ver { get { var v = typeof(App).Assembly.GetName().Version; return v == null ? "0.0.0" : v.Major + "." + v.Minor + "." + v.Build; } }
    readonly Settings S = Settings.Load();
    readonly NotifyIcon tray = new NotifyIcon();
    readonly Popup pop = new Popup();
    readonly System.Windows.Forms.Timer tick = new System.Windows.Forms.Timer();
    Point last;
    DateTime since = DateTime.UtcNow;
    bool fired;
    int gen;
    object voice;
    MainWindow win;
    readonly System.Windows.Forms.Timer aux = new System.Windows.Forms.Timer();
    readonly Random rnd = new Random();
    DateTime lastRem = DateTime.Now;
    string lastClip = "", remWord = "";
    bool clipInit;
    Windows.Media.Playback.MediaPlayer player;

    public static bool StartupOn()
    {
        try
        {
            using (var k = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run"))
                return k != null && k.GetValue("HoverDict") != null;
        }
        catch { return false; }
    }

    public static void SetStartup(bool on)
    {
        try
        {
            using (var k = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run", true))
            {
                if (k == null) return;
                if (on) k.SetValue("HoverDict", "\"" + Environment.ProcessPath + "\"");
                else k.DeleteValue("HoverDict", false);
            }
        }
        catch { }
    }

    [System.Runtime.InteropServices.DllImport("user32.dll")]
    static extern short GetAsyncKeyState(int vk);

    public App()
    {
        if (S.DictFolders == null) S.DictFolders = new List<string>();
        var oldPal = Th.Snapshot();
        Th.Set(S.Theme, S.CustomBg, S.CustomAccent);
        Th.Recolor(pop, oldPal, Th.Snapshot());
        Th.Changed += old =>
        {
            Th.Recolor(pop, old, Th.Snapshot());
            if (pop.Visible && pop.Cur != null) pop.Present(pop.Cur, pop.Anchor, false);
        };
        Dicts.Roots = S.DictFolders;
        System.Threading.Tasks.Task.Run(() => { Dicts.Load(); Dicts.Dirty = true; });
        History.Load();
        pop.Zoom = S.Zoom;
        pop.OnZoom = z => { S.Zoom = z; S.Save(); };
        pop.OnSpeak = () => Speak(pop.Cur);
        pop.OnSave = () => SaveWord(pop.Cur);
        pop.OnOpenMain = () => { if (pop.Cur != null) win.Lookup(pop.Cur.Word); };
        win = new MainWindow(S, () => Rebuild(), () => { Dicts.Load(); Rebuild(); }, Speak, SaveWord, z => pop.Zoom = z);
        pop.OnSearch = async t =>
        {
            var w = (t ?? "").Trim();
            if (w.Length == 0) return;
            int my = ++gen;
            pop.Present(new Result { Word = w, Loading = true }, pop.Anchor, false);
            var r = await Lookup.Run(w, S, new[] { w });
            if (my == gen) { pop.Present(r, pop.Anchor, false); if (r.Offline.Count + r.Defs.Count > 0 || r.Translation != null) History.Add(w); }
        };
        var bmp = new Bitmap(32, 32);
        using (var g = Graphics.FromImage(bmp))
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.FillEllipse(new SolidBrush(Color.FromArgb(52, 120, 246)), 1, 1, 30, 30);
            g.DrawString("A", new Font("Segoe UI", 14f, FontStyle.Bold), Brushes.White, 6, 4);
        }
        tray.Icon = Icon.FromHandle(bmp.GetHicon());
        tray.Text = "HoverDict v" + Ver;
        tray.Visible = true;
        tray.MouseClick += (o, e) => { if (e.Button == MouseButtons.Left) win.ShowMain(); };
        Rebuild();
        tick.Interval = 50;
        tick.Tick += (o, e) => Tick();
        tick.Start();
        aux.Interval = 700;
        aux.Tick += (o, e) => Aux();
        aux.Start();
        tray.BalloonTipClicked += (o, e) => { if (!string.IsNullOrEmpty(remWord)) win.Lookup(remWord); };
        win.ShowMain();
        tray.ShowBalloonTip(4000, "HoverDict v" + Ver, "Hold Ctrl and rest the mouse on a word. Right-click the tray icon for options.", ToolTipIcon.Info);
    }

    void Aux()
    {
        try
        {
            if (S.ClipWatch && Clipboard.ContainsText())
            {
                var t = (Clipboard.GetText() ?? "").Trim();
                if (!clipInit) { clipInit = true; lastClip = t; }
                else if (t != lastClip)
                {
                    lastClip = t;
                    if (t.Length > 0 && t.Length <= 40 && t.Split(' ').Length <= 4 && t.IndexOf('\n') < 0 && t.IndexOf('\r') < 0 && !t.StartsWith("http", StringComparison.OrdinalIgnoreCase))
                    {
                        var _ = ClipLookup(Util.Clean(t) ?? t);
                    }
                }
            }
            if (S.ReminderMin > 0 && (DateTime.Now - lastRem).TotalMinutes >= S.ReminderMin) { lastRem = DateTime.Now; Remind(); }
        }
        catch { }
    }

    async Task ClipLookup(string w)
    {
        int my = ++gen;
        var p = Cursor.Position;
        pop.Pinned = false;
        pop.Present(new Result { Word = w, Loading = true }, p, !pop.UserPinned);
        var r = await Lookup.Run(w, S, new[] { w });
        if (my != gen) return;
        pop.Present(r, p, !pop.UserPinned);
        if (r.Offline.Count + r.Defs.Count > 0 || r.Translation != null) History.Add(w);
    }

    void Remind()
    {
        var sf = Path.Combine(Settings.Dir, "saved.tsv");
        if (!File.Exists(sf)) return;
        var ls = File.ReadAllLines(sf).Select(l => l.TrimStart('\uFEFF').Split('\t')).Where(x => x.Length >= 2 && x[0].Length > 0).ToList();
        if (ls.Count == 0) return;
        var pick = ls[rnd.Next(ls.Count)];
        remWord = pick[0];
        var mean = pick[1];
        if (mean.Length > 180) mean = mean.Substring(0, 180) + "...";
        tray.ShowBalloonTip(9000, "Word reminder: " + pick[0], mean, ToolTipIcon.Info);
    }

    void Backup()
    {
        try
        {
            var dst = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "HoverDict-backup-" + DateTime.Now.ToString("yyyyMMdd-HHmm") + ".zip");
            using (var z = System.IO.Compression.ZipFile.Open(dst, System.IO.Compression.ZipArchiveMode.Create))
                foreach (var n in new[] { "saved.tsv", "history.tsv", "settings.json" })
                {
                    var f = Path.Combine(Settings.Dir, n);
                    if (File.Exists(f)) System.IO.Compression.ZipFileExtensions.CreateEntryFromFile(z, f, n);
                }
            tray.ShowBalloonTip(5000, "Backup saved", dst, ToolTipIcon.Info);
        }
        catch (Exception ex) { MessageBox.Show("Backup failed: " + ex.Message); }
    }

    void Restore()
    {
        using (var dlg = new OpenFileDialog { Filter = "HoverDict backup (*.zip)|*.zip" })
        {
            if (dlg.ShowDialog() != DialogResult.OK) return;
            try
            {
                using (var z = System.IO.Compression.ZipFile.OpenRead(dlg.FileName))
                    foreach (var en in z.Entries)
                    {
                        if (en.FullName != "saved.tsv" && en.FullName != "history.tsv") continue;
                        System.IO.Compression.ZipFileExtensions.ExtractToFile(en, Path.Combine(Settings.Dir, en.FullName), true);
                    }
                History.Load();
                MessageBox.Show("Restored favourites and history.");
            }
            catch (Exception ex) { MessageBox.Show("Restore failed: " + ex.Message); }
        }
    }

    bool TriggerDown()
    {
        switch (S.Trigger)
        {
            case "ctrl": return (GetAsyncKeyState(0x11) & 0x8000) != 0;
            case "alt": return (GetAsyncKeyState(0x12) & 0x8000) != 0;
            case "shift": return (GetAsyncKeyState(0x10) & 0x8000) != 0;
            default: return true;
        }
    }

    static double Dist(Point a, Point b) { return Math.Sqrt((a.X - b.X) * (a.X - b.X) + (a.Y - b.Y) * (a.Y - b.Y)); }

    bool lastLmb;

    void Tick()
    {
        var p = Cursor.Position;
        bool lmb = (GetAsyncKeyState(0x01) & 0x8000) != 0;
        bool click = lmb && !lastLmb;
        lastLmb = lmb;
        if (Dicts.Dirty) { Dicts.Dirty = false; Rebuild(); }
        if (!pop.Visible) { pop.Pinned = false; pop.UserPinned = false; }
        else if (!pop.UserPinned)
        {
            bool inside = pop.Bounds.Contains(p);
            if (S.PanelMode == "click") { if (click && !inside) pop.Hide(); }
            else if (S.PanelMode == "auto")
            {
                if (pop.ContainsFocus) pop.Pinned = true;
                if (!pop.Pinned && !inside && Dist(p, pop.Anchor) > 60) pop.Hide();
            }
        }
        if (!S.Enabled) return;
        if (Dist(p, last) > 3) { last = p; since = DateTime.UtcNow; fired = false; return; }
        if (fired) return;
        if (pop.Visible && pop.Bounds.Contains(p) && S.Trigger == "none") return;
        if (!TriggerDown()) return;
        if ((DateTime.UtcNow - since).TotalMilliseconds < S.DwellMs) return;
        fired = true;
        var _ = DoLookup(p);
    }

    async Task DoLookup(Point p)
    {
        int my = ++gen;
        Ctx c = null;
        try { if (S.Ocr) c = await Grab.WordAt(p); } catch { }
        if (c == null) return;
        var word = Util.Clean(c.Word);
        if (word == null || my != gen) return;
        var phrases = new List<string>();
        var toks = c.Line.Select(x => Util.Clean(x) ?? "").ToList();
        for (int n = 3; n >= 2; n--)
            for (int st = Math.Max(0, c.Idx - n + 1); st <= c.Idx && st + n <= toks.Count; st++)
            {
                var seg = toks.Skip(st).Take(n).ToList();
                if (seg.Any(x => x.Length == 0)) continue;
                phrases.Add(string.Join(" ", seg));
            }
        pop.Pinned = false;
        pop.Present(new Result { Word = word, Loading = true }, p, !pop.UserPinned);
        var r = await Lookup.Run(word, S, phrases.ToArray());
        if (my != gen) return;
        pop.Present(r, p, !pop.UserPinned);
        if (r.Offline.Count + r.Defs.Count > 0 || r.Translation != null) History.Add(word);
    }

    public static List<string> VoiceNames()
    {
        var l = new List<string>();
        try
        {
            dynamic v = Activator.CreateInstance(Type.GetTypeFromProgID("SAPI.SpVoice"));
            var vs = v.GetVoices();
            int n = vs.Count;
            for (int i = 0; i < n; i++) l.Add((string)vs.Item(i).GetDescription());
        }
        catch { }
        return l;
    }

    string FindAudio(string w)
    {
        var dir = S.AudioFolder;
        if (string.IsNullOrWhiteSpace(dir) || !Directory.Exists(dir)) return null;
        if (w.IndexOfAny(Path.GetInvalidFileNameChars()) >= 0) return null;
        string[] exts = { ".mp3", ".wav", ".ogg", ".wma", ".m4a", ".flac" };
        foreach (var e in exts)
        {
            var f = Path.Combine(dir, w + e);
            if (File.Exists(f)) return f;
        }
        try
        {
            foreach (var f in Directory.EnumerateFiles(dir, w + ".*", new EnumerationOptions { RecurseSubdirectories = true, IgnoreInaccessible = true, MatchCasing = MatchCasing.CaseInsensitive }))
                if (exts.Contains(Path.GetExtension(f).ToLowerInvariant())) return f;
        }
        catch { }
        return null;
    }

    void PlayUri(Uri u)
    {
        if (player == null) player = new Windows.Media.Playback.MediaPlayer();
        player.Source = Windows.Media.Core.MediaSource.CreateFromUri(u);
        player.Play();
    }

    void Speak(Result r)
    {
        if (r == null || string.IsNullOrEmpty(r.Word)) return;
        var w = r.Word;
        try { var f = FindAudio(w); if (f != null) { PlayUri(new Uri(f)); return; } } catch { }
        try { if (!string.IsNullOrEmpty(r.Audio)) { PlayUri(new Uri(r.Audio)); return; } } catch { }
        if (!string.IsNullOrWhiteSpace(S.TtsCommand))
        {
            try
            {
                var safe = new string(w.Where(ch => char.IsLetterOrDigit(ch) || ch == ' ' || ch == '\'' || ch == '-').ToArray());
                var psi = new System.Diagnostics.ProcessStartInfo("cmd.exe", "/c " + S.TtsCommand.Replace("{word}", safe)) { CreateNoWindow = true, UseShellExecute = false };
                System.Diagnostics.Process.Start(psi);
                return;
            }
            catch { }
        }
        try
        {
            if (voice == null) voice = Activator.CreateInstance(Type.GetTypeFromProgID("SAPI.SpVoice"));
            dynamic v = voice;
            if (!string.IsNullOrEmpty(S.Voice))
            {
                var vs = v.GetVoices();
                int n = vs.Count;
                for (int i = 0; i < n; i++)
                    if ((string)vs.Item(i).GetDescription() == S.Voice) { v.Voice = vs.Item(i); break; }
            }
            v.Rate = Math.Max(-10, Math.Min(10, S.SpeechRate));
            v.Speak(w, 3);
        }
        catch { }
    }

    void SaveWord(Result r)
    {
        if (r == null) return;
        try
        {
            Directory.CreateDirectory(Settings.Dir);
            string meaning = r.Translation ?? (r.Offline.Count > 0 ? r.Offline[0].Text : (r.Defs.Count > 0 ? r.Defs[0].Text : ""));
            var sf = Path.Combine(Settings.Dir, "saved.tsv");
            bool have = File.Exists(sf) && File.ReadLines(sf).Any(l => l.TrimStart('\uFEFF').Split('\t')[0].Equals(r.Word, StringComparison.OrdinalIgnoreCase));
            if (!have) File.AppendAllText(sf, r.Word + "\t" + meaning.Replace("\n", " ") + "\t" + DateTime.Now.ToString("yyyy-MM-dd") + "\r\n", new System.Text.UTF8Encoding(true));
            pop.MarkSaved();
        }
        catch { }
    }

    ToolStripMenuItem Radio(string text, bool on, Action act)
    {
        var it = new ToolStripMenuItem(text) { Checked = on };
        it.Click += (o, e) => { act(); S.Save(); Rebuild(); };
        return it;
    }

    void Rebuild()
    {
        var m = new ContextMenuStrip();
        var ver = new ToolStripMenuItem("HoverDict v" + Ver) { Enabled = false };
        m.Items.Add(ver);
        var openMain = new ToolStripMenuItem("Open HoverDict", null, (o, e) => win.ShowMain());
        openMain.Font = new Font(openMain.Font, FontStyle.Bold);
        m.Items.Add(openMain);
        m.Items.Add(Radio("Enabled", S.Enabled, () => S.Enabled = !S.Enabled));
        var trig = new ToolStripMenuItem("Trigger key");
        trig.DropDownItems.Add(Radio("Hold Ctrl", S.Trigger == "ctrl", () => S.Trigger = "ctrl"));
        trig.DropDownItems.Add(Radio("Hold Alt", S.Trigger == "alt", () => S.Trigger = "alt"));
        trig.DropDownItems.Add(Radio("Hold Shift", S.Trigger == "shift", () => S.Trigger = "shift"));
        trig.DropDownItems.Add(Radio("Hover only (no key)", S.Trigger == "none", () => S.Trigger = "none"));
        m.Items.Add(trig);
        var lang = new ToolStripMenuItem("Translate to");
        foreach (var kv in new[] { new[] { "ar", "Arabic" }, new[] { "en", "English" }, new[] { "fr", "French" }, new[] { "es", "Spanish" }, new[] { "de", "German" }, new[] { "tr", "Turkish" }, new[] { "ru", "Russian" } })
        {
            var code = kv[0];
            lang.DropDownItems.Add(Radio(kv[1], S.Target == code, () => S.Target = code));
        }
        m.Items.Add(lang);
        var dw = new ToolStripMenuItem("Hover delay");
        foreach (var ms in new[] { 250, 450, 700, 1000 }) { var v = ms; dw.DropDownItems.Add(Radio(v + " ms", S.DwellMs == v, () => S.DwellMs = v)); }
        m.Items.Add(dw);
        m.Items.Add(Radio("Use online sources (optional)", S.Online, () => S.Online = !S.Online));
        m.Items.Add(Radio("Compact window", S.Compact, () => { S.Compact = !S.Compact; win.RefreshMode(); }));
        m.Items.Add(new ToolStripSeparator());
        var open = new ToolStripMenuItem("Open dictionaries folder");
        open.Click += (o, e) => { Dicts.Load(); Directory.CreateDirectory(Dicts.DirPath); System.Diagnostics.Process.Start("explorer.exe", Dicts.DirPath); };
        m.Items.Add(open);
        var reload = new ToolStripMenuItem("Reload dictionaries (" + Dicts.Count + " entries)");
        reload.Click += (o, e) => { Dicts.Load(); Rebuild(); };
        m.Items.Add(reload);
        var saved = new ToolStripMenuItem("Open saved words");
        saved.Click += (o, e) =>
        {
            var f = Path.Combine(Settings.Dir, "saved.tsv");
            if (File.Exists(f)) System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(f) { UseShellExecute = true });
        };
        m.Items.Add(saved);
        m.Items.Add(Radio("Look up copied text (clipboard popup)", S.ClipWatch, () => { S.ClipWatch = !S.ClipWatch; clipInit = false; }));
        var rem = new ToolStripMenuItem("Word reminder (from favourites)");
        foreach (var mins in new[] { 0, 30, 60, 120, 240 })
        {
            var mv = mins;
            rem.DropDownItems.Add(Radio(mv == 0 ? "Off" : mv < 60 ? mv + " minutes" : (mv / 60) + " hour(s)", S.ReminderMin == mv, () => { S.ReminderMin = mv; lastRem = DateTime.Now; }));
        }
        m.Items.Add(rem);
        var bk = new ToolStripMenuItem("Back up favourites and history to Desktop (zip)");
        bk.Click += (o, e) => Backup();
        m.Items.Add(bk);
        var rs = new ToolStripMenuItem("Restore favourites and history from backup...");
        rs.Click += (o, e) => Restore();
        m.Items.Add(rs);
        m.Items.Add(new ToolStripSeparator());
        var run = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run", true);
        bool on = run != null && run.GetValue("HoverDict") != null;
        var startup = new ToolStripMenuItem("Start with Windows") { Checked = on };
        startup.Click += (o, e) =>
        {
            try
            {
                if (on) run.DeleteValue("HoverDict", false);
                else run.SetValue("HoverDict", "\"" + Environment.ProcessPath + "\"");
            }
            catch { }
            Rebuild();
        };
        m.Items.Add(startup);
        var about = new ToolStripMenuItem("About");
        about.Click += (o, e) => MessageBox.Show("HoverDict v" + Ver + "\r\nHover translate dictionary. Works offline.\r\n\r\nData and licences:\r\n- Wiktionary data via kaikki.org, Arabic and English editions (CC BY-SA 4.0)\r\n- Tatoeba sentence pairs, contributors (CC BY 2.0 FR)\r\n- Arabic WordNet via Open Multilingual Wordnet (CC BY-SA 3.0)\r\n- CMU Pronouncing Dictionary (BSD, Carnegie Mellon University)\r\n- WordNet 3.0, Princeton University (WordNet licence)\r\n- Optional online: dictionaryapi.dev, MyMemory, Tatoeba (CC BY 2.0 FR)\r\n\r\nData folder: " + Settings.Dir, "About HoverDict");
        m.Items.Add(about);
        var exit = new ToolStripMenuItem("Exit");
        exit.Click += (o, e) => { tray.Visible = false; Application.Exit(); };
        m.Items.Add(exit);
        tray.ContextMenuStrip = m;
    }
}
