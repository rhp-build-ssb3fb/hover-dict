using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Windows.Forms;

class ResultView : Panel
{
    public double Zoom = 1.0;
    public Action<int> OnCtrlWheel;
    readonly FlowLayoutPanel flow = new FlowLayoutPanel();
    Result cur;
    int lastW;
    int W { get { return Math.Max(300, Width - 50); } }
    static readonly Color Bg = Color.FromArgb(30, 33, 40), HeadC = Color.FromArgb(255, 200, 87), PosC = Color.FromArgb(97, 175, 239),
        TransC = Color.FromArgb(152, 215, 130), Dim = Color.FromArgb(140, 146, 160), TextC = Color.FromArgb(225, 228, 235);

    public ResultView()
    {
        AutoScroll = true;
        BackColor = Bg;
        flow.FlowDirection = FlowDirection.TopDown;
        flow.WrapContents = false;
        flow.AutoSize = true;
        flow.AutoSizeMode = AutoSizeMode.GrowAndShrink;
        flow.BackColor = Bg;
        flow.Location = new Point(14, 10);
        Controls.Add(flow);
        MouseWheel += Wheel;
        flow.MouseWheel += Wheel;
        Resize += (o, e) => { if (cur != null && Math.Abs(lastW - Width) > 25) Render(cur); };
    }

    void Wheel(object o, MouseEventArgs e)
    {
        if ((ModifierKeys & Keys.Control) != 0 && OnCtrlWheel != null) OnCtrlWheel(e.Delta);
    }

    Label Mk(string t, float size, Color c, FontStyle st = FontStyle.Regular, int indent = 0)
    {
        bool rtl = Util.IsArabic(t);
        var f = new Font("Segoe UI", (float)(size * Zoom), st);
        int w = W - indent;
        var sz = TextRenderer.MeasureText(t, f, new Size(w, 0), TextFormatFlags.WordBreak | (rtl ? TextFormatFlags.RightToLeft : 0));
        var l = new Label { Text = t, Font = f, ForeColor = c, AutoSize = false, Width = w, Height = sz.Height + 6, Margin = new Padding(indent, 0, 0, 2), BackColor = Bg };
        if (rtl) l.RightToLeft = RightToLeft.Yes;
        l.MouseWheel += Wheel;
        return l;
    }

