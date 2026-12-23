// OctopusBridge: подключает перевод к окнам игры на Electron. Файл создаёт программа.
(function () {
  var fs = require('fs'), path = require('path'), app = require('electron').app;
  var hook = path.join(__dirname, 'ob_octopus.js');
  app.on('web-contents-created', function (e, page) {
    page.on('dom-ready', function () {
      try {
        var p = page.executeJavaScript(fs.readFileSync(hook, 'utf8'));
        if (p && p.catch) p.catch(function () {});
      } catch (err) {}
    });
  });
  var main = __MAIN__;
  if (!main) return;
  // Сама игра лежит рядом в app.asar, её файлы не тронуты
  var real = path.join(path.dirname(__dirname), 'app.asar');
  if (app.setAppPath) app.setAppPath(real);
  __LOAD__
})();
