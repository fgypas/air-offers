// Remember the language a visitor picks, so the home page sends them back to it.
document.querySelectorAll("[data-lang]").forEach(function (a) {
  a.addEventListener("click", function () {
    try { localStorage.setItem("lang", a.dataset.lang); } catch (e) {}
  });
});

// Offline copies and the installable app.
if ("serviceWorker" in navigator) {
  var firstVisit = !navigator.serviceWorker.controller;
  window.addEventListener("load", function () {
    navigator.serviceWorker.register("/sw.js").catch(function () {});
  });
  // The first page was loaded before the worker ran: have it save that page and the home page.
  if (firstVisit) {
    navigator.serviceWorker.addEventListener("controllerchange", function () {
      if (!firstVisit) return;
      firstVisit = false;
      var home = "/" + document.documentElement.lang + "/index.html";
      // The finder's fares were loaded before the worker ran too.
      var data = performance.getEntriesByType("resource").map(function (r) { return new URL(r.name); })
        .filter(function (u) { return u.origin === location.origin && u.pathname.indexOf("/data/") === 0; })
        .map(function (u) { return u.pathname; });
      [home, location.pathname].concat(data).filter(function (p, i, all) { return all.indexOf(p) === i; })
        .forEach(function (p) { fetch(p).catch(function () {}); });
    });
  }
}

// The "Install app" button appears only where the browser can install the site.
(function () {
  var button = document.getElementById("install");
  var prompt = null;
  if (!button) return;
  window.addEventListener("beforeinstallprompt", function (e) {
    e.preventDefault();
    prompt = e;
    button.hidden = false;
  });
  button.addEventListener("click", function () {
    if (!prompt) return;
    prompt.prompt();
    prompt = null;
    button.hidden = true;
  });
  window.addEventListener("appinstalled", function () { button.hidden = true; });
})();
