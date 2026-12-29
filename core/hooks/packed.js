// OctopusBridge: игра лежит в одном архиве, и её движок загрузится позже нас.
// Ждём, пока он соберётся показать первую сцену, и только тогда подключаемся.
(function () {
  if (window.__obWait) return;
  window.__obWait = 1;
  var t = setInterval(function () {
    if (typeof Scene_Boot !== 'function' || typeof SceneManager === 'undefined' || !(SceneManager._scene || SceneManager._nextScene)) return;
    clearInterval(t);
    go();
  }, 5);
  function go() {
__PLAY__
  }
})();
