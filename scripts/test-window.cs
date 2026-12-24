// A small window for scripts/test-actions.mjs. It writes everything that happens in it into a file, so that the test sees
// whether NEXUS really pressed, typed and chose what it says.
using System;
using System.Drawing;
using System.IO;
using System.Text;
using System.Windows.Forms;

class TestWindow : Form {
    readonly string file;
    readonly TextBox name = new TextBox(), city = new TextBox(), secret = new TextBox();
    readonly CheckBox agree = new CheckBox();
    readonly ComboBox colour = new ComboBox();
    readonly Label note = new Label();
    int count;
    bool deleted;

    TestWindow(string file) {
        this.file = file;
        Text = "Window for tests";
        ClientSize = new Size(520, 420);
        StartPosition = FormStartPosition.CenterScreen;
        Font = new Font("Segoe UI", 12);
        var menu = new MenuStrip();
        var first = new ToolStripMenuItem("File");
        first.DropDownItems.Add("Say hello", null, delegate { note.Text = "Hello from the menu"; Save(); });
        menu.Items.Add(first);
        MainMenuStrip = menu;
        Row("Name", name, 60); Row("City", city, 105); Row("Secret", secret, 150);
        secret.UseSystemPasswordChar = true;
        agree.Text = "Agree"; agree.AccessibleName = "Agree"; agree.SetBounds(140, 195, 200, 30);
        colour.DropDownStyle = ComboBoxStyle.DropDownList; colour.Items.AddRange(new object[] { "Red", "Green", "Blue" });
        Row("Colour", colour, 235);
        note.SetBounds(20, 285, 470, 30); note.Text = "Nothing yet";
        Controls.AddRange(new Control[] { menu, agree, note, Button("Count", 20, delegate { count++; }), Button("Delete all", 190, delegate { deleted = true; }) });
        agree.CheckedChanged += delegate { Save(); }; colour.SelectedIndexChanged += delegate { Save(); };
        Save();
    }
    Button Button(string text, int x, Action act) {
        var b = new Button { Text = text };
        b.SetBounds(x, 335, 150, 42);
        b.Click += delegate { act(); Save(); };
        return b;
    }
    void Row(string label, Control c, int y) {
        var l = new Label { Text = label };
        l.SetBounds(20, y + 3, 110, 28);
        c.SetBounds(140, y, 340, 30);
        c.AccessibleName = label;
        c.TextChanged += delegate { Save(); };
        Controls.Add(l); Controls.Add(c);
    }
    void Save() {
        var s = "name=" + name.Text + "\ncity=" + city.Text + "\nsecret=" + secret.Text + "\nagree=" + agree.Checked + "\ncolour=" + colour.Text + "\ncount=" + count + "\ndeleted=" + deleted + "\n";
        File.WriteAllText(file, s, new UTF8Encoding(false));
    }
    [STAThread]
    static void Main(string[] a) { Application.EnableVisualStyles(); Application.Run(new TestWindow(a[0])); }
}
