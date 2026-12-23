// OctopusBridge: игра открывается в окне, если человек так просил.
// Запрещаем только то, что игра делает сама при запуске: после первого нажатия
// полный экран снова работает, как задумал автор.
(function () {
  'use strict';
  try { if (!process.env.OCTOPUS_WINDOWED) return; } catch (e) { return; }
  var free = false, w = null;
  ['keydown', 'mousedown', 'touchstart'].forEach(function (n) { window.addEventListener(n, function () { free = true; }, true); });
  function hold(o, names) {
    names.forEach(function (n) {
      var was = o && o[n];
      if (typeof was !== 'function') return;
      o[n] = function () { return free ? was.apply(this, arguments) : window.Promise ? Promise.resolve() : undefined; };
    });
  }
  hold(window.Element && Element.prototype, ['requestFullscreen', 'requestFullScreen', 'webkitRequestFullscreen', 'webkitRequestFullScreen']);
  try { w = (window.nw || require('nw.gui')).Window.get(); } catch (e) { return; }
  hold(w, ['enterFullscreen', 'toggleFullscreen', 'enterKioskMode', 'toggleKioskMode']);
  try {
    if (w.isKioskMode) w.leaveKioskMode();
    if (w.isFullscreen) w.leaveFullscreen();
  } catch (e) { }
})();
