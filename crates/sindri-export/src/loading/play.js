
  // ---- Which concept, and the loop that plays it. ----

  // Dealt like a shuffled deck: at random, but every concept is seen once
  // before any is seen again, and a new deal never opens with the last one.
  const names = Object.keys(CONCEPTS);
  let dealt = [];
  try { dealt = (localStorage.getItem("sindri-loading-concept") || "").split(",").filter((name) => names.includes(name)); } catch {}
  if (dealt.length >= names.length) dealt = dealt.slice(-1);
  const chosen = oneOf(names.filter((name) => !dealt.includes(name)));
  try { localStorage.setItem("sindri-loading-concept", [...dealt, chosen].join(",")); } catch {}
  const Concept = CONCEPTS[chosen];

  const brandStage = screen.querySelector(".stage.brand");
  const brand = brandStage ? readBrand(brandStage) : null;

  const stage = document.createElement("div");
  stage.className = "motion";
  // The screen around it is a live region: the words and the percentage here
  // would be read out again at every change.
  stage.setAttribute("aria-hidden", "true");
  screen.prepend(stage);
  screen.dataset.motion = chosen;
  // What the page's own script times the screen by: one whole loop before
  // anything replaces it, and for a brand, the handoff before its time starts
  // and the entrance as the least that time can be.
  screen.dataset.motionMs = String(LOOP_MS);
  if (brand) {
    screen.dataset.brandEntrance = brand.entrance;
    screen.dataset.brandLeadMs = String(HANDOFF_MS);
    screen.dataset.brandEntranceMs = String(ENTRANCE_MS + HOLD_MS);
  }

  const opened = performance.now();
  let brandAt = null;
  const frame = (now) => {
    if (!screen.isConnected) return;
    const w = stage.clientWidth || innerWidth;
    const h = stage.clientHeight || innerHeight;
    const S = Math.min(w, h) / 1080;
    const horizontal = w / h >= 1.25;
    const p = (((now - opened) % LOOP_MS) + LOOP_MS) % LOOP_MS / LOOP_MS;
    if (brand && brandAt === null && screen.dataset.stage === "brand") brandAt = now;
    const label = labelAt(now - opened);
    const tree = brandAt === null
      ? node(Concept, { p, S, w, h, horizontal, showNext: true, showProgress: true, label })
      : node(BrandScreen, { t: now - brandAt, p, S, w, h, horizontal, brand, Concept, label });
    patch(stage, stage.firstChild, tree, false);
    requestAnimationFrame(frame);
  };
  frame(opened);
})();
