// OctopusBridge: перевод и читы для Unity. Библиотеку загружает сама игра.
// Файлы игры не меняются, сети нет: с программой говорим через файлы рядом с игрой.
// Только mscorlib и C# 5: автор мог вырезать из игры остальное.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Text;
using UnityEngine;
using UnityEngine.SceneManagement;

[assembly: AssemblyTitle("OctopusBridge")]

public static class OctopusBridge {
  internal static string Dir;
  public static void Begin() {
    try {
      Dir = Path.Combine(Path.Combine(Path.GetDirectoryName(Path.GetFullPath(Application.dataPath)), "ob_translation"), "live");
      if (!File.Exists(Path.Combine(Dir, "dict.txt"))) return;
      Words.Load();
      var o = new GameObject("OctopusBridge");
      UnityEngine.Object.DontDestroyOnLoad(o);
      o.AddComponent(typeof(OctopusHost));
      if (Link.On) Application.runInBackground = true;
    } catch (Exception e) { Fail(e); }
  }
  static bool told;
  /// Вид первой ошибки: программа покажет его человеку.
  internal static string Error = "";
  /// Только вид ошибки: в тексте может оказаться строка игры.
  internal static void Fail(Exception e) {
    if (told || Dir == null) return;
    told = true;
    Error = e.GetType().Name;
    try { File.WriteAllText(Path.Combine(Dir, "error.txt"), e.GetType().Name + "\n" + e.StackTrace); } catch { }
  }
}

public class OctopusHost : MonoBehaviour {
  // LateUpdate: игра уже расставила свои надписи, а на экран они ещё не попали
  void LateUpdate() { Step(); }
  public void Step() {
    try { Screen.Step(Time.unscaledTime); } catch (Exception e) { OctopusBridge.Fail(e); }
    try { Cheats.Step(); } catch (Exception e) { OctopusBridge.Fail(e); }
    // Файл занят программой или антивирусом: это обычное дело, повторим в следующий раз
    try { if (Link.On) Link.Step(Time.unscaledTime); } catch (IOException) { } catch (UnauthorizedAccessException) { } catch (Exception e) { OctopusBridge.Fail(e); }
  }
}

// ── Словарь ──

static class Words {
  static readonly Dictionary<string, string> dict = new Dictionary<string, string>();
  static readonly Dictionary<string, bool> done = new Dictionary<string, bool>(), seen = new Dictionary<string, bool>();
  static readonly Dictionary<string, string> conf = new Dictionary<string, string>();
  static readonly List<string> missed = new List<string>();
  static List<string> order;
  /// Растёт с каждым новым переводом: надписи на экране пора проверить заново.
  internal static int Rev;
  internal static int Count { get { return dict.Count; } }

  internal static string Conf(string k) { string v; return conf.TryGetValue(k, out v) ? v : ""; }

  internal static void Load() {
    foreach (var a in Lines("dict.txt")) {
      if (a.Length < 3) continue;
      if (a[0] == "T") Learn(a[1], a[2]);
      else if (a[0] == "S") conf[a[1]] = a[2];
    }
    Link.On = File.Exists(Path.Combine(OctopusBridge.Dir, "link.txt"));
  }

  internal static List<string[]> Lines(string file) {
    var r = new List<string[]>();
    foreach (var l in File.ReadAllText(Path.Combine(OctopusBridge.Dir, file), Encoding.UTF8).Split('\n')) {
      if (l.Length == 0) continue;
      var a = l.Split('\t');
      for (int i = 0; i < a.Length; i++) a[i] = Unescape(a[i]);
      r.Add(a);
    }
    return r;
  }
  static string Unescape(string s) {
    if (s.IndexOf('\\') < 0) return s;
    var b = new StringBuilder();
    for (int i = 0; i < s.Length; i++) {
      char c = s[i];
      if (c == '\\' && i + 1 < s.Length) { c = s[++i]; c = c == 'n' ? '\n' : c == 't' ? '\t' : c == 'r' ? '\r' : c; }
      b.Append(c);
    }
    return b.ToString();
  }

  internal static void Learn(string a, string b) {
    dict[a] = b; done[Key(b)] = true; order = null; Rev++;
  }

