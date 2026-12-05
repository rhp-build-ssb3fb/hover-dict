using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;

// One PNG icon set, drawn in the popup's coloured style and reused by both windows.
// Every glyph is drawn as vector paths, never as a font glyph: emoji and symbol codepoints
// resolve differently on other machines and an Arabic Windows may show a box or nothing.
static class Icons
{
    static readonly string[] Names = { "dict", "speak", "star", "book", "quiz", "history", "books", "gear", "globe", "aminus", "aplus", "mode", "hamb", "staron", "close", "wand", "pin", "openmain", "copyword", "copydef" };

    static string Dir { get { return Path.Combine(Settings.Dir, "icons"); } }

    public static Image Get(string name, int size)
    {
        if (size < 12) size = 16;
        string path = Path.Combine(Dir, name + "-" + size + ".png");
        try
        {
            if (File.Exists(path))
            {
                var bytes = File.ReadAllBytes(path);
                var ms = new MemoryStream(bytes);
                return Image.FromStream(ms);
            }
        }
        catch { }
        var bmp = Draw(name, size);
        try { Directory.CreateDirectory(Dir); bmp.Save(path, ImageFormat.Png); } catch { }
        return bmp;
    }

    // Writes the whole set at both sizes and returns how many files exist.
    public static int WriteAll()
    {
        int n = 0;
        try { Directory.CreateDirectory(Dir); } catch { }
        foreach (var name in Names)
        {
            foreach (int size in new[] { 16, 24 })
            {
                try
                {
                    var bmp = Draw(name, size);
                    bmp.Save(Path.Combine(Dir, name + "-" + size + ".png"), ImageFormat.Png);
                    n++;
                }
                catch { }
            }
        }
        return n;
    }

    public static string[] AllNames { get { return Names; } }

    static Color Tint(string name)
    {
        switch (name)
        {
            case "dict": return Color.FromArgb(78, 110, 142);
            case "speak": return Color.FromArgb(40, 128, 226);
            case "star": return Color.FromArgb(212, 158, 44);
            case "staron": return Color.FromArgb(255, 200, 87);
            case "book": return Color.FromArgb(122, 90, 168);
            case "quiz": return Color.FromArgb(47, 158, 143);
            case "history": return Color.FromArgb(107, 122, 143);
            case "books": return Color.FromArgb(62, 110, 94);
            case "gear": return Color.FromArgb(90, 100, 114);
            case "globe": return Color.FromArgb(47, 127, 168);
            case "aminus": return Color.FromArgb(63, 160, 106);
            case "aplus": return Color.FromArgb(92, 104, 126);
            case "mode": return Color.FromArgb(138, 110, 74);
            case "close": return Color.FromArgb(206, 72, 72);
            case "wand": return Color.FromArgb(126, 92, 216);
            case "pin": return Color.FromArgb(120, 100, 190);
            case "openmain": return Color.FromArgb(34, 148, 138);
            case "copyword": return Color.FromArgb(52, 140, 128);
            case "copydef": return Color.FromArgb(96, 116, 140);
            default: return Color.FromArgb(0, 0, 0);
        }
    }

