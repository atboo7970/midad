(function () {
  var input = document.getElementById("q");
  var box = document.getElementById("results");
  if (!input || !box) return;

  var prefix = input.dataset.prefix || "";
  var index = null;
  var loading = false;

  function base() {
    // assets/docs.js is one level under docs/, so the index sits next to it.
    var parts = location.pathname.split("/");
    parts.pop();
    return parts.join("/") + "/";
  }

  function load(cb) {
    if (index) return cb(index);
    if (loading) return;
    loading = true;
    fetch(base() + "search-index.json")
      .then(function (r) { return r.json(); })
      .then(function (data) { index = data; loading = false; cb(data); })
      .catch(function () { loading = false; });
  }

  function esc(s) {
    return s.replace(/[&<>"]/g, function (c) {
      return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c];
    });
  }

  function search(q) {
    var terms = q.toLowerCase().split(/\s+/).filter(Boolean);
    if (!terms.length) return [];
    var hits = [];
    for (var i = 0; i < index.length; i++) {
      var page = index[i];
      var title = page.title.toLowerCase();
      var text = page.text.toLowerCase();
      var score = 0;
      for (var t = 0; t < terms.length; t++) {
        var term = terms[t];
        if (title.indexOf(term) >= 0) score += 8;
        if (page.section.toLowerCase().indexOf(term) >= 0) score += 2;
        var at = text.indexOf(term);
        if (at >= 0) score += 2;
      }
      if (score > 0) hits.push({ score: score, page: page });
    }
    hits.sort(function (a, b) { return b.score - a.score; });
    return hits.slice(0, 12);
  }

  function show() {
    var q = input.value.trim();
    if (!q) { box.hidden = true; box.innerHTML = ""; return; }
    load(function (data) {
      var hits = search(q);
      var rows = hits.map(function (h) {
        var url = base() + h.page.url.replace(/^\.\//, "");
        return '<a href="' + esc(url) + '"><div>' + esc(h.page.title) +
          '</div><div class="where">' + esc(h.page.section) + "</div></a>";
      });
      box.innerHTML = '<div class="results-inner">' + (rows.length ? rows.join("") :
        '<div class="none">No page matches. Try "permissions", "route", or a diagnostic code like E0300.</div>') + "</div>";
      box.hidden = false;
    });
  }

  input.addEventListener("input", show);
  input.addEventListener("focus", show);
  input.addEventListener("keydown", function (e) {
    if (e.key === "Escape") { input.value = ""; show(); input.blur(); }
  });
  document.addEventListener("click", function (e) {
    if (!box.contains(e.target) && e.target !== input) box.hidden = true;
  });
  document.addEventListener("keydown", function (e) {
    if ((e.key === "/" || (e.key === "k" && (e.metaKey || e.ctrlKey))) &&
        document.activeElement !== input) {
      e.preventDefault();
      input.focus();
    }
  });
})();