  static bool Space(char c) { return c == ' ' || c == '\n' || c == '\r' || c == '\t'; }
  internal static string Key(string s) {
    var b = new StringBuilder(s.Length);
    bool gap = false;
    foreach (char c in s) {
      if (Space(c)) { gap = b.Length > 0; continue; }
      if (gap) b.Append(' ');
      gap = false;
      b.Append(c);
    }
    return b.ToString();
  }
  static bool Digit(char c) { return c >= '0' && c <= '9'; }
  /// «День 5» и «День 6» это одна надпись: числа выносим.
  static string Numbers(string s, List<string> n) {
    var b = new StringBuilder();
    for (int i = 0; i < s.Length;) {
      if (!Digit(s[i])) { b.Append(s[i++]); continue; }
      int j = i;
      while (j < s.Length && Digit(s[j])) j++;
      n.Add(s.Substring(i, j - i));
      b.Append('%').Append(n.Count);
      i = j;
    }
    return b.ToString();
  }
  static string Back(string t, List<string> n) {
    for (int i = n.Count; i > 0; i--) t = t.Replace("%" + i, "\u0001" + i + "\u0001");
    for (int i = n.Count; i > 0; i--) t = t.Replace("\u0001" + i + "\u0001", n[i - 1]);
    return t;
  }
  internal static bool Letters(string s) {
    foreach (char c in s) if (char.IsLetter(c)) return true;
    return false;
  }

  internal static string Find(string s) {
    string k = Key(s), t;
    if (k.Length == 0) return null;
    if (!dict.TryGetValue(k, out t)) {
      var n = new List<string>();
      string p = Numbers(k, n);
      if (n.Count == 0 || !dict.TryGetValue(p, out t)) return null;
      t = Back(t, n);
    }
    int a = 0, b = s.Length;
    while (a < b && Space(s[a])) a++;
    while (b > a && Space(s[b - 1])) b--;
    return s.Substring(0, a) + t + s.Substring(b);
  }

  /// Игра печатает реплику по букве: показываем такую же часть перевода.
  internal static string Part(string s) {
    string k = Key(s);
    if (k.Length < 2) return null;
    if (order == null) { order = new List<string>(dict.Keys); order.Sort(StringComparer.Ordinal); }
    int i = order.BinarySearch(k, StringComparer.Ordinal);
    if (i < 0) i = ~i;
    if (i >= order.Count || !order[i].StartsWith(k, StringComparison.Ordinal)) return null;
    // Начало подходит к нескольким разным репликам: гадать не станем
    if (k.Length < 8 && i + 1 < order.Count && order[i + 1].StartsWith(k, StringComparison.Ordinal) && !order[i + 1].StartsWith(order[i], StringComparison.Ordinal)) return null;
    string t = dict[order[i]];
    int len = Math.Min(t.Length, (int)Math.Ceiling((double)t.Length * k.Length / order[i].Length));
    // Тег разметки не должен оборваться посередине
    int open = len > 0 ? t.LastIndexOf('<', len - 1) : -1;
    if (open >= 0 && t.IndexOf('>', open) >= len) len = open;
    return t.Substring(0, len);
  }

  internal static bool Ours(string s) { return done.ContainsKey(Key(s)); }

  internal static void Miss(string s) {
    if (!Link.On || !Letters(s)) return;
    string k = Key(s);
    if (done.ContainsKey(k)) return;
    k = Numbers(k, new List<string>());
    if (k.Length > 4000 || seen.ContainsKey(k)) return;
    seen[k] = true;
    missed.Add(k);
  }
  internal static List<string> Waiting() { return missed.GetRange(0, Math.Min(300, missed.Count)); }
  internal static void Sent(int n) { missed.RemoveRange(0, n); }
}

// ── Надписи на экране ──

abstract class View {
  internal string Src, Shown;
  internal float Since;
  internal int Rev = -1;
  internal bool Growing, Told, Dressed;
  internal int Failed;
  internal abstract string Text { get; set; }
  internal abstract void Dress(bool longer);
}

static class Screen {
  static readonly Dictionary<int, View> views = new Dictionary<int, View>();
  static float next;
  internal static int Seen, Translated;
  static bool noUi, noTmp, noMesh;
  const float Quiet = 0.4f;

  internal static void Step(float now) {
    bool scan = now >= next || now < next - 5;
    if (scan) { next = now + 0.3f; if (views.Count > 5000) views.Clear(); }
    // Каждый вид надписей отдельно: в игре может не быть нужной библиотеки
    if (!noUi) try { Ugui.Each(scan, now); } catch (Exception e) { noUi = Gone(e); }
    if (!noTmp) try { if (scan) Tmp.Each(now); } catch (Exception e) { noTmp = Gone(e); }
    if (!noMesh) try { if (scan) Mesh.Each(now); } catch (Exception e) { noMesh = Gone(e); }
  }
  /// Библиотеки в игре нет: больше не ищем. Любая другая ошибка пройдёт, следующий кадр попробуем снова.
  static bool Gone(Exception e) {
    if (e is FileNotFoundException) return true;
    OctopusBridge.Fail(e);
    return e is TypeLoadException || e is MissingMethodException;
  }

