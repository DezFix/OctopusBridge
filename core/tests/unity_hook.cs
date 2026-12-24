// Проверка плагина Unity без Unity: заглушки ведут себя как движок, программу играет сам тест.
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using UnityEngine;
using UnityEngine.UI;
using TMPro;

public class Bag { public int gold = 5; public Bag loop; }
public static class GameData { public static long score = 7; public const int Fixed = 1; public static readonly int Never = 2; }
public class Foe : MonoBehaviour { public float life = 3; public float food = 4; }
public class Boss : MonoBehaviour { public Foe[] playerParty; public int[] keys = { 7, 8 }; public List<Bag> bags = new List<Bag> { new Bag { gold = 11 } }; public Dictionary<string, int> stock = new Dictionary<string, int> { { "wood", 3 } }; public int[] big = new int[150]; }
public class Hero : MonoBehaviour { public Bag bag = new Bag(); public float hp = 1.5f; bool alive = true; public string nick = "\"x\""; public int Level { get; set; } public bool Alive { get { return alive; } } }

public class BadText : Text { public override string text { get { return base.text; } set { if (base.text != null) throw new InvalidOperationException(); base.text = value; } } }

static class Check {
  static string live; static OctopusHost host; static int failed;
  static void Is(object a, object b, string what) {
    if (Equals(a, b)) return;
    failed++; Console.WriteLine(what + ": " + a + " != " + b);
  }
  static void Frame(float sec) { Time.unscaledTime += sec; host.Step(); }
  static string Ask() {
    string p = Path.Combine(live, "ask.json");
    for (int i = 0; i < 20 && !File.Exists(p); i++) Frame(0.25f);
    return File.ReadAllText(p);
  }
  static void Answer(string t) {
    File.WriteAllText(Path.Combine(live, "answer.txt"), t);
    File.Delete(Path.Combine(live, "ask.json"));
    Frame(0.25f);
  }
  static T Add<T>(T o) where T : UnityEngine.Object { UnityEngine.Object.All.Add(o); return o; }