    static Bitmap Draw(string name, int size)
    {
        var bmp = new Bitmap(size, size, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bmp))
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.PixelOffsetMode = PixelOffsetMode.HighQuality;
            g.Clear(Color.Transparent);
            if (name != "hamb")
            {
                var c = Tint(name);
                int r = Math.Max(3, size / 5);
                using (var path = Round(new Rectangle(0, 0, size - 1, size - 1), r))
                using (var lg = new LinearGradientBrush(new Rectangle(0, 0, size, size), Lighten(c, 0.18), Darken(c, 0.10), LinearGradientMode.Vertical))
                {
                    g.FillPath(lg, path);
                    using (var pen = new Pen(Lighten(c, 0.34), 1f)) g.DrawPath(pen, path);
                }
            }
            Shape(g, name, size);
        }
        return bmp;
    }

    static PointF P(float x, float y, float u) { return new PointF(x * u, y * u); }

    static PointF[] Star(float cx, float cy, float outer, float inner)
    {
        var pts = new PointF[10];
        for (int i = 0; i < 10; i++)
        {
            double a = -Math.PI / 2 + i * Math.PI / 5;
            float r = (i % 2 == 0) ? outer : inner;
            pts[i] = new PointF((float)(cx + Math.Cos(a) * r), (float)(cy + Math.Sin(a) * r));
        }
        return pts;
    }

    // Every glyph, drawn with paths and lines only.
    static void Shape(Graphics g, string name, int size)
    {
        float u = size / 24f;
        var white = new SolidBrush(Color.White);
        var pen = new Pen(Color.White, Math.Max(1.3f, 2f * u));
        pen.StartCap = LineCap.Round;
        pen.EndCap = LineCap.Round;
        pen.LineJoin = LineJoin.Round;
        try
        {
            switch (name)
            {
                case "dict":
                    g.DrawEllipse(pen, 4.5f * u, 4.5f * u, 10.5f * u, 10.5f * u);
                    g.DrawLine(pen, 14.2f * u, 14.2f * u, 19.5f * u, 19.5f * u);
                    break;
                case "speak":
                    g.FillPolygon(white, new[] { P(3.5f, 9.5f, u), P(8f, 9.5f, u), P(13f, 5f, u), P(13f, 19f, u), P(8f, 14.5f, u), P(3.5f, 14.5f, u) });
                    g.DrawArc(pen, 11f * u, 7.5f * u, 9f * u, 9f * u, -55, 110);
                    break;
                case "star":
                case "staron":
                    g.FillPolygon(white, Star(12f * u, 12.5f * u, 9f * u, 3.9f * u));
                    break;
                case "book":
                    g.DrawRectangle(pen, 6f * u, 4f * u, 12f * u, 16f * u);
                    g.FillPolygon(white, new[] { P(9f, 7f, u), P(15f, 7f, u), P(15f, 13f, u), P(12f, 10.5f, u), P(9f, 13f, u) });
                    break;
                case "quiz":
                    g.DrawEllipse(pen, 3.5f * u, 3.5f * u, 17f * u, 17f * u);
                    g.DrawEllipse(pen, 7.5f * u, 7.5f * u, 9f * u, 9f * u);
                    g.FillEllipse(white, 10.5f * u, 10.5f * u, 3f * u, 3f * u);
                    break;
                case "history":
                    g.DrawEllipse(pen, 3.5f * u, 3.5f * u, 17f * u, 17f * u);
                    g.DrawLine(pen, 12f * u, 12.5f * u, 12f * u, 7f * u);
                    g.DrawLine(pen, 12f * u, 12.5f * u, 16f * u, 14.5f * u);
                    break;
                case "books":
                    g.DrawRectangle(pen, 4.5f * u, 6f * u, 4.5f * u, 13f * u);
                    g.DrawRectangle(pen, 9.75f * u, 4f * u, 4.5f * u, 15f * u);
                    g.DrawRectangle(pen, 15f * u, 7f * u, 4.5f * u, 12f * u);
                    break;
                case "gear":
                    g.DrawEllipse(pen, 8f * u, 8f * u, 8f * u, 8f * u);
                    for (int i = 0; i < 8; i++)
                    {
                        double a = i * Math.PI / 4;
                        g.DrawLine(pen,
                            (float)(12 * u + Math.Cos(a) * 6.6 * u), (float)(12 * u + Math.Sin(a) * 6.6 * u),
                            (float)(12 * u + Math.Cos(a) * 9.6 * u), (float)(12 * u + Math.Sin(a) * 9.6 * u));
                    }
                    break;
                case "globe":
                    g.DrawEllipse(pen, 3.5f * u, 3.5f * u, 17f * u, 17f * u);
                    g.DrawEllipse(pen, 3.5f * u, 9f * u, 17f * u, 6f * u);
                    g.DrawLine(pen, 12f * u, 3.5f * u, 12f * u, 20.5f * u);
                    break;
                case "mode":
                    g.DrawLine(pen, 4.5f * u, 9f * u, 17f * u, 9f * u);
                    g.FillPolygon(white, new[] { P(19.5f, 9f, u), P(15.5f, 6.2f, u), P(15.5f, 11.8f, u) });
                    g.DrawLine(pen, 19.5f * u, 15.5f * u, 7f * u, 15.5f * u);
                    g.FillPolygon(white, new[] { P(4.5f, 15.5f, u), P(8.5f, 12.7f, u), P(8.5f, 18.3f, u) });
                    break;
                case "hamb":
                    for (int i = 0; i < 3; i++) g.DrawLine(pen, 5f * u, (8f + 4f * i) * u, 19f * u, (8f + 4f * i) * u);
                    break;
                case "close":
                    g.DrawLine(pen, 6.5f * u, 6.5f * u, 17.5f * u, 17.5f * u);
                    g.DrawLine(pen, 17.5f * u, 6.5f * u, 6.5f * u, 17.5f * u);
                    break;
                case "wand":
                    g.DrawLine(pen, 4.5f * u, 19.5f * u, 13.5f * u, 10.5f * u);
                    g.FillPolygon(white, Star(16f * u, 7f * u, 5f * u, 2f * u));
                    break;
                case "pin":
                    g.DrawEllipse(pen, 7f * u, 4.5f * u, 10f * u, 10f * u);
                    g.DrawLine(pen, 12f * u, 14.5f * u, 12f * u, 20f * u);
                    break;
                case "openmain":
                    g.DrawRectangle(pen, 4.5f * u, 7.5f * u, 10f * u, 12f * u);
                    g.DrawLine(pen, 12.5f * u, 11.5f * u, 19f * u, 5f * u);
                    g.FillPolygon(white, new[] { P(19.5f, 4.5f, u), P(14f, 4.5f, u), P(19.5f, 10f, u) });
                    break;
                case "copyword":
                    g.DrawRectangle(pen, 8.5f * u, 4f * u, 10.5f * u, 12.5f * u);
                    g.DrawRectangle(pen, 4.5f * u, 8f * u, 10.5f * u, 12.5f * u);
                    break;
                case "copydef":
                    g.DrawRectangle(pen, 5.5f * u, 4f * u, 13f * u, 16f * u);
                    g.DrawLine(pen, 8.5f * u, 9f * u, 15.5f * u, 9f * u);
                    g.DrawLine(pen, 8.5f * u, 12.5f * u, 15.5f * u, 12.5f * u);
                    g.DrawLine(pen, 8.5f * u, 16f * u, 13f * u, 16f * u);
                    break;
                case "aminus":
                case "aplus":
                    // a small letter A and the sign beside it
                    g.DrawLine(pen, 4f * u, 17f * u, 7.5f * u, 6f * u);
                    g.DrawLine(pen, 7.5f * u, 6f * u, 11f * u, 17f * u);
                    g.DrawLine(pen, 5.6f * u, 12.5f * u, 9.4f * u, 12.5f * u);
                    g.DrawLine(pen, 14f * u, 11.5f * u, 20f * u, 11.5f * u);
                    if (name == "aplus") g.DrawLine(pen, 17f * u, 8.5f * u, 17f * u, 14.5f * u);
                    break;
            }
        }
        finally
        {
            pen.Dispose();
            white.Dispose();
        }
    }

    static Color Lighten(Color c, double k)
    {
        return Color.FromArgb(c.A, (int)Math.Min(255, c.R + 255 * k), (int)Math.Min(255, c.G + 255 * k), (int)Math.Min(255, c.B + 255 * k));
    }

    static Color Darken(Color c, double k)
    {
        return Color.FromArgb(c.A, (int)Math.Max(0, c.R - 255 * k), (int)Math.Max(0, c.G - 255 * k), (int)Math.Max(0, c.B - 255 * k));
    }

    static GraphicsPath Round(Rectangle r, int radius)
    {
        var p = new GraphicsPath();
        int d = radius * 2;
        p.AddArc(r.X, r.Y, d, d, 180, 90);
        p.AddArc(r.Right - d, r.Y, d, d, 270, 90);
        p.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
        p.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
        p.CloseFigure();
        return p;
    }
}