  internal static bool Known(int id, out View v) { return views.TryGetValue(id, out v); }
  internal static void Add(int id, View v) { views[id] = v; }

  /// Сбой в одной надписи не должен оставить без перевода все остальные.
  internal static void Check(View v, float now) {
    if (v.Failed > 3) return;
    try { Look(v, now); } catch (Exception e) { v.Failed++; OctopusBridge.Fail(e); }
  }
  static void Look(View v, float now) {
    string cur = v.Text;
    if (string.IsNullOrEmpty(cur)) { v.Src = v.Shown = null; v.Growing = false; return; }
    if (cur != v.Shown || v.Src == null) {
      string src = cur;
      // Игра дописала букву к тому, что видит в надписи, то есть к нашему переводу
      if (v.Src != null && v.Shown != v.Src && v.Shown.Length > 0 && cur.Length > v.Shown.Length && cur.Length <= v.Shown.Length + 3 && cur.StartsWith(v.Shown, StringComparison.Ordinal))
        src = v.Src + cur.Substring(v.Shown.Length);
      v.Growing = v.Src != null && src.Length > v.Src.Length && src.StartsWith(v.Src, StringComparison.Ordinal);
      v.Src = src; v.Shown = cur; v.Since = now; v.Told = false; v.Rev = -1;
      Seen++;
    }
    bool still = now - v.Since >= Quiet;
    if (v.Rev != Words.Rev) {
      v.Rev = Words.Rev;
      if (!Words.Letters(v.Src)) return;
      string t = Words.Find(v.Src);
      if (t != null) { Put(v, t); return; }
      t = v.Growing && !still ? Words.Part(v.Src) : null;
      if (t != null) { Put(v, t); return; }
    }
    // Реплика, которая ещё печатается, целой не будет: ждём, пока она замрёт
    if (still && !v.Told) {
      v.Told = true;
      if (Words.Find(v.Src) == null) Words.Miss(v.Src);
    }
  }
  static void Put(View v, string t) {
    if (t == v.Shown) return;
    if (!v.Dressed || t.Length > v.Src.Length) {
      v.Dressed = true;
      // Без нужного шрифта перевод всё равно лучше, чем ничего
      try { v.Dress(t.Length > v.Src.Length * 1.1f); } catch (Exception e) { OctopusBridge.Fail(e); }
    }
    v.Text = t;
    v.Shown = v.Text;
    Translated++;
  }
}

static class Ugui {
  static UnityEngine.Object[] canvases = new UnityEngine.Object[0];
  static bool tmp = true;
  internal static void Each(bool scan, float now) {
    if (scan) canvases = UnityEngine.Object.FindObjectsOfType(typeof(Canvas));
    foreach (Canvas c in canvases) {
      if (c == null) continue;
      var list = UnityEngine.UI.GraphicRegistry.GetGraphicsForCanvas(c);
      for (int i = 0; i < list.Count; i++) {
        var g = list[i];
        if (g == null) continue;
        View v;
        var t = g as UnityEngine.UI.Text;
        if (t != null) {
          if (!Screen.Known(t.GetInstanceID(), out v)) Screen.Add(t.GetInstanceID(), v = new Label(t));
          Screen.Check(v, now);
        } else if (tmp) try { Tmp.One(g, now); } catch (FileNotFoundException) { tmp = false; } catch (TypeLoadException) { tmp = false; }
      }
    }
  }
  sealed class Label : View {
    readonly UnityEngine.UI.Text t;
    internal Label(UnityEngine.UI.Text t) { this.t = t; }
    internal override string Text { get { return t.text; } set { t.text = value; } }
    internal override void Dress(bool longer) {
      var f = Fonts.Plain(t.font);
      if (f != null) t.font = f;
      if (longer && !t.resizeTextForBestFit && t.fontSize > 0) {
        t.resizeTextMaxSize = t.fontSize;
        t.resizeTextMinSize = Math.Max(1, t.fontSize * 6 / 10);
        t.resizeTextForBestFit = true;
      }
    }
  }
}

