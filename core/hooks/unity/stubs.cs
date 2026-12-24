// Только подписи Unity, нужные плагину. С ними он собирается без самой Unity,
// а в игре вместо них работают настоящие библиотеки. Код этого файла в игру не попадает.
#if CORE
using System;
using System.Collections.Generic;
using System.Reflection;
[assembly: AssemblyVersion("0.0.0.0")]
namespace UnityEngine {
  public class Object {
    public static List<Object> All = new List<Object>();
    static int last;
    int id = ++last;
    public string name { get; set; }
    public int GetInstanceID() { return id; }
    public static void DontDestroyOnLoad(Object o) { }
    public static Object[] FindObjectsOfType(Type t) {
      var r = new List<Object>();
      foreach (var o in All) if (t.IsInstanceOfType(o)) r.Add(o);
      return r.ToArray();
    }
    public static bool operator ==(Object a, Object b) { return ReferenceEquals(a, b); }
    public static bool operator !=(Object a, Object b) { return !ReferenceEquals(a, b); }
    public override bool Equals(object o) { return ReferenceEquals(this, o); }
    public override int GetHashCode() { return id; }
  }
  public class GameObject : Object {
    public GameObject(string n) { name = n; }
    public Component AddComponent(Type t) { var c = (Component)Activator.CreateInstance(t); c.name = name; c.gameObject = this; All.Add(c); return c; }
  }
  public class Component : Object { public GameObject gameObject { get; set; } public string tag { get; set; } }
  public class Behaviour : Component { }
  public class MonoBehaviour : Behaviour { }
  public class ScriptableObject : Object { }
  public static class Application {
    public static string dataPath { get; set; }
    public static bool runInBackground { get; set; }
    public static string unityVersion { get { return "stub"; } }
  }
  public static class Time { public static float timeScale { get; set; } public static float unscaledTime { get; set; } }
}
namespace UnityEngine.SceneManagement {
  public struct Scene { public string n; public string name { get { return n; } } }
  public static class SceneManager {
    public static string Now = "Town";
    public static int sceneCountInBuildSettings { get { return 2; } }
    public static Scene GetActiveScene() { return new Scene { n = Now }; }
    public static void LoadScene(string s) { Now = s; }
  }
  public static class SceneUtility { public static string GetScenePathByBuildIndex(int i) { return i == 0 ? "Assets/Title.unity" : "Assets/Maps/Town.unity"; } }
}
#endif
#if FONT
[assembly: System.Reflection.AssemblyVersion("0.0.0.0")]
namespace UnityEngine {
  public class Font : Object {
    public string Letters = "";
    public Font() { }
    public Font(string path) { name = path; Letters = null; }
    public bool HasCharacter(char c) { return Letters == null || Letters.IndexOf(c) >= 0; }
    public static Font CreateDynamicFontFromOSFont(string n, int size) { return new Font { name = n, Letters = null }; }
  }
  public class TextMesh : Component { public string text { get; set; } public Font font { get; set; } }
}
#endif
#if CANVAS
[assembly: System.Reflection.AssemblyVersion("0.0.0.0")]
namespace UnityEngine { public class Canvas : Behaviour { } }
#endif
#if UI
using System.Collections.Generic;
[assembly: System.Reflection.AssemblyVersion("1.0.0.0")]
namespace UnityEngine.EventSystems { public abstract class UIBehaviour : MonoBehaviour { } }
namespace UnityEngine.UI {
  public abstract class Graphic : UnityEngine.EventSystems.UIBehaviour { }
  public abstract class MaskableGraphic : Graphic { }
  public class GraphicRegistry {
    public static Dictionary<Canvas, List<Graphic>> Map = new Dictionary<Canvas, List<Graphic>>();
    public static IList<Graphic> GetGraphicsForCanvas(Canvas c) { List<Graphic> l; return Map.TryGetValue(c, out l) ? l : new List<Graphic>(); }
  }
  public class Text : MaskableGraphic {
    public virtual string text { get; set; }
    public Font font { get; set; }
    public int fontSize { get; set; }
    public bool resizeTextForBestFit { get; set; }
    public int resizeTextMinSize { get; set; }
    public int resizeTextMaxSize { get; set; }
  }
}
#endif
#if TMP
using System.Collections.Generic;
using UnityEngine;
[assembly: System.Reflection.AssemblyVersion("0.0.0.0")]
namespace TMPro {
  public abstract class TMP_Asset : ScriptableObject { }
  public class TMP_FontAsset : TMP_Asset {
    public string Letters = "";
    public List<TMP_FontAsset> fallbackFontAssetTable { get; set; }
    public static TMP_FontAsset CreateFontAsset(Font f) { return new TMP_FontAsset { name = "made", Letters = null }; }
    public bool HasCharacters(string s) { if (Letters == null) return true; foreach (var c in s) if (Letters.IndexOf(c) < 0) return false; return true; }
  }
  public abstract class TMP_Text : UnityEngine.UI.MaskableGraphic {
    public virtual string text { get; set; }
    public TMP_FontAsset font { get; set; }
    public float fontSize { get; set; }
    public bool enableAutoSizing { get; set; }
    public float fontSizeMin { get; set; }
    public float fontSizeMax { get; set; }
  }
  public class TextMeshProUGUI : TMP_Text { }
}
#endif
