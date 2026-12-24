// Remember the language a visitor picks, so the home page sends them back to it.
document.querySelectorAll("[data-lang]").forEach(function (a) {
  a.addEventListener("click", function () {
    try { localStorage.setItem("lang", a.dataset.lang); } catch (e) {}
  });
});