static class Tmp {
  internal static void Each(float now) {
    foreach (UnityEngine.Object o in UnityEngine.Object.FindObjectsOfType(typeof(TMPro.TMP_Text))) One(o, now);
  }
  internal static void One(UnityEngine.Object o, float now) {
    var t = o as TMPro.TMP_Text;
    if (t == null) return;
    View v;
    if (!Screen.Known(t.GetInstanceID(), out v)) Screen.Add(t.GetInstanceID(), v = new Label(t));
    Screen.Check(v, now);
  }
  sealed class Label : View {
    readonly TMPro.TMP_Text t;
    internal Label(TMPro.TMP_Text t) { this.t = t; }
    internal override string Text { get { return t.text; } set { t.text = value; } }
    internal override void Dress(bool longer) {
      try { TmpFonts.Dress(t); } catch (Exception e) { OctopusBridge.Fail(e); }
      if (longer && !t.enableAutoSizing && t.fontSize > 0) {
        float size = t.fontSize;
        t.fontSizeMax = size;
        t.fontSizeMin = size * 0.6f;
        t.enableAutoSizing = true;
      }
    }
  }
}

static class Mesh {
  internal static void Each(float now) {
    foreach (UnityEngine.Object o in UnityEngine.Object.FindObjectsOfType(typeof(TextMesh))) {
      var t = (TextMesh)o;
      View v;
      if (!Screen.Known(t.GetInstanceID(), out v)) Screen.Add(t.GetInstanceID(), v = new Label(t));
      Screen.Check(v, now);
    }
  }
  sealed class Label : View {
    readonly TextMesh t;
    internal Label(TextMesh t) { this.t = t; }
    internal override string Text { get { return t.text; } set { t.text = value; } }
    // Свой шрифт здесь требует и своего материала, поэтому оставляем шрифт автора
    internal override void Dress(bool longer) { }
  }
}

// ── Шрифты ──

static class Fonts {
  static Font own;
  internal static readonly string[] Files = { "arial.ttf", "segoeui.ttf", "tahoma.ttf" };
  internal static string Mode { get { return Words.Conf("font"); } }
  /// Замена шрифту автора или null, если он подходит.
  internal static Font Plain(Font f) {
    string need = Words.Conf("letters");
    if (Mode == "off" || need.Length == 0 && Mode != "always") return null;
    if (Mode != "always" && f != null) {
      bool all = true;
      foreach (char c in need) all &= f.HasCharacter(c);
      if (all) return null;
    }
    if (own == null) own = Font.CreateDynamicFontFromOSFont("Arial", 32);
    return own;
  }
}

static class TmpFonts {
  static TMPro.TMP_FontAsset own;
  static bool tried;
  static readonly Dictionary<int, bool> done = new Dictionary<int, bool>();
  internal static void Dress(TMPro.TMP_Text t) {
    string need = Words.Conf("letters");
    var f = t.font;
    if (Fonts.Mode == "off" || f == null || need.Length == 0 && Fonts.Mode != "always") return;
    if (Fonts.Mode == "always") { if (Own(need) != null && f != own) t.font = own; return; }
    if (f == own || done.ContainsKey(f.GetInstanceID())) return;
    done[f.GetInstanceID()] = true;
    if (f.HasCharacters(need) || Own(need) == null) return;
    // Буквы автора остаются, наш шрифт рисует только те, которых не хватает
    if (f.fallbackFontAssetTable == null) f.fallbackFontAssetTable = new List<TMPro.TMP_FontAsset>();
    f.fallbackFontAssetTable.Add(own);
  }
  static TMPro.TMP_FontAsset Own(string need) {
    if (tried) return own;
    tried = true;
    string dir = Path.Combine(Environment.GetEnvironmentVariable("WINDIR") ?? "C:\\Windows", "Fonts");
    foreach (var n in Fonts.Files) {
      string p = Path.Combine(dir, n);
      if (!File.Exists(p)) continue;
      // Из файла, а не по имени: шрифт из системы старые версии TextMesh Pro не читают
      own = TMPro.TMP_FontAsset.CreateFontAsset(new Font(p));
      if (own != null) { UnityEngine.Object.DontDestroyOnLoad(own); return own; }
    }
    return null;
  }
}

// ── Связь с программой ──

static class Link {
  internal static bool On;
  static bool waiting;
  static float next, heavy;
  static int rev;
  static string want = "", last = "";
  static string At(string n) { return Path.Combine(OctopusBridge.Dir, n); }

