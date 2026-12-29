// Service worker: lets the installed app open without a connection.
// Pages and fare data always come from the network when there is one, so offers are never
// older than they need to be. Copies of the pages a visitor opened are kept for offline use,
// and are marked as saved copies when shown. Nothing from other sites (ads, booking) is touched.
"use strict";

var VERSION = "__VERSION__";
var STATIC = "static-" + VERSION;
var PAGES = "pages";
var MAX_PAGES = 40;
var LANGS = ["el", "de", "fr", "it", "en"];
var SLOW = 6000; // ms to wait for the network before showing a saved copy

self.addEventListener("install", function (e) {
  var files = ["/assets/style.css?v=" + VERSION, "/assets/site.js?v=" + VERSION, "/assets/finder.js?v=" + VERSION, "/favicon.svg"]
    .concat(LANGS.map(function (l) { return "/" + l + "/offline.html"; }));
  e.waitUntil(caches.open(STATIC).then(function (c) { return c.addAll(files); }).then(function () { return self.skipWaiting(); }));
});

self.addEventListener("activate", function (e) {
  e.waitUntil(caches.keys().then(function (keys) {
    return Promise.all(keys.filter(function (k) { return k.indexOf("static-") === 0 && k !== STATIC; })
      .map(function (k) { return caches.delete(k); }));
  }).then(function () { return self.clients.claim(); }));
});

// Save a copy, newest last, and drop the oldest pages.
function save(request, response) {
  return caches.open(PAGES).then(function (c) {
    return c.delete(request.url).then(function () { return c.put(request.url, response); })
      .then(function () { return c.keys(); })
      .then(function (keys) {
        var pages = keys.filter(function (k) { return new URL(k.url).pathname.indexOf("/data/") !== 0; });
        return Promise.all(pages.slice(0, Math.max(0, pages.length - MAX_PAGES)).map(function (k) { return c.delete(k); }));
      });
  });
}

// Mark a saved page, so it shows the "you're offline" line with the date of its offers.
function marked(response) {
  return response.text().then(function (html) {
    return new Response(html.replace("<html ", '<html data-offline '), { headers: { "Content-Type": "text/html; charset=utf-8" } });
  });
}

function offlinePage(url) {
  var lang = url.pathname.split("/")[1];
  return caches.match("/" + (LANGS.indexOf(lang) >= 0 ? lang : "en") + "/offline.html");
}

function fromNetwork(e, isPage) {
  var url = new URL(e.request.url);
  // Filters in the finder's address do not change the page itself.
  var saved = caches.open(PAGES).then(function (c) { return c.match(e.request.url, { ignoreSearch: true }); });
  var network = fetch(e.request).then(function (r) {
    if (r.ok && r.type === "basic" && !r.redirected) e.waitUntil(save({ url: url.origin + url.pathname }, r.clone()).catch(function () {}));
    return r;
  });
  return saved.then(function (copy) {
    var fallback = function () { return isPage ? marked(copy) : copy; };
    if (!copy) return network.catch(function (err) { if (isPage) return offlinePage(url); throw err; });
    var slow = new Promise(function (done) { setTimeout(done, SLOW); }).then(fallback);
    return Promise.race([network.catch(fallback), slow]);
  });
}

self.addEventListener("fetch", function (e) {
  var url = new URL(e.request.url);
  if (e.request.method !== "GET" || url.origin !== self.location.origin) return;
  if (url.pathname.indexOf("/assets/") === 0) {
    // Versioned, so a saved copy is always right. A page saved before an update asks for an
    // older version: offline, give it the current one.
    e.respondWith(caches.match(e.request).then(function (hit) {
      return hit || fetch(e.request).catch(function (err) {
        return caches.match(e.request, { ignoreSearch: true }).then(function (r) { if (r) return r; throw err; });
      });
    }));
  } else if (url.pathname.indexOf("/data/") === 0) {
    e.respondWith(fromNetwork(e, false));
  } else if (/(\/|\.html)$/.test(url.pathname)) {
    e.respondWith(fromNetwork(e, true));
  }
});