    Label Sep()
    {
        return new Label { AutoSize = false, Width = W, Height = 1, BackColor = Color.FromArgb(55, 60, 72), Margin = new Padding(0, 4, 0, 6) };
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
                if (rest.Length > 0) flow.Controls.Add(Mk(rest, 12f, Util.IsArabic(rest) ? TransC : TextC, FontStyle.Regular, 24));
            }
            else if (ln[0] == '=') flow.Controls.Add(Mk(ln, 10.5f, Dim, FontStyle.Regular, 24));
            else if (ln[0] == '"') flow.Controls.Add(Mk(ln, 10.5f, Dim, FontStyle.Italic, 24));
            else flow.Controls.Add(Mk(ln, 12f, Util.IsArabic(ln) ? TransC : TextC, FontStyle.Regular, 14));
        }
    }

    public int Render(Result r)
    {
        cur = r;
        lastW = Width;
        SuspendLayout();
        flow.SuspendLayout();
        foreach (Control c in flow.Controls.Cast<Control>().ToList()) { flow.Controls.Remove(c); c.Dispose(); }
        if (!string.IsNullOrEmpty(r.Phonetic)) flow.Controls.Add(Mk(r.Phonetic + (r.Lemma != null ? "   (" + r.Lemma + ")" : ""), 11f, Dim));
        foreach (var e in r.Offline)
        {
            flow.Controls.Add(Mk("\u2022 " + e.Head, 14f, HeadC, FontStyle.Bold));
            AddLines(e.Text);
            if (!string.IsNullOrEmpty(e.Example)) flow.Controls.Add(Mk(e.Example, 11f, Dim, FontStyle.Italic, 14));
            flow.Controls.Add(Mk("[" + e.Dict + "]", 9f, Dim, FontStyle.Regular, 14));
            flow.Controls.Add(Sep());
        }
        if (r.Translation != null)
        {
            flow.Controls.Add(Mk("\u2022 " + r.Word, 14f, HeadC, FontStyle.Bold));
            flow.Controls.Add(Mk(r.Translation, 15f, TransC, FontStyle.Regular, 14));
            flow.Controls.Add(Sep());
        }
        foreach (var d in r.Defs)
        {
            flow.Controls.Add(Mk("[" + d.Pos + "]", 11f, PosC, FontStyle.Bold));
            flow.Controls.Add(Mk(d.Text, 12f, TextC, FontStyle.Regular, 14));
            if (!string.IsNullOrEmpty(d.Example)) flow.Controls.Add(Mk("\u201C" + d.Example + "\u201D", 11f, Dim, FontStyle.Italic, 14));
        }
        if (r.Examples.Count > 0)
        {
            flow.Controls.Add(Sep());
            flow.Controls.Add(Mk("Examples", 11f, PosC, FontStyle.Bold));
            foreach (var ex in r.Examples)
            {
                flow.Controls.Add(Mk(ex[0], 11f, TextC, FontStyle.Regular, 8));
                flow.Controls.Add(Mk(ex[1], 11.5f, TransC, FontStyle.Regular, 8));
            }
        }
        int n = r.Offline.Count + (r.Translation != null ? 1 : 0) + r.Defs.Count;
        if (n == 0 && !r.Loading) flow.Controls.Add(Mk("No result. Check the connection or add a dictionary.", 11f, Dim));
        if (r.Loading) flow.Controls.Add(Mk("Looking up...", 11f, Dim));
        flow.ResumeLayout(true);
        ResumeLayout(true);
        AutoScrollPosition = new Point(0, 0);
        return n;
    }
}

class MainWindow : Form
{
    readonly Settings S;
    readonly Action changed, reload;
    readonly Action<Result> speak, save;
    readonly Action<double> zoomChanged;
    readonly Panel pDict = new Panel(), pDicts = new Panel(), pSet = new Panel();
    readonly Button[] nav = new Button[4];
    readonly Panel pHist = new Panel();
    readonly ListView lvh = new ListView();
    readonly TextBox boxh = new TextBox();
    readonly CheckBox cbOnline = new CheckBox();
    readonly TextBox box = new TextBox();
    readonly Label lblCount = new Label();
    readonly ResultView view = new ResultView();
    readonly ListView lv = new ListView();
    readonly Label lblDicts = new Label();
    readonly CheckBox cbEnabled = new CheckBox(), cbOcr = new CheckBox(), cbStart = new CheckBox();
    readonly ComboBox cbTrig = new ComboBox(), cbLang = new ComboBox();
    readonly NumericUpDown nudDwell = new NumericUpDown();
    Panel side;
    Result cur;
    bool loading;
    int gen;
    static readonly Color Bg = Color.FromArgb(30, 33, 40), Side = Color.FromArgb(24, 26, 32), Field = Color.FromArgb(46, 50, 60), Dim = Color.FromArgb(140, 146, 160);
    static readonly string[][] Trigs = { new[] { "ctrl", "Hold Ctrl" }, new[] { "alt", "Hold Alt" }, new[] { "shift", "Hold Shift" }, new[] { "none", "Hover only (no key)" } };
    static readonly string[][] Langs = { new[] { "ar", "Arabic" }, new[] { "en", "English" }, new[] { "fr", "French" }, new[] { "es", "Spanish" }, new[] { "de", "German" }, new[] { "tr", "Turkish" }, new[] { "ru", "Russian" } };