  internal static void Step(float now) {
    if (now < next && now > next - 5) return;
    next = now + 0.2f;
    if (waiting) {
      // Программа убирает вопрос, когда ответ уже лежит рядом
      if (File.Exists(At("ask.json"))) return;
      // Сначала прочитать: если файл занят, ответ не потеряется
      var lines = File.Exists(At("answer.txt")) ? Words.Lines("answer.txt") : new List<string[]>();
      waiting = false;
      Answer(lines);
    }
    var b = new StringBuilder("{\"rev\":").Append(rev);
    var missed = Words.Waiting();
    if (missed.Count > 0) {
      b.Append(",\"missed\":[");
      for (int i = 0; i < missed.Count; i++) { if (i > 0) b.Append(','); Json(b, missed[i]); }
      b.Append(']');
    }
    string fresh = last;
    if (want.Length > 0 && (now >= heavy || now < heavy - 5)) {
      // Обход всех значений недешёвый, чаще раза в секунду он тормозил бы игру
      heavy = now + 1f;
      string s = Cheats.State(want);
      if (s != last) { b.Append(",\"state\":").Append(s); fresh = s; }
    }
    b.Append('}');
    File.WriteAllText(At("ask.json.tmp"), b.ToString(), new UTF8Encoding(false));
    File.Move(At("ask.json.tmp"), At("ask.json"));
    waiting = true;
    last = fresh;
    Words.Sent(missed.Count);
  }

  static void Answer(List<string[]> lines) {
    foreach (var a in lines) {
      if (a[0] == "R" && a.Length > 1) int.TryParse(a[1], out rev);
      else if (a[0] == "W") { string w = a.Length > 1 ? a[1] : ""; if (w != want) { want = w; last = ""; heavy = 0; } }
      else if (a[0] == "T" && a.Length > 2) Words.Learn(a[1], a[2]);
      else if (a[0] == "C" && a.Length > 1) {
        var c = new Dictionary<string, string>();
        for (int i = 2; i < a.Length; i++) { int k = a[i].IndexOf('='); if (k > 0) c[a[i].Substring(0, k)] = a[i].Substring(k + 1); }
        try { Cheats.Run(a[1], c); } catch (Exception e) { OctopusBridge.Fail(e); }
      }
    }
  }

  internal static void Json(StringBuilder b, string s) {
    b.Append('"');
    foreach (char c in s) {
      if (c == '"' || c == '\\') b.Append('\\').Append(c);
      else if (c < ' ' || char.IsSurrogate(c)) b.Append("\\u").Append(((int)c).ToString("x4"));
      else b.Append(c);
    }
    b.Append('"');
  }
}

// ── Читы ──

static class Cheats {
  sealed class Slot {
    internal object Owner, Key; internal FieldInfo Field; internal Type Type; internal string Name; internal bool Player;
    // Без поля это место в списке или запись словаря
    internal object Get() {
      if (Field != null) return Field.GetValue(Owner);
      var d = Owner as System.Collections.IDictionary;
      return d != null ? d[Key] : ((System.Collections.IList)Owner)[(int)Key];
    }
    internal void Set(string v) {
      // Первая буква это тип значения: b, n или s. Тип поля важнее
      string x = v.Length > 0 ? v.Substring(1) : "";
      Type t = Type;
      object r;
      if (t == typeof(string)) r = x;
      else if (t == typeof(bool)) r = x == "1" || x == "true";
      else if (t == typeof(long) || t == typeof(ulong) || t == typeof(decimal)) r = Convert.ChangeType(decimal.Parse(x, NumberStyles.Float, CultureInfo.InvariantCulture), t, CultureInfo.InvariantCulture);
      else r = Convert.ChangeType(double.Parse(x, NumberStyles.Float, CultureInfo.InvariantCulture), t, CultureInfo.InvariantCulture);
      var d = Owner as System.Collections.IDictionary;
      if (Field != null) Field.SetValue(Owner, r);
      else if (d != null) d[Key] = r;
      else ((System.Collections.IList)Owner)[(int)Key] = r;
    }
  }
  sealed class Same : IEqualityComparer<object> {
    bool IEqualityComparer<object>.Equals(object a, object b) { return ReferenceEquals(a, b); }
    int IEqualityComparer<object>.GetHashCode(object o) { return System.Runtime.CompilerServices.RuntimeHelpers.GetHashCode(o); }
  }
  static readonly Dictionary<string, Slot> slots = new Dictionary<string, Slot>();
  static readonly Dictionary<string, KeyValuePair<Slot, string>> frozen = new Dictionary<string, KeyValuePair<Slot, string>>();
  static float speed = 1, own = 1, set = -1;
  static bool paused;
  const int Max = 6000, Many = 200;

  internal static void Step() {
    if (speed != 1 || paused || set >= 0) {
      float now = Time.timeScale;
      // Игра поменяла скорость сама, например открыла меню: помним её значение
      if (now != set) own = now;
      float to = paused ? 0 : own * speed;
      if (speed == 1 && !paused) { set = -1; to = own; } else set = to;
      if (now != to) Time.timeScale = to;
    }
    if (frozen.Count == 0) return;
    foreach (var f in frozen.Values) try { f.Key.Set(f.Value); } catch { }
  }

