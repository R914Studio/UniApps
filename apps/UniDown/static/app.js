(() => {
  "use strict";

  const $ = (s) => document.querySelector(s);
  const form = $("#form");
  const input = $("#url");
  const goBtn = $("#goBtn");
  const pasteBtn = $("#pasteBtn");
  const clearBtn = $("#clearBtn");
  const statusEl = $("#status");
  const results = $("#results");
  const skeleton = $("#skeleton");
  const grid = $("#grid");
  const tabs = $("#tabs");
  const bulk = $("#bulk");
  const tpl = $("#cardTpl");

  const PLATFORMS = {
    tiktok: { name: "TikTok", color: "var(--tiktok)", re: /(^|\.)tiktok\.com$/ },
    instagram: { name: "Instagram", color: "var(--instagram)", re: /(^|\.)(instagram\.com|instagr\.am)$/ },
    facebook: { name: "Facebook", color: "var(--facebook)", re: /(^|\.)(facebook\.com|fb\.watch|fb\.com|fb\.me)$/ },
    x: { name: "X", color: "var(--x)", re: /(^|\.)(x\.com|twitter\.com|t\.co|fxtwitter\.com|vxtwitter\.com|fixupx\.com)$/ },
    snapchat: { name: "Snapchat", color: "var(--snapchat)", re: /(^|\.)snapchat\.com$/ },
    youtube: { name: "YouTube", color: "var(--youtube)", re: /(^|\.)(youtube\.com|youtu\.be|youtube-nocookie\.com)$/ },
    pinterest: { name: "Pinterest", color: "var(--pinterest)", re: /(^|\.)(pinterest\.(com|[a-z]{2}|co\.[a-z]{2}|com\.[a-z]{2})|pin\.it)$/ },
    web: { name: "Website", color: "#7c5cff", re: /$^/ },
  };

  let current = null; // last analyze response
  let lastAnalyzed = "";
  let inflight = null;

  // ------------------------------------------------------------------ helpers
  function extractUrl(text) {
    const m = String(text).match(/https?:\/\/\S+/);
    let u = (m ? m[0] : String(text)).trim();
    if (u && !/^https?:\/\//i.test(u)) u = "https://" + u;
    return u;
  }

  function detect(text) {
    try {
      const host = new URL(extractUrl(text)).hostname.toLowerCase();
      const parsed = new URL(extractUrl(text));
      if (!["http:", "https:"].includes(parsed.protocol) || !host) return null;
      return Object.keys(PLATFORMS).find((k) => PLATFORMS[k].re.test(host)) || "web";
    } catch {
      return null;
    }
  }

  function setStatus(msg, isError = false) {
    statusEl.textContent = msg || "";
    statusEl.classList.toggle("error", isError);
  }

  function fmtDuration(s) {
    if (!s) return "";
    s = Math.round(s);
    const m = Math.floor(s / 60);
    return `${m}:${String(s % 60).padStart(2, "0")}`;
  }

  function fmtBytes(n) {
    if (!n) return "";
    const u = ["B", "KB", "MB", "GB"];
    let i = 0;
    while (n >= 1024 && i < u.length - 1) { n /= 1024; i++; }
    return `${n.toFixed(i ? 1 : 0)} ${u[i]}`;
  }

  function filenameFrom(res, fallback) {
    const cd = res.headers.get("content-disposition") || "";
    const star = cd.match(/filename\*=UTF-8''([^;]+)/i);
    if (star) return decodeURIComponent(star[1]);
    const plain = cd.match(/filename="?([^";]+)"?/i);
    return plain ? plain[1] : fallback;
  }

  // ------------------------------------------------------------------ analyze
  async function analyze(raw) {
    const url = extractUrl(raw);
    if (!url || url === "https://") return;
    const platform = detect(url);
    if (!platform) {
      setStatus("Please paste a valid HTTP or HTTPS URL.", true);
      return;
    }
    if (inflight) inflight.abort();
    const ctrl = new AbortController();
    inflight = ctrl;
    lastAnalyzed = raw.trim();

    goBtn.classList.add("loading");
    goBtn.disabled = true;
    results.classList.add("hidden");
    skeleton.classList.remove("hidden");
    setStatus(`Checking ${PLATFORMS[platform].name} link…`);

    try {
      const res = await fetch("/api/analyze", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ url }),
        signal: ctrl.signal,
      });
      const data = await res.json().catch(() => ({}));
      if (!res.ok) throw new Error(data.detail || "Couldn't read that link.");
      current = data;
      render(data);
      const v = data.items.filter((i) => i.kind === "video").length;
      const im = data.items.length - v;
      const parts = [];
      if (v) parts.push(`${v} video${v > 1 ? "s" : ""}`);
      if (im) parts.push(`${im} image${im > 1 ? "s" : ""}`);
      setStatus(`Found ${parts.join(" and ")}.`);
    } catch (err) {
      if (err.name === "AbortError") return;
      setStatus(err.message || "Network error. Is the server running?", true);
    } finally {
      if (inflight === ctrl) {
        inflight = null;
        goBtn.classList.remove("loading");
        goBtn.disabled = false;
        skeleton.classList.add("hidden");
      }
    }
  }

  // ------------------------------------------------------------------ render
  function render(data) {
    const p = PLATFORMS[data.platform];
    const badge = $("#rPlatform");
    badge.textContent = p ? p.name : data.platform;
    badge.style.setProperty("--pc", p ? p.color : "");
    $("#rTitle").textContent = data.title;
    $("#rAuthor").textContent = data.author ? `by ${data.author}` : "";

    const videos = data.items.filter((i) => i.kind === "video");
    const images = data.items.filter((i) => i.kind === "image");
    const both = videos.length && images.length;

    // Tabs appear only when the post has both kinds of media
    tabs.innerHTML = "";
    tabs.classList.toggle("hidden", !both);
    if (both) {
      [["all", `All (${data.items.length})`], ["video", `Videos (${videos.length})`], ["image", `Images (${images.length})`]]
        .forEach(([k, label], idx) => {
          const b = document.createElement("button");
          b.type = "button";
          b.role = "tab";
          b.textContent = label;
          b.setAttribute("aria-selected", idx === 0 ? "true" : "false");
          b.addEventListener("click", () => {
            tabs.querySelectorAll("button").forEach((x) => x.setAttribute("aria-selected", "false"));
            b.setAttribute("aria-selected", "true");
            grid.querySelectorAll(".card").forEach((c) => {
              c.classList.toggle("hidden", k !== "all" && c.dataset.kind !== k);
            });
          });
          tabs.appendChild(b);
        });
    }

    // Bulk download buttons
    bulk.innerHTML = "";
    const addBulk = (kind, label) => {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "primary outline dl";
      b.innerHTML = `<span class="dl-label"></span><span class="progress"><span class="bar"></span></span>`;
      b.querySelector(".dl-label").textContent = label;
      b.addEventListener("click", () => {
        // iOS: fetch items individually so they can all go to Photos at once
        const jobs = IS_IOS
          ? data.items.filter((i) => kind === "all" || i.kind === kind).map(itemJob)
          : [{ url: `/api/zip/${data.token}?kind=${kind}`, name: `UNIDOWN_${kind}.zip` }];
        runDownload(b, jobs, label);
      });
      bulk.appendChild(b);
    };
    const itemJob = (i) => ({
      url: `/api/download/${data.token}/${i.index}?q=0`,
      name: `UNIDOWN_${data.platform}_${i.index + 1}.${i.kind === "video" ? "mp4" : "jpg"}`,
    });
    const zip = IS_IOS ? "" : " (ZIP)";
    if (data.items.length > 1) {
      if (both) {
        if (videos.length > 1) addBulk("video", `All videos (${videos.length})`);
        if (images.length > 1) addBulk("image", `All images (${images.length})`);
        addBulk("all", `Everything${zip}`);
      } else {
        addBulk("all", `${IS_IOS ? "Save" : "Download"} all ${data.items.length}${zip}`);
      }
    }

    // Cards
    grid.innerHTML = "";
    data.items.forEach((item) => grid.appendChild(makeCard(data, item)));
    results.classList.remove("hidden");
  }

  function makeCard(data, item) {
    const node = tpl.content.firstElementChild.cloneNode(true);
    node.dataset.kind = item.kind;
    const thumb = node.querySelector(".thumb");
    const img = node.querySelector("img");
    const kind = node.querySelector(".kind");
    const dur = node.querySelector(".dur");
    const dims = node.querySelector(".dims");
    const sel = node.querySelector(".quality");
    const btn = node.querySelector(".dl");

    kind.textContent = item.kind === "video" ? "▶ Video" : "Image";
    kind.classList.add(item.kind);
    thumb.dataset.fallback = item.kind === "video" ? "▶" : "🖼";
    if (item.preview) {
      img.src = item.preview;
      img.alt = `${item.kind} ${item.index + 1}`;
      img.addEventListener("error", () => { img.remove(); thumb.classList.add("noimg"); });
    } else {
      img.remove();
      thumb.classList.add("noimg");
    }
    if (item.duration) {
      dur.textContent = fmtDuration(item.duration);
      dur.classList.remove("hidden");
    }
    dims.textContent = item.width && item.height ? `${item.width}×${item.height}` : item.kind === "video" ? "Video" : "Image";

    if (item.qualities.length > 1) {
      sel.classList.remove("hidden");
      item.qualities.forEach((q) => {
        const o = document.createElement("option");
        o.value = q.id;
        o.textContent = q.label;
        sel.appendChild(o);
      });
    }

    const verb = IS_IOS ? "Save" : "Download";
    const label = item.kind === "video" ? `${verb} video` : `${verb} image`;
    btn.querySelector(".dl-label").textContent = label;
    btn.addEventListener("click", () => {
      const q = sel.value || 0;
      const ext = item.kind === "video" ? "mp4" : "jpg";
      runDownload(btn, [{ url: `/api/download/${data.token}/${item.index}?q=${q}`, name: `UNIDOWN_${data.platform}_${item.index + 1}.${ext}` }], label);
    });
    // A new quality choice invalidates an already-downloaded file
    sel.addEventListener("change", () => {
      btn._pending = null;
      btn.classList.remove("ready");
      btn.querySelector(".dl-label").textContent = label;
    });
    return node;
  }

  // ------------------------------------------------------------------ download
  // On iPhone/iPad, files are handed to the iOS Share sheet, whose
  // "Save Image" / "Save Video" puts them straight into Photos. Everywhere
  // else they download normally.
  const IS_IOS = /iPad|iPhone|iPod/.test(navigator.userAgent) ||
    (navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1); // iPadOS reports as Mac
  const MIME = {
    mp4: "video/mp4", m4v: "video/mp4", mov: "video/quicktime", webm: "video/webm",
    jpg: "image/jpeg", jpeg: "image/jpeg", png: "image/png", webp: "image/webp",
    gif: "image/gif", heic: "image/heic", avif: "image/avif", zip: "application/zip",
  };

  function canShareFiles(files) {
    try {
      return IS_IOS && !!navigator.canShare && navigator.canShare({ files });
    } catch {
      return false;
    }
  }

  async function fetchFile(url, fallbackName, onProgress) {
    const res = await fetch(url);
    if (!res.ok) {
      const data = await res.json().catch(() => ({}));
      throw new Error(data.detail || "Download failed");
    }
    const total = Number(res.headers.get("content-length")) || 0;
    const name = filenameFrom(res, fallbackName);
    const chunks = [];
    if (res.body && res.body.getReader) {
      const reader = res.body.getReader();
      let got = 0;
      for (;;) {
        const { done, value } = await reader.read();
        if (done) break;
        chunks.push(value);
        got += value.length;
        onProgress(got, total);
      }
    } else {
      chunks.push(await res.blob());
    }
    // Photos only offers "Save" when the file has a proper image/video type
    const ext = (name.split(".").pop() || "").toLowerCase();
    const type = MIME[ext] || res.headers.get("content-type") || "application/octet-stream";
    return new File(chunks, name, { type });
  }

  async function shareFiles(btn, files, idleLabel) {
    const labelEl = btn.querySelector(".dl-label");
    try {
      await navigator.share({ files });
      btn._pending = null;
      finish(btn, "done", "Saved ✓", idleLabel);
    } catch (err) {
      // NotAllowedError: Safari wants a fresh tap after a long download.
      // AbortError: the user closed the sheet. Either way, offer one more tap.
      btn._pending = files;
      btn.classList.add("ready");
      labelEl.textContent = files.length > 1 ? `Tap to save ${files.length} to Photos` : "Tap to save to Photos";
    }
  }

  function finish(btn, cls, text, idleLabel) {
    const labelEl = btn.querySelector(".dl-label");
    btn.classList.remove("ready");
    btn.classList.add(cls);
    labelEl.textContent = text;
    setTimeout(() => {
      if (!btn.classList.contains("busy") && !btn._pending) {
        btn.classList.remove("done", "failed");
        labelEl.textContent = idleLabel;
      }
    }, 3500);
  }

  // jobs: [{ url, name }]
  async function runDownload(btn, jobs, idleLabel) {
    if (btn.classList.contains("busy")) return;
    if (btn._pending) return shareFiles(btn, btn._pending, idleLabel); // second tap: share instantly

    const labelEl = btn.querySelector(".dl-label");
    const bar = btn.querySelector(".bar");
    btn.classList.remove("done", "failed", "ready");
    btn.classList.add("busy", "indeterminate");
    btn.disabled = true;
    labelEl.textContent = "Preparing…";
    bar.style.width = "0";

    let ok = false;
    const files = [];
    try {
      for (let i = 0; i < jobs.length; i++) {
        const prefix = jobs.length > 1 ? `${i + 1}/${jobs.length} · ` : "";
        files.push(await fetchFile(jobs[i].url, jobs[i].name, (got, total) => {
          if (total) {
            btn.classList.remove("indeterminate");
            const pct = Math.min(100, Math.round((got / total) * 100));
            bar.style.width = pct + "%";
            labelEl.textContent = `${prefix}Downloading ${pct}%`;
          } else {
            labelEl.textContent = `${prefix}Downloading ${fmtBytes(got)}`;
          }
        }));
      }
      ok = true;
    } catch (err) {
      setStatus(err.message, true);
    } finally {
      btn.classList.remove("busy", "indeterminate");
      btn.disabled = false;
    }
    if (!ok) return finish(btn, "failed", "Failed, retry", idleLabel);

    if (canShareFiles(files)) return shareFiles(btn, files, idleLabel);
    files.forEach((f) => saveBlob(f, f.name));
    finish(btn, "done", "Saved ✓", idleLabel);
  }

  function saveBlob(blob, name) {
    const a = document.createElement("a");
    const href = URL.createObjectURL(blob);
    a.href = href;
    a.download = name;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(href), 30_000);
  }

  // ------------------------------------------------------------------ events
  // On tablets/phones, focusing the box pops up the on-screen keyboard, so the
  // box only gets focus when the user taps it.
  const IS_TOUCH = IS_IOS || matchMedia("(pointer: coarse)").matches;

  form.addEventListener("submit", (e) => {
    e.preventDefault();
    if (IS_TOUCH) input.blur(); // close the keyboard once the link is submitted
    analyze(input.value);
  });

  input.addEventListener("input", () => {
    clearBtn.classList.toggle("hidden", !input.value);
    pasteBtn.classList.toggle("hidden", !!input.value);
  });

  // Auto-check as soon as a link is pasted
  input.addEventListener("paste", () => {
    setTimeout(() => {
      input.dispatchEvent(new Event("input"));
      if (detect(input.value) && input.value.trim() !== lastAnalyzed) analyze(input.value);
    }, 0);
  });

  pasteBtn.addEventListener("click", async () => {
    try {
      const text = await navigator.clipboard.readText();
      if (!text) return;
      input.value = extractUrl(text);
      input.dispatchEvent(new Event("input"));
      analyze(input.value);
    } catch {
      if (IS_TOUCH) {
        setStatus("Tap the box above and choose Paste.");
      } else {
        input.focus();
        setStatus("Press Ctrl+V (or ⌘V) to paste your link.");
      }
    }
  });

  clearBtn.addEventListener("click", () => {
    input.value = "";
    input.dispatchEvent(new Event("input"));
    input.blur();
    clearBtn.blur();
    setStatus("");
  });

  // Support ?url=... deep links
  const qp = new URLSearchParams(location.search).get("url");
  if (qp) {
    input.value = qp;
    input.dispatchEvent(new Event("input"));
    analyze(qp);
  } else if (!IS_TOUCH) {
    input.focus();
  }
})();