    public MainWindow(Settings s, Action changed, Action reload, Action<Result> speak, Action<Result> save, Action<double> zoomChanged)
    {
        S = s; this.changed = changed; this.reload = reload; this.speak = speak; this.save = save; this.zoomChanged = zoomChanged;
        Text = "HoverDict v" + App.Ver;
        Size = new Size(980, 680);
        MinimumSize = new Size(720, 480);
        StartPosition = FormStartPosition.CenterScreen;
        BackColor = Bg;
        ForeColor = Color.White;
        Font = new Font("Segoe UI", 10f);
        BuildNav();
        BuildDict();
        BuildDicts();
        BuildSettings();
        BuildHist();
        Controls.Add(pDict); Controls.Add(pHist); Controls.Add(pDicts); Controls.Add(pSet);
        foreach (var p in new[] { pDict, pHist, pDicts, pSet }) { p.Dock = DockStyle.Fill; p.BackColor = Bg; }
        foreach (var p in new[] { pDict, pHist, pDicts, pSet }) p.BringToFront();
        side.SendToBack();
        Select(0);
        FormClosing += (o, e) => { if (e.CloseReason == CloseReason.UserClosing) { e.Cancel = true; Hide(); } };
        Activated += (o, e) => LoadSettings();
        AllowDrop = true;
        DragEnter += OnDragEnter;
        DragDrop += OnDragDrop;
        foreach (var c in new Control[] { pDict, pHist, pDicts, pSet, lv, lvh, view })
        {
            c.AllowDrop = true;
            c.DragEnter += OnDragEnter;
            c.DragDrop += OnDragDrop;
        }
    }

    void BuildNav()
    {
        side = new Panel { Dock = DockStyle.Left, Width = 170, BackColor = Side };
        var title = new Label { Text = "HoverDict", ForeColor = Color.White, Font = new Font("Segoe UI Semibold", 16f), Location = new Point(16, 14), AutoSize = true };
        side.Controls.Add(title);
        var names = new[] { "Dictionary", "History", "Dictionaries", "Settings" };
        for (int i = 0; i < 4; i++)
        {
            int k = i;
            var b = new Button { Text = names[i], Location = new Point(0, 70 + i * 46), Size = new Size(170, 42), FlatStyle = FlatStyle.Flat, ForeColor = Color.White, BackColor = Side, TextAlign = ContentAlignment.MiddleLeft, Padding = new Padding(14, 0, 0, 0), Font = new Font("Segoe UI", 11f) };
            b.FlatAppearance.BorderSize = 0;
            b.Click += (o, e) => Select(k);
            nav[i] = b;
            side.Controls.Add(b);
        }
        side.Controls.Add(new Label { Text = "v" + App.Ver, ForeColor = Dim, Dock = DockStyle.Bottom, Height = 30, TextAlign = ContentAlignment.MiddleCenter });
        Controls.Add(side);
    }

    void Select(int i)
    {
        pDict.Visible = i == 0; pHist.Visible = i == 1; pDicts.Visible = i == 2; pSet.Visible = i == 3;
        for (int k = 0; k < 4; k++) nav[k].BackColor = k == i ? Color.FromArgb(52, 120, 246) : Side;
        if (i == 1) RefreshHist();
        if (i == 2) RefreshDicts();
        if (i == 3) LoadSettings();
        if (i == 0) box.Focus();
    }

    public void ShowMain()
    {
        if (!Visible) Show();
        if (WindowState == FormWindowState.Minimized) WindowState = FormWindowState.Normal;
        Activate();
        box.Focus();
    }

    public void Lookup(string text)
    {
        ShowMain();
        Select(0);
        box.Text = text;
        DoSearch();
    }

    Button Btn(string t, int w, EventHandler click)
    {
        var b = new Button { Text = t, Size = new Size(w, 34), FlatStyle = FlatStyle.Flat, BackColor = Field, ForeColor = Color.White, Font = new Font("Segoe UI Emoji", 10f), Margin = new Padding(4, 0, 0, 0) };
        b.FlatAppearance.BorderSize = 0;
        b.Click += click;
        return b;
    }