  internal static void Run(string op, Dictionary<string, string> c) {
    string id = c.ContainsKey("id") ? c["id"].Substring(1) : "", v = c.ContainsKey("value") ? c["value"] : "";
    Slot s;
    if (op == "speed") { Keep(); speed = Math.Max(0.1f, Math.Min(20, float.Parse(v.Substring(1), CultureInfo.InvariantCulture))); }
    else if (op == "pause") { Keep(); paused = v == "b1"; }
    else if (op == "restart") SceneManager.LoadScene(SceneManager.GetActiveScene().name);
    else if (op == "goto") SceneManager.LoadScene(id);
    else if (op == "set" && slots.TryGetValue(id, out s)) {
      s.Set(v);
      if (frozen.ContainsKey(id)) frozen[id] = new KeyValuePair<Slot, string>(s, v);
    } else if (op == "freeze") {
      if (c.ContainsKey("on") && c["on"] == "b1" && slots.TryGetValue(id, out s)) frozen[id] = new KeyValuePair<Slot, string>(s, v);
      else frozen.Remove(id);
    }
  }
  static void Keep() { if (set < 0) { own = Time.timeScale; set = own; } }

  internal static string State(string want) {
    var b = new StringBuilder("{\"ready\":true");
    if (want == "main") {
      b.Append(",\"main\":{\"speed\":").Append(speed.ToString("R", CultureInfo.InvariantCulture)).Append(",\"paused\":").Append(paused ? "true" : "false").Append(",\"scene\":");
      Link.Json(b, SceneManager.GetActiveScene().name ?? "");
      b.Append(",\"info\":[").Append(Screen.Seen).Append(',').Append(Screen.Translated).Append(',').Append(Words.Count).Append("],\"error\":");
      Link.Json(b, OctopusBridge.Error);
      b.Append('}');
    } else if (want == "rooms") {
      b.Append(",\"rooms\":[");
      for (int i = 0; i < SceneManager.sceneCountInBuildSettings; i++) {
        if (i > 0) b.Append(',');
        Link.Json(b, Path.GetFileNameWithoutExtension(SceneUtility.GetScenePathByBuildIndex(i)));
      }
      b.Append(']');
    } else if (want == "vars" || want == "flags") {
      Collect();
      b.Append(",\"").Append(want).Append("\":[");
      bool first = true;
      foreach (var x in slots) {
        bool flag = x.Value.Type == typeof(bool);
        if (flag != (want == "flags")) continue;
        object v;
        try { v = x.Value.Get(); } catch { continue; }
        string t = Value(v);
        if (t == null) continue;
        if (!first) b.Append(',');
        first = false;
        b.Append("{\"id\":"); Link.Json(b, x.Key);
        b.Append(",\"name\":"); Link.Json(b, x.Value.Name);
        b.Append(",\"value\":").Append(t).Append(",\"frozen\":").Append(frozen.ContainsKey(x.Key) ? "true" : "false").Append(x.Value.Player ? ",\"player\":true}" : ",\"player\":false}");
      }
      b.Append(cut ? "],\"cut\":true" : "]");
    }
    return b.Append('}').ToString();
  }
  static string Value(object v) {
    if (v is bool) return (bool)v ? "true" : "false";
    if (v is string) { var s = (string)v; if (s.Length > 200) return null; var b = new StringBuilder(); Link.Json(b, s); return b.ToString(); }
    if (v is float) { var f = (float)v; return float.IsNaN(f) || float.IsInfinity(f) ? null : f.ToString("R", CultureInfo.InvariantCulture); }
    if (v is double) { var f = (double)v; return double.IsNaN(f) || double.IsInfinity(f) ? null : f.ToString("R", CultureInfo.InvariantCulture); }
    return v == null ? null : Convert.ToString(v, CultureInfo.InvariantCulture);
  }

  // Библиотеки самой Unity и её дополнений: значений игры в них нет
  static bool Mine(Assembly a) {
    string n = a.GetName().Name;
    if (n.StartsWith("Assembly-CSharp", StringComparison.Ordinal)) return true;
    foreach (var p in new[] { "Unity", "System", "mscorlib", "Mono", "netstandard", "Microsoft", "Newtonsoft", "OctopusBridge", "DOTween", "Steamworks", "com.", "Facepunch", "Rewired", "Cinemachine", "TMPro", "Sirenix", "spine", "UniTask", "nunit", "I18N" })
      if (n.StartsWith(p, StringComparison.OrdinalIgnoreCase)) return false;
    return true;
  }
  static bool Simple(Type t) { return t == typeof(string) || t.IsPrimitive && t != typeof(IntPtr) && t != typeof(UIntPtr) && t != typeof(char) || t == typeof(decimal); }
  static string Name(FieldInfo f) {
    // Свойство вида `Gold { get; set; }` хранится под именем `<Gold>k__BackingField`
    string n = f.Name;
    int i = n.IndexOf('>');
    return n.Length > 0 && n[0] == '<' && i > 1 ? n.Substring(1, i - 1) : n;
  }