  static int Main(string[] a) {
    Application.dataPath = Path.Combine(a[0], "Test_Data");
    live = Path.Combine(Path.Combine(a[0], "ob_translation"), "live");
    OctopusBridge.Begin();
    Is(UnityEngine.Object.All.Count, 0, "без словаря плагин молчит");
    Directory.CreateDirectory(live);
    File.WriteAllText(Path.Combine(live, "dict.txt"), "S\tletters\tЖя\nS\tfont\tauto\nT\tStart\tНачать\nT\tDay %1 of %2\tДень %1 из %2\nT\tHello there, my dear friend.\tПривет, мой <b>дорогой</b> друг.\nT\tTwo lines\tДве\\nстроки\n", new UTF8Encoding(false));
    File.WriteAllText(Path.Combine(live, "link.txt"), "1");
    Time.timeScale = 1;
    var canvas = Add(new Canvas());
    var hero = Add(new Hero { name = "Hero" }); hero.bag.loop = hero.bag;
    var text = new Text { text = "Start", fontSize = 20, font = new Font { Letters = "abc" } };
    var good = new Text { text = " Day 5 of 30\n", font = new Font { Letters = "abcЖя" } };
    var tmpFont = new TMP_FontAsset { Letters = "abc" };
    var say = new TextMeshProUGUI { text = "", font = tmpFont, fontSize = 10 };
    var odd = new Text { text = "Nobody knows \"this\" 12" };
    var sign = Add(new TextMesh { text = "Two\n lines" });
    GraphicRegistry.Map[canvas] = new List<Graphic> { new BadText { text = "Start" }, text, good, say, odd };
    var foes = new List<Foe>();
    for (int i = 0; i < 2990; i++) { var f = (Foe)new GameObject("Goblin").AddComponent(typeof(Foe)); foes.Add(f); }
    foes[2980].name = "Yuma";
    var boss = Add(new Boss { name = "Boss", playerParty = new[] { foes[2980] } });
    UnityEngine.Object.All.Reverse();
    OctopusBridge.Begin();
    host = (OctopusHost)UnityEngine.Object.All.Find(x => x is OctopusHost);
    Is(Application.runInBackground, true, "игра не засыпает, пока человек в окне программы");

    Frame(0.02f);
    Is(text.text, "Начать", "надпись");
    Is(text.font.name, "Arial", "в шрифте автора нет букв");
    Is(text.resizeTextForBestFit, true, "длинный перевод ужимается");
    Is(good.text, " День 5 из 30\n", "числа и пробелы по краям");
    Is(good.font.Letters, "abcЖя", "подходящий шрифт не трогаем");
    Is(sign.text, "Две\nстроки", "перенос строки в оригинале");
    text.text = "Start"; Frame(0.02f);
    Is(text.text, "Начать", "игра вернула оригинал");

    // Печать по букве: сначала игра ставит всё длиннее кусок, потом дописывает к видимому
    string full = "Hello there, my dear friend.";
    for (int i = 1; i <= full.Length; i++) {
      say.text = full.Substring(0, i); Frame(0.02f);
      Is(say.text.LastIndexOf('<') > say.text.LastIndexOf('>'), false, "тег не оборван");
      if (i == 14) Is(say.text.StartsWith("Привет"), true, "часть реплики");
    }
    Is(say.text, "Привет, мой <b>дорогой</b> друг.", "реплика целиком");
    Is(tmpFont.fallbackFontAssetTable.Count, 1, "недостающие буквы TextMesh Pro");
    say.text = ""; Frame(0.02f);
    foreach (char c in full) { say.text += c; Frame(0.02f); }
    Is(say.text, "Привет, мой <b>дорогой</b> друг.", "игра дописывала к нашему тексту");

    // Незнакомое уходит в программу, когда замрёт, и по одному разу
    Frame(0.5f);
    string ask = Ask();
    if (ask.IndexOf("missed") < 0) { Answer("R\t0\nW\t\n"); ask = Ask(); }
    Is(ask.Contains("[\"Nobody knows \\\"this\\\" %1\"]"), true, "вопрос " + ask);
    // Программа ещё держит файл ответа: он не должен потеряться
    string held = Path.Combine(live, "answer.txt");
    using (new FileStream(held, FileMode.Create, FileAccess.Write, FileShare.None)) { File.Delete(Path.Combine(live, "ask.json")); Frame(0.25f); }
    Answer("R\t1\nW\tvars\nT\tNobody knows \"this\" %1\tНикто не знает %1\n");
    Frame(0.02f);
    Is(odd.text, "Никто не знает 12", "перевод на ходу");

    // Значения. Врагов тысячи, и все одного класса: игрок должен быть первым и под своим именем
    Frame(1.1f); ask = Ask();
    if (ask.IndexOf("vars") < 0) { Answer("R\t1\nW\tvars\n"); Frame(1.1f); ask = Ask(); }
    foreach (var s in new[] { "{\"id\":\"Hero.bag.gold\",\"name\":\"Hero.bag.gold\",\"value\":5,\"frozen\":false,\"player\":false}", "\"GameData.score\",\"value\":7", "\"Hero.hp\",\"value\":1.5", "\"Hero.Level\"", "\"value\":\"\\\"x\\\"\"" })
      Is(ask.Contains(s), true, s + " в " + ask);
    Is(ask.IndexOf("[{\"id\":\"Foe.life") > 0 && ask.IndexOf("Yuma · Foe.life") < 100 && ask.Contains("\"value\":3,\"frozen\":false,\"player\":true}"), true, "игрок первый " + ask.Substring(0, 300));
    foreach (var s in new[] { "\"Boss.keys[1]\",\"value\":8", "\"Boss.bags[0].gold\",\"value\":11", "\"Boss.stock[wood]\",\"value\":3", "Goblin · Foe.life", "Foe#2989.food", "\"cut\":true" })
      Is(ask.Contains(s), true, s);
    string mine = "Foe.life";
    // Кто-то погиб, порядок другой: номер игрока прежний
    UnityEngine.Object.All.RemoveAll(x => x == foes[5] || x == foes[2989]); UnityEngine.Object.All.Reverse();
    Answer("R\t1\nW\tvars\n"); Frame(4f); Ask(); Answer("R\t1\nW\tvars\n"); Frame(4f); ask = Ask();
    Is(ask.Contains("\"id\":\"Foe.life\",\"name\":\"Yuma"), true, "номер закреплён");
    Is(ask.Contains("Fixed") || ask.Contains("Never") || ask.Contains("alive"), false, "лишнее в " + ask);
    Answer("R\t1\nW\tflags\nC\tset\tid=sHero.bag.gold\tvalue=n99\nC\tset\tid=sGameData.score\tvalue=n5000000000\nC\tfreeze\tid=sHero.hp\ton=b1\tvalue=n2.5\nC\tspeed\tvalue=n2\nC\tset\tid=s" + mine + "\tvalue=n50\nC\tset\tid=sBoss.keys[1]\tvalue=n9\nC\tset\tid=sBoss.stock[wood]\tvalue=n90\n");
    Is(foes[2980].life, 50f, "жизнь игрока"); Is(boss.keys[1], 9, "массив"); Is(boss.stock["wood"], 90, "словарь");
    Is(hero.bag.gold, 99, "число"); Is(GameData.score, 5000000000L, "большое число");
    hero.hp = 0; Frame(0.02f);
    Is(hero.hp, 2.5f, "заморозка"); Is(Time.timeScale, 2f, "скорость");
    Time.timeScale = 0; Frame(0.02f); Is(Time.timeScale, 0f, "пауза самой игры не ломается");
    Time.timeScale = 1; Frame(0.02f); Is(Time.timeScale, 2f, "скорость после паузы");
    Frame(1.1f); ask = Ask();
    if (ask.IndexOf("flags") < 0) { Answer("R\t1\nW\tflags\n"); Frame(1.1f); ask = Ask(); }
    Is(ask.Contains("\"Hero.alive\",\"value\":true"), true, "переключатель " + ask);
    Answer("R\t1\nW\trooms\nC\tset\tid=sHero.alive\tvalue=b0\nC\tpause\tvalue=b1\nC\tfreeze\tid=sHero.hp\ton=b0\tvalue=n0\nC\tgoto\tid=sTitle\n");
    Is(hero.Alive, false, "флаг"); Frame(0.02f); Is(Time.timeScale, 0f, "пауза");
    Is(UnityEngine.SceneManagement.SceneManager.Now, "Title", "переход");
    Frame(1.1f); ask = Ask();
    if (ask.IndexOf("rooms") < 0) { Answer("R\t1\nW\trooms\n"); Frame(1.1f); ask = Ask(); }
    Is(ask.Contains("[\"Title\",\"Town\"]"), true, "сцены " + ask);
    Answer("R\t1\nW\t\nC\tpause\tvalue=b0\nC\tspeed\tvalue=n1\n");
    Frame(0.02f); Is(Time.timeScale, 1f, "скорость автора вернулась");
    string err = Path.Combine(live, "error.txt");
    Is(File.ReadAllText(err).Split('\n')[0], "InvalidOperationException", "ошибка одной надписи записана");
    Console.WriteLine(failed == 0 ? "ok" : "failed: " + failed);
    return failed;
  }
}