    void BuildDict()
    {
        var top = new Panel { Dock = DockStyle.Top, Height = 92, BackColor = Bg };
        box.Location = new Point(16, 16);
        box.Size = new Size(500, 34);
        box.Font = new Font("Segoe UI", 13f);
        box.BackColor = Field;
        box.ForeColor = Color.White;
        box.BorderStyle = BorderStyle.FixedSingle;
        box.Anchor = AnchorStyles.Top | AnchorStyles.Left | AnchorStyles.Right;
        box.KeyDown += (o, e) => { if (e.KeyCode == Keys.Enter) { e.SuppressKeyPress = true; DoSearch(); } };
        top.Controls.Add(box);
        var go = Btn("Search", 90, (o, e) => DoSearch());
        go.Location = new Point(524, 16);
        go.Anchor = AnchorStyles.Top | AnchorStyles.Right;
        top.Controls.Add(go);
        lblCount.Location = new Point(16, 60);
        lblCount.AutoSize = true;
        lblCount.ForeColor = Dim;
        lblCount.Font = new Font("Segoe UI Semibold", 10.5f);
        top.Controls.Add(lblCount);
        var bar = new FlowLayoutPanel { Location = new Point(300, 54), Size = new Size(320, 36), FlowDirection = FlowDirection.RightToLeft, Anchor = AnchorStyles.Top | AnchorStyles.Right, BackColor = Bg };
        bar.Controls.Add(Btn("\u2605", 40, (o, e) => { if (cur != null) save(cur); }));
        bar.Controls.Add(Btn("\U0001F50A", 40, (o, e) => { if (cur != null) speak(cur); }));
        bar.Controls.Add(Btn("A+", 44, (o, e) => Zoom(0.15)));
        bar.Controls.Add(Btn("A\u2212", 44, (o, e) => Zoom(-0.15)));
        top.Controls.Add(bar);
        view.Dock = DockStyle.Fill;
        view.Zoom = S.Zoom;
        view.OnCtrlWheel = d => Zoom(d > 0 ? 0.1 : -0.1);
        pDict.Controls.Add(view);
        pDict.Controls.Add(top);
        top.SendToBack();
        view.BringToFront();
    }

    void Zoom(double d)
    {
        view.Zoom = Math.Max(0.7, Math.Min(2.4, view.Zoom + d));
        S.Zoom = view.Zoom;
        S.Save();
        zoomChanged(view.Zoom);
        if (cur != null) view.Render(cur);
    }

    async void DoSearch()
    {
        var w = (box.Text ?? "").Trim();
        if (w.Length == 0) return;
        int my = ++gen;
        lblCount.Text = "...";
        view.Zoom = S.Zoom;
        view.Render(new Result { Word = w, Loading = true });
        Result r;
        try { r = await global::Lookup.Run(w, S, new[] { w }); }
        catch { r = new Result { Word = w }; }
        if (my != gen) return;
        cur = r;
        int n = view.Render(r);
        if (n > 0) History.Add(w);
        lblCount.Text = n + (n == 1 ? " match" : " matches");
    }