  static readonly Dictionary<Assembly, bool> known = new Dictionary<Assembly, bool>();
  static readonly Dictionary<Type, FieldInfo[]> fieldsOf = new Dictionary<Type, FieldInfo[]>();
  static readonly List<KeyValuePair<Type, FieldInfo[]>> statics = new List<KeyValuePair<Type, FieldInfo[]>>();
  static readonly Dictionary<int, string> numbers = new Dictionary<int, string>();
  static readonly Dictionary<string, int> last = new Dictionary<string, int>();
  static Dictionary<int, bool> players = new Dictionary<int, bool>();
  static Dictionary<object, bool> seen;
  static bool cut, player;
  static float scanned = -100;

  static bool Ours(Type t) {
    bool mine;
    if (known.TryGetValue(t.Assembly, out mine)) return mine;
    if (mine = known[t.Assembly] = Mine(t.Assembly)) {
      Type[] types;
      try { types = t.Assembly.GetTypes(); } catch (ReflectionTypeLoadException e) { types = e.Types; } catch { types = new Type[0]; }
      foreach (var x in types) {
        if (x == null || x.ContainsGenericParameters || x.IsEnum || x.Name[0] == '<') continue;
        var f = Useful(x, BindingFlags.Static);
        if (f.Length > 0) statics.Add(new KeyValuePair<Type, FieldInfo[]>(x, f));
      }
    }
    return mine;
  }
  static FieldInfo[] Useful(Type t, BindingFlags kind) {
    var r = new List<FieldInfo>();
    foreach (var f in t.GetFields(kind | BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.DeclaredOnly)) {
      Type x = null;
      // Поле может ссылаться на библиотеку, которой в игре нет
      try { x = f.FieldType; } catch { continue; }
      if (!f.IsLiteral && !x.IsPointer && (Simple(x) ? !f.IsInitOnly : x.IsClass || x.IsInterface)) r.Add(f);
    }
    return r.ToArray();
  }
  /// Поля объекта вместе с унаследованными. Разбор типа медленный, поэтому делаем его один раз.
  static FieldInfo[] Of(Type t) {
    FieldInfo[] r;
    if (fieldsOf.TryGetValue(t, out r)) return r;
    var all = new List<FieldInfo>();
    for (var b = t; b != null && b != typeof(object) && Ours(b); b = b.BaseType) all.AddRange(Useful(b, BindingFlags.Instance));
    return fieldsOf[t] = all.ToArray();
  }

  /// Чьи значения человек ищет чаще всего: на них указывают поля вида `player` и `playerStats`.
  static void Point(FieldInfo f, object o) {
    if (Simple(f.FieldType) || f.Name.IndexOf("player", StringComparison.OrdinalIgnoreCase) < 0) return;
    object v;
    try { v = f.GetValue(o); } catch { return; }
    var list = v as System.Collections.IList;
    if (list == null) Mark(v);
    else for (int i = 0; i < list.Count && i < 16; i++) Mark(list[i]);
  }
  static void Mark(object v) {
    var g = v as GameObject;
    var c = v as Component;
    if (c != null) g = c.gameObject;
    if (g != null) players[g.GetInstanceID()] = true;
  }
  static bool Hero(Component c) {
    var g = c.gameObject;
    return g != null && players.ContainsKey(g.GetInstanceID()) || c.tag == "Player";
  }

