// The deal finder: filters the fares embedded in the page.
(function () {
  "use strict";
  var data = JSON.parse(document.getElementById("finder-data").textContent);
  var s = data.strings;
  var count = document.getElementById("count");
  count.textContent = s.loading;
  // Fares are shared by all languages; names come in a file per language.
  Promise.all([
    fetch("../data/fares.json").then(function (r) { return r.json(); }),
    fetch("../data/places-" + data.lang + ".json").then(function (r) { return r.json(); })
  ]).then(function (loaded) {
    data.today = loaded[0].today;
    data.places = loaded[1];
    data.fares = loaded[0].fares.map(function (f) {
      return { o: f[0], d: f[1], a: f[2], dep: f[3], ret: f[4], p: f[5], u: f[6], off: f[7], s: f[8], url: f[9] };
    });
    start();
  }).catch(function () { count.textContent = s.no_results; });

  function start() {
  var form = document.getElementById("finder");
  var results = document.getElementById("results");
  var money = new Intl.NumberFormat(data.lang, { style: "currency", currency: "EUR", maximumFractionDigits: 0 });
  var day = new Intl.DateTimeFormat(data.lang, { day: "numeric", month: "short" });
  var monthName = new Intl.DateTimeFormat(data.lang, { month: "long", year: "numeric" });
  var MAX_SHOWN = 60;

  function el(tag, cls, text) {
    var e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  }
  function date(iso) { return new Date(iso + "T12:00:00"); }
  function name(code) { return (data.places[code] || { n: code }).n; }
  function stops(n) {
    return n === 0 ? s.direct : n === 1 ? s.stop_one : s.stops_many.replace("{n}", n);
  }

  // Months that have fares, in the visitor's language.
  var months = {};
  data.fares.forEach(function (f) { months[f.dep.slice(0, 7)] = true; });
  Object.keys(months).sort().forEach(function (m) {
    var o = el("option", null, monthName.format(date(m + "-15")));
    o.value = m;
    form.month.appendChild(o);
  });

  // Start the price slider at the most expensive fare.
  var top = data.fares.reduce(function (m, f) { return Math.max(m, f.p); }, 0);
  form.max.max = String(Math.ceil(top / 50) * 50);
  form.max.value = form.max.max;

  // Restore filters from the address, so a search can be shared.
  var params = new URLSearchParams(location.search);
  ["from", "to", "max", "month", "sort"].forEach(function (k) {
    if (params.has(k)) form[k].value = params.get(k);
  });
  if (params.get("direct") === "1") form.direct.checked = true;

  function matches(f, v) {
    if (v.from && f.o !== v.from) return false;
    if (v.to) {
      if (v.to.indexOf("g:") === 0) {
        if ((data.places[f.d] || {}).g !== v.to.slice(2)) return false;
      } else if (f.d !== v.to) return false;
    }
    if (f.p > v.max) return false;
    if (v.month && f.dep.slice(0, 7) !== v.month) return false;
    if (v.direct && f.s !== 0) return false;
    return true;
  }

  var sorters = {
    price: function (a, b) { return a.p - b.p || b.off - a.off; },
    discount: function (a, b) { return b.off - a.off || a.p - b.p; },
    date: function (a, b) { return a.dep < b.dep ? -1 : a.dep > b.dep ? 1 : a.p - b.p; }
  };

  var range = new Intl.DateTimeFormat(data.lang, { day: "numeric", month: "short", year: "numeric" });
  function when(f) {
    var a = date(f.dep), b = date(f.ret);
    return range.formatRange ? range.formatRange(a, b) : day.format(a) + " – " + range.format(b);
  }

  function card(f) {
    var group = (data.places[f.d] || {}).g || "europe";
    var c = el("article", "card fare g-" + group);
    var route = el("a", "route", name(f.o) + " → " + name(f.d));
    route.href = "flights/" + f.o.toLowerCase() + "-" + f.d.toLowerCase() + ".html";
    c.appendChild(route);
    var row = el("div", "price-row");
    row.appendChild(el("span", "price", money.format(f.p)));
    if (f.off >= 5) {
      var was = el("s", "was", money.format(f.u));
      was.title = s.usually.replace("{p}", money.format(f.u));
      row.appendChild(was);
    }
    if (f.off >= 10) row.appendChild(el("span", "badge", "−" + f.off + "%"));
    c.appendChild(row);
    c.appendChild(el("div", "when", when(f)));
    var tags = el("div", "tags");
    tags.appendChild(el("span", "", stops(f.s)));
    tags.appendChild(el("span", "", f.a));
    c.appendChild(tags);
    if (f.url) {
      var a = el("a", "button block", s.book);
      a.href = f.url; a.rel = "nofollow sponsored noopener"; a.target = "_blank";
      c.appendChild(a);
    } else {
      c.appendChild(el("div", "muted small", s.not_bookable));
    }
    return c;
  }

  function update() {
    var v = {
      from: form.from.value, to: form.to.value, max: Number(form.max.value),
      month: form.month.value, direct: form.direct.checked, sort: form.sort.value
    };
    form.maxOut.value = money.format(v.max);
    var found = data.fares.filter(function (f) { return matches(f, v); }).sort(sorters[v.sort] || sorters.price);
    results.replaceChildren.apply(results, found.slice(0, MAX_SHOWN).map(card));
    count.textContent = found.length ? s.results.replace("{n}", found.length) : s.no_results;

    var q = new URLSearchParams();
    ["from", "to", "month"].forEach(function (k) { if (v[k]) q.set(k, v[k]); });
    if (v.max < Number(form.max.max)) q.set("max", v.max);
    if (v.sort !== "price") q.set("sort", v.sort);
    if (v.direct) q.set("direct", "1");
    history.replaceState(null, "", q.toString() ? "?" + q : location.pathname);
  }

  form.addEventListener("input", update);
  form.addEventListener("change", update);
  update();
  }
})();