    void BuildDicts()
    {
        var hint = new Label { Text = "Dictionary files in your dictionaries folder. Supported: Lingvo DSL (.dsl, .dsl.dz), .tsv, .txt, .csv, .json, StarDict (.ifo with .idx and .dict/.dict.dz), XDXF (.xdxf). You can also drop files or a folder on this window. Babylon .bgl, MDict and SQLite are not supported yet.", Location = new Point(16, 14), Size = new Size(700, 40), ForeColor = Dim };
        hint.Anchor = AnchorStyles.Top | AnchorStyles.Left | AnchorStyles.Right;
        pDicts.Controls.Add(hint);
        lv.View = View.Details;
        lv.FullRowSelect = true;
        lv.BackColor = Field;
        lv.ForeColor = Color.White;
        lv.BorderStyle = BorderStyle.None;
        lv.Columns.Add("File", 380);
        lv.Columns.Add("Type", 150);
        lv.Columns.Add("Size", 100);
        lv.Location = new Point(16, 60);
        lv.Size = new Size(700, 380);
        lv.Anchor = AnchorStyles.Top | AnchorStyles.Left | AnchorStyles.Right | AnchorStyles.Bottom;
        pDicts.Controls.Add(lv);
        var row = new FlowLayoutPanel { Dock = DockStyle.Bottom, Height = 90, Padding = new Padding(12, 10, 0, 0), BackColor = Bg };
        row.Controls.Add(Btn("Add dictionary...", 160, (o, e) => AddDict()));
        row.Controls.Add(Btn("Remove selected", 150, (o, e) => RemoveDict()));
        row.Controls.Add(Btn("Open folder", 120, (o, e) => { Directory.CreateDirectory(Dicts.DirPath); System.Diagnostics.Process.Start("explorer.exe", Dicts.DirPath); }));
        row.Controls.Add(Btn("Reload", 100, (o, e) => { reload(); RefreshDicts(); }));
        lblDicts.AutoSize = true;
        lblDicts.ForeColor = Dim;
        lblDicts.Margin = new Padding(14, 10, 0, 0);
        row.Controls.Add(lblDicts);
        pDicts.Controls.Add(row);
        row.SendToBack();
    }

    void OnDragEnter(object o, DragEventArgs e)
    {
        e.Effect = e.Data.GetDataPresent(DataFormats.FileDrop) ? DragDropEffects.Copy : DragDropEffects.None;
    }

    void CopyInto(string src)
    {
        if (Directory.Exists(src))
        {
            foreach (var f in Directory.GetFiles(src)) CopyInto(f);
            return;
        }
        try { File.Copy(src, Path.Combine(Dicts.DirPath, Path.GetFileName(src)), true); } catch { }
    }

    void OnDragDrop(object o, DragEventArgs e)
    {
        var files = e.Data.GetData(DataFormats.FileDrop) as string[];
        if (files == null) return;
        Directory.CreateDirectory(Dicts.DirPath);
        foreach (var f in files) CopyInto(f);
        reload();
        Select(2);
    }

    void BuildHist()
    {
        var top = new Panel { Dock = DockStyle.Top, Height = 62, BackColor = Bg };
        boxh.Location = new Point(16, 14);
        boxh.Size = new Size(340, 30);
        boxh.Font = new Font("Segoe UI", 11f);
        boxh.BackColor = Field;
        boxh.ForeColor = Color.White;
        boxh.BorderStyle = BorderStyle.FixedSingle;
        boxh.TextChanged += (o, e) => RefreshHist();
        top.Controls.Add(boxh);
        var clear = Btn("Clear history", 130, (o, e) =>
        {
            if (MessageBox.Show(this, "Delete all search history?", "Clear history", MessageBoxButtons.YesNo) == DialogResult.Yes) { History.Clear(); RefreshHist(); }
        });
        clear.Location = new Point(366, 12);
        top.Controls.Add(clear);
        var exp = Btn("Export saved words...", 190, (o, e) => ExportSaved());
        exp.Location = new Point(504, 12);
        top.Controls.Add(exp);
        lvh.View = View.Details;
        lvh.FullRowSelect = true;
        lvh.BackColor = Field;
        lvh.ForeColor = Color.White;
        lvh.BorderStyle = BorderStyle.None;
        lvh.Columns.Add("Word", 300);
        lvh.Columns.Add("Times", 80);
        lvh.Columns.Add("Last searched", 200);
        lvh.Dock = DockStyle.Fill;
        lvh.Font = new Font("Segoe UI", 11f);
        lvh.DoubleClick += (o, e) => { if (lvh.SelectedItems.Count > 0) Lookup(lvh.SelectedItems[0].Text); };
        pHist.Controls.Add(lvh);
        pHist.Controls.Add(top);
        top.SendToBack();
        lvh.BringToFront();
    }

    void RefreshHist()
    {
        lvh.Items.Clear();
        foreach (var it in History.Search(boxh.Text).Take(2000))
        {
            var li = new ListViewItem(it.Word);
            li.SubItems.Add(it.Count.ToString());
            li.SubItems.Add(it.Time.ToString("yyyy-MM-dd HH:mm"));
            lvh.Items.Add(li);
        }
    }