  static void Collect() {
    float now = Time.unscaledTime;
    if (now >= scanned && now < scanned + 3) return;
    scanned = now;
    slots.Clear();
    players.Clear();
    cut = false;
    seen = new Dictionary<object, bool>(new Same());
    foreach (var a in AppDomain.CurrentDomain.GetAssemblies()) if (!known.ContainsKey(a) && !Mine(a)) known[a] = false;
    var all = new List<MonoBehaviour>();
    var count = new Dictionary<Type, int>();
    foreach (UnityEngine.Object o in UnityEngine.Object.FindObjectsOfType(typeof(MonoBehaviour))) {
      var m = o as MonoBehaviour;
      if (m == null || !Ours(m.GetType())) continue;
      all.Add(m);
      int n;
      count.TryGetValue(m.GetType(), out n);
      count[m.GetType()] = n + 1;
      foreach (var f in Of(m.GetType())) Point(f, m);
    }
    foreach (var t in statics) foreach (var f in t.Value) Point(f, null);
    // Персонажей одного класса бывают сотни: сначала игрок, потом то, что в игре одно, потом остальные
    var rest = new List<MonoBehaviour>();
    var single = new List<MonoBehaviour>();
    player = true;
    foreach (var m in all) if (Hero(m)) One(m); else (count[m.GetType()] == 1 ? single : rest).Add(m);
    player = false;
    foreach (var m in single) One(m);
    foreach (var t in statics) Fields(t.Value, null, t.Key.Name, t.Key.Name, 0);
    foreach (var m in rest) One(m);
    foreach (var x in lists) Add(x.Key, x.Value);
    lists.Clear();
    seen = null;
  }
  static void One(MonoBehaviour m) {
    string type = m.GetType().Name, id;
    // Номер закреплён за объектом: иначе после чьей-то смерти правка попала бы в другого
    if (!numbers.TryGetValue(m.GetInstanceID(), out id)) {
      int n;
      last.TryGetValue(type, out n);
      last[type] = ++n;
      numbers[m.GetInstanceID()] = id = n == 1 ? type : type + "#" + n;
    }
    Fields(Of(m.GetType()), m, id, m.name == type ? type : m.name + " · " + type, 0);
  }

  static void Fields(FieldInfo[] list, object o, string id, string name, int deep) {
    if (o != null) { if (seen.ContainsKey(o)) return; seen[o] = true; }
    foreach (var f in list) {
      string at = "." + Name(f);
      if (Simple(f.FieldType)) { Put(id + at, name + at, new Slot { Owner = o, Field = f, Type = f.FieldType, Player = player }); continue; }
      if (deep > 2) continue;
      object v;
      try { v = f.GetValue(o); } catch { continue; }
      Inside(v, id + at, name + at, deep + 1);
    }
  }
  static void Inside(object v, string id, string name, int deep) {
    // Объекты сцены обойдём и так, а данные автора бывают только по ссылке
    if (v == null || v is MonoBehaviour || v is Delegate) return;
    Type t = v.GetType();
    var list = v as System.Collections.IList;
    var dict = v as System.Collections.IDictionary;
    if (list != null) {
      Type x = t.IsArray ? t.GetElementType() : t.IsGenericType ? t.GetGenericArguments()[0] : null;
      if (x == null || t.IsArray && t.GetArrayRank() > 1 || !Simple(x) && !x.IsClass) return;
      for (int i = 0; i < list.Count && i < Many; i++) {
        string at = "[" + i + "]";
        if (Simple(x)) Put(id + at, name + at, new Slot { Owner = v, Key = i, Type = x, Player = player });
        else if (deep < 3) Inside(list[i], id + at, name + at, deep + 1);
      }
    } else if (dict != null) {
      Type x = t.IsGenericType && t.GetGenericArguments().Length == 2 ? t.GetGenericArguments()[1] : null;
      if (x == null || !Simple(x) && !x.IsClass) return;
      int n = 0;
      foreach (System.Collections.DictionaryEntry e in dict) {
        if (n++ >= Many) break;
        if (!Simple(e.Key.GetType()) && !e.Key.GetType().IsEnum) return;
        string at = "[" + Convert.ToString(e.Key, CultureInfo.InvariantCulture) + "]";
        if (Simple(x)) Put(id + at, name + at, new Slot { Owner = v, Key = e.Key, Type = x, Player = player });
        else if (deep < 3) Inside(e.Value, id + at, name + at, deep + 1);
      }
    } else if (Ours(t)) Fields(Of(t), v, id, name, deep);
  }
  // Таблицы автора бывают на тысячи строк: они идут в конец и не вытесняют обычные значения
  static readonly List<KeyValuePair<string, Slot>> lists = new List<KeyValuePair<string, Slot>>();
  static void Put(string id, string name, Slot s) {
    s.Name = name;
    if (player || id.IndexOf('[') < 0) Add(id, s);
    else if (lists.Count < Max) lists.Add(new KeyValuePair<string, Slot>(id, s));
    else cut = true;
  }
  static void Add(string id, Slot s) {
    if (slots.Count >= Max) { cut = true; return; }
    string free = id;
    for (int i = 2; slots.ContainsKey(free); i++) free = id + " (" + i + ")";
    slots[free] = s;
  }
}
