(function () {
  "use strict";

  // ---- enhancement only: theme, copy, and the two disclosures -------------
  // None of this renders content. With JavaScript off the page is complete and
  // these controls simply do not exist.

  (function theme() {
    var button = document.getElementById("theme");
    var root = document.documentElement;
    var system = window.matchMedia("(prefers-color-scheme: dark)");
    function current() {
      return root.dataset.theme || (system.matches ? "dark" : "light");
    }
    function paint() {
      button.setAttribute("aria-pressed", current() === "dark" ? "true" : "false");
      button.title = current() === "dark" ? "Switch to light" : "Switch to dark";
    }
    if (!button) return;
    paint();
    button.addEventListener("click", function () {
      var next = current() === "dark" ? "light" : "dark";
      root.dataset.theme = next;
      try { localStorage.setItem("midad-theme", next); } catch (e) {}
      paint();
    });
    if (system.addEventListener) system.addEventListener("change", paint);
  })();

  (function copy() {
    var blocks = document.querySelectorAll("figure.code");
    for (var i = 0; i < blocks.length; i++) {
      (function (figure) {
        var code = figure.querySelector("pre code");
        if (!code) return;
        var button = document.createElement("button");
        button.className = "copy";
        button.type = "button";
        button.textContent = "Copy";
        button.setAttribute("aria-label", "Copy this code");
        button.addEventListener("click", function () {
          var text = code.innerText;
          var done = function () {
            button.textContent = "Copied";
            button.classList.add("done");
            setTimeout(function () {
              button.textContent = "Copy";
              button.classList.remove("done");
            }, 1400);
          };
          if (navigator.clipboard && navigator.clipboard.writeText) {
            navigator.clipboard.writeText(text).then(done, function () {});
          } else {
            var area = document.createElement("textarea");
            area.value = text;
            document.body.appendChild(area);
            area.select();
            try { document.execCommand("copy"); done(); } catch (e) {}
            document.body.removeChild(area);
          }
        });
        figure.appendChild(button);
      })(blocks[i]);
    }
  })();

  (function disclosures() {
    var pairs = [
      ["nav", "(min-width: 1001px)"],
      ["toc", "(min-width: 1181px)"]
    ];
    for (var i = 0; i < pairs.length; i++) {
      (function (id, query) {
        var el = document.getElementById(id);
        if (!el) return;
        var wide = window.matchMedia(query);
        var sync = function () { el.open = wide.matches; };
        sync();
        if (wide.addEventListener) wide.addEventListener("change", sync);
        else if (wide.addListener) wide.addListener(sync);
      })(pairs[i][0], pairs[i][1]);
    }

    var links = document.querySelectorAll(".toc a");
    if (!links.length || !window.IntersectionObserver) return;
    var byId = {};
    for (var j = 0; j < links.length; j++) {
      byId[links[j].getAttribute("href").slice(1)] = links[j];
    }
    var seen = null;
    var observer = new IntersectionObserver(function (entries) {
      for (var k = 0; k < entries.length; k++) {
        if (!entries[k].isIntersecting) continue;
        var id = entries[k].target.id;
        if (!byId[id] || byId[id] === seen) continue;
        if (seen) seen.classList.remove("active");
        seen = byId[id];
        seen.classList.add("active");
      }
    }, { rootMargin: "-72px 0px -70% 0px" });
    for (var id in byId) {
      var target = document.getElementById(id);
      if (target) observer.observe(target);
    }
  })();

  var input = document.getElementById("q");
  var box = document.getElementById("results");
  if (!input || !box) return;

  // The docs root, taken from this script's own URL: assets/docs.js sits one
  // level under it. A page-relative guess breaks on every subpage.
  var script = document.currentScript;
  if (!script || !script.src) {
    var tags = document.getElementsByTagName("script");
    for (var i = 0; i < tags.length; i++) {
      if (/(^|\/)docs\.js(\?|$)/.test(tags[i].src)) { script = tags[i]; break; }
    }
  }
  var root = new URL("../", (script && script.src) || location.href).href;

  var manifest = null;
  var shards = {};          // name -> [{u,t,s,x}]
  var asked = {};           // name -> true while a shard request is open
  var loadedProse = false;
  var hits = [];
  var active = -1;
  var frame = 0;

  function esc(s) {
    return String(s).replace(/[&<>"]/g, function (c) {
      return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c];
    });
  }

  function terms(q) {
    return q.toLowerCase().split(/\s+/).filter(function (t) { return t.length > 0; });
  }

  function fetchJSON(url, ok, fail) {
    fetch(url, { credentials: "same-origin" })
      .then(function (r) { if (!r.ok) throw new Error(String(r.status)); return r.json(); })
      .then(ok)
      .catch(fail || function () {});
  }

  function loadShard(name) {
    if (!name || shards[name] || asked[name]) return;
    asked[name] = true;
    fetchJSON(root + "search/" + name + ".json", function (data) {
      shards[name] = data;
      delete asked[name];
      if (input.value.trim()) schedule();
    }, function () { delete asked[name]; });
  }

  function idle(fn) {
    if (window.requestIdleCallback) window.requestIdleCallback(fn, { timeout: 1500 });
    else setTimeout(fn, 400);
  }

  function loadManifest() {
    if (manifest) { render(); return; }
    fetchJSON(root + "search-index.json", function (data) {
      manifest = data;
      // Prose first: titles and descriptions answer most queries before the
      // full text arrives. The diagnostic codes are one big shard, fetched only
      // when a query looks like a code or nothing else matched.
      idle(function () {
        ["start", "tour", "handbook", "reference", "cli", "status"].forEach(loadShard);
        loadedProse = true;
      });
      render();
    });
  }

  function textFor(entry) {
    var shard = shards[entry.k];
    if (!shard) return "";
    for (var i = 0; i < shard.length; i++) {
      if (shard[i].u === entry.u) return shard[i].x || "";
    }
    return "";
  }

  function score(entry, text, ts) {
    var title = entry.t.toLowerCase();
    var section = entry.s.toLowerCase();
    var body = text.toLowerCase();
    var desc = (entry.d || "").toLowerCase();
    var total = 0;
    for (var i = 0; i < ts.length; i++) {
      var q = ts[i];
      var found = false;
      if (title === q) { total += 40; found = true; }
      else if (title.indexOf(q) === 0) { total += 22; found = true; }
      else if (title.indexOf(q) >= 0) { total += 12; found = true; }
      if (section.indexOf(q) >= 0) { total += 6; found = true; }
      if (desc.indexOf(q) >= 0) { total += 5; found = true; }
      var at = body.indexOf(q);
      if (at >= 0) { total += at < 400 ? 4 : 2; found = true; }
      if (!found) return 0;
    }
    return total;
  }

  function highlight(text, ts) {
    var out = esc(text);
    for (var i = 0; i < ts.length; i++) {
      var safe = ts[i].replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
      if (!safe) continue;
      out = out.replace(new RegExp("(" + safe + ")", "ig"), "<mark>$1</mark>");
    }
    return out;
  }

  function excerpt(entry, text, ts) {
    var source = text || entry.d || "";
    if (!source) return "";
    var lower = source.toLowerCase();
    var at = -1;
    for (var i = 0; i < ts.length && at < 0; i++) at = lower.indexOf(ts[i]);
    if (at < 0) at = 0;
    var start = Math.max(0, at - 60);
    var end = Math.min(source.length, at + 150);
    var slice = source.slice(start, end).replace(/\s+/g, " ");
    if (start > 0) {
      // start on a word boundary rather than mid-word
      var space = slice.indexOf(" ");
      if (space > 0 && space < 24) slice = slice.slice(space + 1);
    }
    slice = slice.trim().replace(/\s+([,.;:!?])/g, "$1");
    return (start > 0 ? "… " : "") + highlight(slice, ts) + (end < source.length ? " …" : "");
  }

  function render() {
    frame = 0;
    var q = input.value.trim();
    if (!q) { close(); return; }
    var ts = terms(q);
    if (!ts.length) { close(); return; }
    if (!manifest) { loadManifest(); return; }

    hits = [];
    for (var i = 0; i < manifest.length; i++) {
      var entry = manifest[i];
      var text = textFor(entry);
      var s = score(entry, text, ts);
      if (s > 0) hits.push({ entry: entry, score: s, text: text });
    }
    hits.sort(function (a, b) {
      if (b.score !== a.score) return b.score - a.score;
      return a.entry.t.localeCompare(b.entry.t);
    });
    hits = hits.slice(0, 10);

    // A code-shaped query, or a query the prose could not answer, needs the
    // diagnostic codes: one request, only then.
    var codeish = /^[ewr]\d{2,3}$/i.test(q);
    if (!shards.diagnostics && (codeish || (hits.length === 0 && loadedProse))) loadShard("diagnostics");

    if (active >= hits.length) active = hits.length - 1;
    if (hits.length === 0) {
      box.innerHTML = '<div class="results-inner"><div class="none">' +
        (shards.diagnostics || asked.diagnostics ? "No page matches." : "Searching…") +
        ' Try "permissions", "route", "null", or a code like E0300.</div></div>';
    } else {
      box.innerHTML = '<div class="results-inner">' + hits.map(function (h, n) {
        var e = h.entry;
        return '<a class="hit' + (n === active ? " sel" : "") + '" id="hit-' + n +
          '" role="option" aria-selected="' + (n === active) + '" href="' + esc(root + e.u) + '">' +
          '<div class="hit-title">' + highlight(e.t, ts) + "</div>" +
          '<div class="where">' + esc(e.s) + "</div>" +
          '<div class="excerpt">' + excerpt(e, h.text, ts) + "</div></a>";
      }).join("") + "</div>";
    }
    box.hidden = false;
    input.setAttribute("aria-expanded", "true");
    if (active >= 0) input.setAttribute("aria-activedescendant", "hit-" + active);
    else input.removeAttribute("aria-activedescendant");
  }

  function schedule() {
    if (frame) return;
    frame = window.requestAnimationFrame(render);
  }

  function close() {
    box.hidden = true;
    box.innerHTML = "";
    active = -1;
    input.setAttribute("aria-expanded", "false");
    input.removeAttribute("aria-activedescendant");
  }

  function move(step) {
    if (!hits.length) return;
    active = (active + step + hits.length) % hits.length;
    render();
    var el = document.getElementById("hit-" + active);
    if (el && el.scrollIntoView) el.scrollIntoView({ block: "nearest" });
  }

  input.addEventListener("focus", function () { loadManifest(); });
  input.addEventListener("input", function () { active = -1; schedule(); });

  input.addEventListener("keydown", function (e) {
    if (e.key === "ArrowDown") { e.preventDefault(); move(1); }
    else if (e.key === "ArrowUp") { e.preventDefault(); move(-1); }
    else if (e.key === "Enter") {
      var target = active >= 0 ? hits[active] : hits[0];
      if (target) { e.preventDefault(); location.href = root + target.entry.u; }
    } else if (e.key === "Escape") { input.value = ""; close(); input.blur(); }
  });

  document.addEventListener("click", function (e) {
    if (!box.contains(e.target) && e.target !== input) close();
  });

  document.addEventListener("keydown", function (e) {
    if ((e.key === "/" || (e.key === "k" && (e.metaKey || e.ctrlKey))) &&
        document.activeElement !== input && !/^(INPUT|TEXTAREA)$/.test(document.activeElement.tagName)) {
      e.preventDefault();
      input.focus();
      input.select();
    }
  });

  // The sidebar is a <details> so it can collapse into one tap on a phone; on a
  // wide screen it is always open and the summary is hidden by the stylesheet.
})();