    void ExportSaved()
    {
        var src = Path.Combine(Settings.Dir, "saved.tsv");
        if (!File.Exists(src)) { MessageBox.Show(this, "No saved words yet. Use the star button on a result.", "Export"); return; }
        using (var d = new SaveFileDialog())
        {
            d.Filter = "Anki / TSV (*.tsv)|*.tsv|CSV (*.csv)|*.csv";
            d.FileName = "hoverdict-saved-words";
            if (d.ShowDialog(this) != DialogResult.OK) return;
            try
            {
                var lines = File.ReadAllLines(src);
                if (d.FileName.EndsWith(".csv", StringComparison.OrdinalIgnoreCase))
                    lines = lines.Select(l => string.Join(",", l.Split('\t').Select(c => "\"" + c.Replace("\"", "\"\"") + "\""))).ToArray();
                File.WriteAllLines(d.FileName, lines, new System.Text.UTF8Encoding(true));
            }
            catch (Exception ex) { MessageBox.Show(this, ex.Message, "Export failed"); }
        }
    }

    void RefreshDicts()
    {
        lv.Items.Clear();
        try
        {
            Directory.CreateDirectory(Dicts.DirPath);
            foreach (var f in Directory.GetFiles(Dicts.DirPath).OrderBy(x => x))
            {
                var name = Path.GetFileName(f);
                if (name == "README.txt") continue;
                var ext = Path.GetExtension(f).ToLowerInvariant();
                string type = ext == ".dsl" || f.EndsWith(".dsl.dz", StringComparison.OrdinalIgnoreCase) ? "Lingvo DSL" : ext == ".ifo" ? "StarDict" : (ext == ".idx" || ext == ".dict" || ext == ".dz" || ext == ".gz") ? "StarDict data" : (ext == ".xdxf" || ext == ".xml") ? "XDXF" : ext == ".json" ? "JSON" : (ext == ".tsv" || ext == ".txt" || ext == ".csv") ? "Word list" : ext == ".bgl" ? "Babylon (not supported yet)" : "Unknown";
                var it = new ListViewItem(name);
                it.SubItems.Add(type);
                it.SubItems.Add((new FileInfo(f).Length / 1024) + " KB");
                it.Tag = f;
                lv.Items.Add(it);
            }
        }
        catch { }
        lblDicts.Text = Dicts.Count + " entries loaded";
    }

    void AddDict()
    {
        using (var d = new OpenFileDialog())
        {
            d.Multiselect = true;
            d.Filter = "Dictionaries|*.dsl;*.dz;*.tsv;*.txt;*.csv;*.json;*.ifo;*.idx;*.dict;*.xdxf;*.xml;*.bgl|All files|*.*";
            if (d.ShowDialog(this) != DialogResult.OK) return;
            Directory.CreateDirectory(Dicts.DirPath);
            foreach (var f in d.FileNames)
            {
                try { File.Copy(f, Path.Combine(Dicts.DirPath, Path.GetFileName(f)), true); } catch { }
            }
        }
        reload();
        RefreshDicts();
    }

    void RemoveDict()
    {
        if (lv.SelectedItems.Count == 0) return;
        var f = lv.SelectedItems[0].Tag as string;
        if (f == null) return;
        if (MessageBox.Show(this, "Remove " + Path.GetFileName(f) + " from HoverDict?", "Remove dictionary", MessageBoxButtons.YesNo) != DialogResult.Yes) return;
        try { File.Delete(f); } catch { }
        reload();
        RefreshDicts();
    }

    Label Lbl(string t, int y)
    {
        var l = new Label { Text = t, Location = new Point(24, y + 4), AutoSize = true, ForeColor = Color.White };
        pSet.Controls.Add(l);
        return l;
    }

    void BuildSettings()
    {
        cbEnabled.Text = "Hover lookup enabled";
        cbEnabled.Location = new Point(24, 20);
        cbEnabled.AutoSize = true;
        pSet.Controls.Add(cbEnabled);
        Lbl("Trigger key", 64);
        cbTrig.Location = new Point(220, 64); cbTrig.Width = 220; cbTrig.DropDownStyle = ComboBoxStyle.DropDownList;
        foreach (var t in Trigs) cbTrig.Items.Add(t[1]);
        pSet.Controls.Add(cbTrig);
        Lbl("Translate to", 110);
        cbLang.Location = new Point(220, 110); cbLang.Width = 220; cbLang.DropDownStyle = ComboBoxStyle.DropDownList;
        foreach (var t in Langs) cbLang.Items.Add(t[1]);
        pSet.Controls.Add(cbLang);
        Lbl("Hover delay (ms)", 156);
        nudDwell.Location = new Point(220, 156); nudDwell.Width = 100; nudDwell.Minimum = 100; nudDwell.Maximum = 3000; nudDwell.Increment = 50;
        pSet.Controls.Add(nudDwell);
        cbOnline.Text = "Use online sources too (optional extras, needs internet)";
        cbOnline.Location = new Point(24, 276); cbOnline.AutoSize = true;
        pSet.Controls.Add(cbOnline);
        cbOcr.Text = "Read words from the screen (OCR)";
        cbOcr.Location = new Point(24, 204); cbOcr.AutoSize = true;
        pSet.Controls.Add(cbOcr);
        cbStart.Text = "Start with Windows";
        cbStart.Location = new Point(24, 240); cbStart.AutoSize = true;
        pSet.Controls.Add(cbStart);
        var note = new Label { Text = "Settings apply immediately. Data folder: " + Settings.Dir, Location = new Point(24, 320), AutoSize = true, ForeColor = Dim };
        pSet.Controls.Add(note);
        var attr = new Label { Text = "Offline data: Wiktionary via kaikki.org (CC BY-SA 4.0), WordNet 3.0 (Princeton). Online extras: dictionaryapi.dev, MyMemory, Tatoeba (CC BY 2.0 FR).", Location = new Point(24, 350), Size = new Size(700, 50), ForeColor = Dim };
        pSet.Controls.Add(attr);
        cbEnabled.CheckedChanged += (o, e) => Apply();
        cbTrig.SelectedIndexChanged += (o, e) => Apply();
        cbLang.SelectedIndexChanged += (o, e) => Apply();
        nudDwell.ValueChanged += (o, e) => Apply();
        cbOcr.CheckedChanged += (o, e) => Apply();
        cbOnline.CheckedChanged += (o, e) => Apply();
        cbStart.CheckedChanged += (o, e) => { if (!loading) App.SetStartup(cbStart.Checked); };
    }

    void LoadSettings()
    {
        loading = true;
        cbEnabled.Checked = S.Enabled;
        cbOcr.Checked = S.Ocr;
        cbOnline.Checked = S.Online;
        cbStart.Checked = App.StartupOn();
        nudDwell.Value = Math.Max(nudDwell.Minimum, Math.Min(nudDwell.Maximum, S.DwellMs));
        cbTrig.SelectedIndex = Math.Max(0, Array.FindIndex(Trigs, t => t[0] == S.Trigger));
        cbLang.SelectedIndex = Math.Max(0, Array.FindIndex(Langs, t => t[0] == S.Target));
        loading = false;
    }

    void Apply()
    {
        if (loading) return;
        S.Enabled = cbEnabled.Checked;
        S.Ocr = cbOcr.Checked;
        S.Online = cbOnline.Checked;
        S.DwellMs = (int)nudDwell.Value;
        if (cbTrig.SelectedIndex >= 0) S.Trigger = Trigs[cbTrig.SelectedIndex][0];
        if (cbLang.SelectedIndex >= 0) S.Target = Langs[cbLang.SelectedIndex][0];
        S.Save();
        changed();
    }
}
