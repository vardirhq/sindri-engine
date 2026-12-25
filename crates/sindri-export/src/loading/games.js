
  // ---- Concepts that play a small game. ----
  //
  // The same contract as the ones above: a function of `p`, 0 to 1 across the
  // loop, whose last frame meets its first. What a game's outcome turns on --
  // the roll, the tune, the catch -- comes from the seed, so it differs from
  // one visit to the next and never within one.

  const TAU = Math.PI * 2;
  const mix = (a, b, t) => a + (b - a) * t;
  const smooth = (p, a, b) => Easing.easeInOutCubic(clamp((p - a) / (b - a)));
  // A square the mark's size with an SVG in the mark's own units over it, and
  // whatever else stands on it.
  const markBox = (M, drawing, ...rest) => node("div", { style: { position: "relative", width: M, height: M, flex: "none" } },
    node("svg", { width: M, height: M, viewBox: "0 0 32 32", fill: "none", style: { position: "absolute", inset: 0, overflow: "visible" } }, drawing),
    rest);
  // A line of text centered on the mark, `y` of its height down. Not in the
  // wordmark's face, whose 2 reads as an 8 at this size.
  const caption = (M, y, size, color, text, style) => node("div", {
    style: {
      position: "absolute", left: "50%", top: M * y, transform: "translateX(-50%)", whiteSpace: "pre",
      fontFamily: MONO, fontWeight: 700, fontSize: size, lineHeight: 1, color, ...style,
    },
  }, text);

  // ---------- D20: a die tumbles in, settles face on -- where its outline is the mark's -- and opens into it
  const DIE = (() => {
    const f = (1 + Math.sqrt(5)) / 2;
    const V = [];
    for (const a of [1, -1]) for (const b of [f, -f]) V.push([0, a, b], [a, b, 0], [b, 0, a]);
    const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    const unit = (a) => a.map((x) => x / Math.sqrt(dot(a, a)));
    const faces = [];
    const near = (i, j) => Math.abs(dot(V[i], V[j]) - f) < 0.01;
    for (let i = 0; i < 12; i++) for (let j = i + 1; j < 12; j++) for (let k = j + 1; k < 12; k++) {
      if (near(i, j) && near(j, k) && near(i, k)) faces.push([i, j, k]);
    }
    const center = ([i, j, k]) => [0, 1, 2].map((c) => (V[i][c] + V[j][c] + V[k][c]) / 3);
    // Turned so the first face looks at the player, a corner up.
    const n = unit(center(faces[0]));
    const top = V[faces[0][0]];
    const up = unit(top.map((x, c) => x - n[c] * dot(top, n)));
    const right = cross(up, n);
    const rest = V.map((v) => [dot(v, right), dot(v, up), dot(v, n)]);
    const reach = Math.max(...rest.map((v) => Math.hypot(v[0], v[1])));
    return { faces, points: rest.map((v) => v.map((x) => (x * 13) / reach)) };
  })();
  const ROLL = (() => {
    const luck = rnd(1, 30);
    return luck < 0.45 ? 20 : luck < 0.6 ? 1 : 2 + Math.floor(rnd(2, 30) * 18);
  })();
  const VERDICT = ROLL === 20 ? "Natural 20!" : ROLL === 1 ? "Critical miss" : ROLL > 14 ? `${ROLL}: a hit!` : ROLL > 9 ? `${ROLL}: close` : `${ROLL}: ouch`;
  function D20(P) {
    const { p, S, w, horizontal, showNext } = P;
    const { M, font } = sizes(S, horizontal);
    const LAND = 0.4;
    const roll = clamp(p / LAND);
    // Two turns and a bit, slowing, and none left as it lands.
    const spin = Math.pow(1 - roll, 1.6) * TAU * 2.3;
    const open = smooth(p, 0.62, 0.72) * (1 - smooth(p, 0.86, 0.9));
    const leave = clamp((p - 0.9) / 0.09);
    const x = -Math.pow(1 - roll, 2.2) * (w * 0.6 + M) - leave * leave * (w * 0.6 + M);
    const hop = -Math.abs(Math.cos(roll * Math.PI * 2.5)) * Math.pow(1 - roll, 1.2) * M * 0.75;
    const turn = spin - leave * leave * 7;
    const pts = DIE.points.map((v) => rotAxis(rotAxis(v, 0, spin * 0.6), 1, turn));
    const hit = since(p, LAND, 0.16);
    const lit = clamp((p - LAND) / 0.03) * (1 - leave);
    const faces = DIE.faces.map((face, i) => {
      const [a, b, c] = face.map((k) => pts[k]);
      const nz = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
      const mid = [0, 1, 2].map((k) => (a[k] + b[k] + c[k]) / 3);
      if (mid[2] <= 0 || Math.abs(nz) < 0.5) return null;
      const light = clamp(0.25 + (mid[1] * 0.55 - mid[0] * 0.35 + mid[2] * 0.4) / 11);
      const front = i === 0 && p >= LAND;
      return node("g", { key: i },
        node("polygon", {
          points: ptsStr([a, b, c].map((v) => [16 + v[0], 16 - v[1]])),
          fill: front ? rgb(heatRGB(0.3 + 0.4 * lit)) : rgb(heatRGB(0.05 + 0.4 * light)),
          stroke: CREAM, strokeWidth: 0.5, strokeLinejoin: "round",
        }),
        // A number on whichever faces look towards the player.
        node("text", {
          x: 16 + mid[0], y: 16 - mid[1] + (front ? 1.7 : 1.1), textAnchor: "middle", fill: front ? HOT : CREAM,
          opacity: front ? 1 : clamp((mid[2] / 11 - 0.72) * 4),
          style: { fontFamily: MONO, fontWeight: 700, fontSize: front ? 5.2 : 3.2 },
        }, String(i === 0 ? ROLL : 1 + ((ROLL + i * 7) % 20))));
    });
    const said = clamp((p - LAND - 0.02) / 0.05) * (1 - smooth(p, 0.84, 0.88));
    return node(Base, {
      ...P,
      mark: node("div", { style: { flex: "none", transform: `translate(${x}px, ${hop}px)` } },
        markBox(M, [
          node("g", { key: "die", opacity: 1 - open }, faces),
          node("g", { key: "mark", opacity: open },
            node("polygon", { points: OUTER, stroke: CREAM, strokeWidth: "1.6" }),
            node("polygon", { points: INNER, stroke: CREAM, strokeWidth: "1.2", transform: `rotate(${60 * (1 - open)} 16 16)` }),
            node("polygon", { points: CORE, fill: GOLD })),
          hit >= 0 ? hexRing(1 + 0.7 * easeOut(hit), GOLD, 0.7, 1 - hit, "ring") : null,
        ], said > 0 ? caption(M, 1.0, 42 * S, ROLL === 1 ? EMBER : GOLD, VERDICT, { opacity: said }) : null)),
      word: node(Wordmark, {
        S, font, iColor: GOLD, showNext,
        letterStyle: (i) => {
          const u = since(p, LAND + 0.012 * i, 0.09);
          return u >= 0 ? { transform: `translateY(${-Math.sin(Math.PI * u) * 0.2 * font}px)` } : {};
        },
        tag: { chip: hit >= 0 && hit < 0.5 ? { background: GOLD } : {} },
      }),
    });
  }

  // ---------- Rhythm: SINDRI is six lanes, and a tune comes down them
  const BEATS = 16;
  const TUNE = (() => {
    const notes = [];
    let lane = Math.floor(rnd(0, 31) * 6);
    for (let i = 0; i < BEATS; i++) {
      if (i % 2 && rnd(i, 32) < 0.45) continue;
      lane = (lane + 1 + Math.floor(rnd(i, 33) * 5)) % 6;
      notes.push({ lane, at: (i + 0.5) / BEATS });
    }
    return notes;
  })();
  function Rhythm(P) {
    const { p, S, horizontal, showNext } = P;
    const { M, font } = sizes(S, horizontal);
    const LEAD = 0.24;
    const run = (horizontal ? 2.3 : 1.35) * font;
    const beat = Math.exp(-frac(p * BEATS / 2 - 0.25) * 5);
    const struck = (lane) => Math.max(0, ...TUNE.filter((n) => n.lane === lane).map((n) => 1 - frac(p - n.at) / 0.09));
    const combo = TUNE.filter((n) => n.at <= p).length;
    const last = Math.min(...TUNE.map((n) => frac(p - n.at)));
    const color = (lane) => lane === 1 || lane === 5 ? GOLD : lane % 2 ? EMBER : CREAM;
    const size = 0.3 * font;
    const lanes = (i) => {
      const glow = struck(i);
      return node("div", { style: { position: "absolute", left: 0, right: 0.02 * font, bottom: "100%", height: run, pointerEvents: "none" } },
        node("div", { style: { position: "absolute", inset: 0, background: `linear-gradient(0deg, ${rgb(GOLD_RGB, 0.06 + 0.3 * glow)}, ${rgb(GOLD_RGB, 0)})`, borderLeft: `${Math.max(1, 2 * S)}px solid ${TILE}` } }),
        TUNE.filter((n) => n.lane === i).map((n) => {
          const away = frac(n.at - p) / LEAD;
          if (away > 1) return null;
          return node("div", {
            key: n.at,
            style: {
              position: "absolute", left: "50%", bottom: away * run - size / 2, width: size * 1.5, height: size, marginLeft: -size * 0.75,
              background: color(i), clipPath: "polygon(16% 0, 84% 0, 100% 50%, 84% 100%, 16% 100%, 0 50%)", opacity: clamp((1 - away) * 5),
            },
          });
        }));
    };
    return node(Base, {
      ...P,
      mark: markBox(M, [
        node("g", { key: "m", transform: `translate(16 16) scale(${1 + 0.05 * beat}) translate(-16 -16)` },
          node("polygon", { points: OUTER, stroke: CREAM, strokeWidth: "1.6" }),
          node("polygon", { points: INNER, stroke: CREAM, strokeWidth: "1.2", transform: `rotate(${60 * smooth(frac(p * 4), 0, 0.5)} 16 16)` }),
          node("polygon", { points: CORE, fill: rgb(heatRGB(0.72 + 0.28 * beat)) })),
        hexRing(1.06 + 0.24 * (1 - beat), GOLD, 0.4, 0.7 * beat, "ring"),
      ], horizontal ? caption(M, 1.0, 40 * S, last < 0.04 ? GOLD : MUTED, combo ? `Combo x${combo}` : "Ready?", {}) : null),
      word: node("div", { style: { marginTop: horizontal ? run * 0.55 : run * 0.75 } }, node(Wordmark, {
        S, font, iColor: GOLD, showNext, letterExtra: lanes,
        letterStyle: (i) => {
          const hit = struck(i);
          return hit > 0 ? { color: color(i), textShadow: `0 0 ${0.4 * font * hit}px ${GOLD}`, transform: `translateY(${0.08 * font * hit}px)` } : {};
        },
        tag: { fill: combo / TUNE.length, chip: last < 0.03 ? { background: GOLD } : {} },
      })),
    });
  }

  // ---------- Snake: it eats its way round until it is the hexagon, wakes the core, and lets go
  const RUN = 36;
  const FOOD = 12;
  const TRAIL = Array.from({ length: RUN }, (_, i) => along(OUT_V, i / RUN));
  function Snake(P) {
    const { p, S, horizontal, showNext } = P;
    const { M, font } = sizes(S, horizontal);
    // Twice round to eat everything, a hold, then the tail catches up.
    const eating = Math.floor(clamp((p - 0.02) / 0.58) * 2 * RUN);
    const eaten = Math.floor((eating * FOOD) / (2 * RUN));
    const go = Math.floor(clamp((p - 0.86) / 0.13) * (RUN - 3));
    const head = 3 + eating - (p >= 0.6 ? 3 : 0);
    const length = eating === 2 * RUN ? RUN - go : Math.min(RUN, 3 + Math.round((eaten * (RUN - 3)) / FOOD));
    // Once whole it is the ring, and lets go from the tail, which leaves the
    // three it starts with exactly where it starts.
    const from = eating === 2 * RUN ? 3 - length : head - length;
    const whole = eating === 2 * RUN && go === 0;
    const flash = since(p, 0.6, 0.12);
    const wake = smooth(p, 0.6, 0.68) * (1 - smooth(p, 0.86, 0.96));
    const cells = [];
    for (let k = 0; k < length; k++) {
      const [x, y] = TRAIL[(((from + k) % RUN) + RUN) % RUN];
      const lead = k === length - 1 && !whole;
      const size = lead ? 2.3 : 1.85;
      const grown = clamp(k / length);
      cells.push(node("rect", {
        key: k, x: x - size / 2, y: y - size / 2, width: size, height: size,
        fill: flash >= 0 ? rgb(heatRGB(1 - 0.3 * flash)) : lead ? GOLD : CREAM, opacity: whole ? 1 : 0.45 + 0.55 * grown,
      }));
      if (lead) cells.push(node("rect", { key: "eye", x: x - 0.35, y: y - 0.35, width: 0.7, height: 0.7, fill: INK }));
    }
    const meal = eaten < FOOD && eating < 2 * RUN ? TRAIL[(3 + ((eaten + 1) * 2 * RUN) / FOOD) % RUN] : null;
    const throb = 1 + 0.25 * Math.sin(TAU * p * 16);
    const bite = frac((eating * FOOD) / (2 * RUN));
    return node(Base, {
      ...P,
      layout: { grid: S },
      mark: markBox(M, [
        node("polygon", { key: "o", points: OUTER, stroke: LINE, strokeWidth: "0.3" }),
        node("polygon", { key: "i", points: INNER, stroke: wake > 0 ? rgb([0, 1, 2].map((c) => Math.round(mix([42, 48, 56][c], [230, 225, 212][c], wake)))) : LINE, strokeWidth: mix(0.3, 1.2, wake), transform: `rotate(${60 * wake} 16 16)` }),
        node("polygon", { key: "c", points: CORE, fill: wake > 0.5 ? GOLD : TILE, transform: `translate(16 16) scale(${1 + 0.5 * Math.sin(Math.PI * clamp(wake)) }) translate(-16 -16)` }),
        node("g", { key: "s" }, cells),
        meal ? node("rect", { key: "f", x: meal[0] - 0.8 * throb, y: meal[1] - 0.8 * throb, width: 1.6 * throb, height: 1.6 * throb, fill: EMBER }) : null,
        flash >= 0 ? hexRing(1 + 0.5 * easeOut(flash), GOLD, 0.7, 1 - flash, "ring") : null,
      ]),
      word: node(Wordmark, {
        S, font, iColor: GOLD, showNext,
        letterStyle: (i) => ({
          opacity: eaten >= 2 * (i + 1) && p < 0.86 + 0.02 * i ? 1 : 0.22,
          transform: eaten === 2 * (i + 1) && eating < 2 * RUN ? `translateY(${-0.12 * font * (1 - bite)}px)` : "none",
        }),
        tag: { fill: p < 0.86 ? eaten / FOOD : 1 - clamp((p - 0.86) / 0.12) },
      }),
    });
  }

  // ---------- Fishing: a nibble, a strike, and the mark comes up out of the water
  const WEIGHT = (0.4 + 19 * Math.pow(rnd(3, 40), 2)).toFixed(1);
  const CATCH = [`A ${WEIGHT} kg Sindri!`, "A rare Sindri!", "New record!", "Not a boot!"][Math.floor(rnd(4, 40) * 4)];
  function Fishing(P) {
    const { p, S, w, h, horizontal, showNext, showProgress, label } = P;
    const { M, font } = sizes(S, horizontal);
    const middle = horizontal ? h / 2 : h / 2 - (64 * S + 1.6 * font) / 2;
    const level = middle + M * 0.5;
    const BITE = 0.3;
    const up = p < 0.86 ? easeOut((p - BITE - 0.06) / 0.14) : 1 - Math.pow(clamp((p - 0.86) / 0.08), 2);
    const depth = (1 - up) * M * 1.15;
    const swing = Math.sin(TAU * (p - 0.42) * 3) * 9 * Math.exp(-Math.max(0, p - 0.42) * 5) * (p > 0.42 && p < 0.86 ? 1 : 0);
    const nibble = p < BITE ? Math.max(0, Math.sin(TAU * p * 10)) * (p > 0.12 ? 9 : 0) : 0;
    const wave = (x, k, size) => size * (Math.sin(TAU * (x * 3 + k * 0.37 + p * 2)) + 0.5 * Math.sin(TAU * (x * 5 - p * 3 + k * 0.2)));
    const surface = (k, top, size) => {
      const line = [];
      for (let i = 0; i <= 32; i++) line.push(`${((i / 32) * w).toFixed(1)},${(top + wave(i / 32, k, size)).toFixed(1)}`);
      return `M0,${h} L${line.join(" L")} L${w},${h} Z`;
    };
    // Up through the surface once, and back down through it once.
    const drops = [[0.4, 0], [0.9, 40]].flatMap(([at, id]) => {
      const u = since(p, at, 0.1);
      if (u < 0) return [];
      return Array.from({ length: 14 }, (_, i) => {
        const side = rnd(id + i, 41) - 0.5;
        const rise = 0.35 + 0.65 * rnd(id + i, 42);
        const size = (6 + 12 * rnd(id + i, 43)) * S;
        return node("rect", {
          key: `${id}-${i}`, x: side * M * (0.7 + 1.3 * u) - size / 2, y: -rise * M * 0.75 * 4 * u * (1 - u) - size / 2,
          width: size, height: size, fill: i % 3 ? CREAM : GOLD, opacity: 1 - u * u,
        });
      });
    });
    const said = clamp((p - 0.46) / 0.04) * (1 - smooth(p, 0.8, 0.85));
    const rod = Math.max(1, 3 * S);
    const bobber = p < BITE + 0.06 || p >= 0.94;
    const dip = p < BITE ? nibble : p < 0.94 ? easeOut((p - BITE) / 0.03) * 60 : 60 * (1 - smooth(p, 0.94, 0.99));
    const mark = node("div", { style: { position: "relative", width: M, height: M, flex: "none" } },
      // The line, from off the top of the screen.
      node("div", { style: { position: "absolute", left: M / 2 - rod / 2, top: -middle, width: rod, height: middle + (bobber ? M + (dip - 17) * S : depth + M * 0.1), background: MUTED } }),
      node("div", { style: { transform: `translateY(${depth}px) rotate(${swing}deg)`, transformOrigin: "50% -60%", opacity: mix(0.3, 1, up) } }, node(Logo, { M })),
      said > 0 ? caption(M, -0.12, 40 * S, GOLD, CATCH, { opacity: said, padding: `${8 * S}px ${14 * S}px`, background: INK }) : null);
    return node("div", { style: { position: "absolute", inset: 0, background: INK } },
      node("svg", { width: w, height: h, viewBox: `0 0 ${w} ${h}`, style: { position: "absolute", inset: 0 } },
        node("path", { d: surface(1, level - 16 * S, 7 * S), fill: PANEL })),
      node(Layout, { bare: true, S, horizontal, showProgress: false, mark, word: node("div", { style: { visibility: "hidden" } }, node(Wordmark, { S, font, iColor: GOLD, showNext })) }),
      node("svg", { width: w, height: h, viewBox: `0 0 ${w} ${h}`, style: { position: "absolute", inset: 0, overflow: "visible" } },
        node("path", { d: surface(0, level, 8 * S), fill: TILE, opacity: 0.86 })),
      node(Layout, {
        bare: true, S, horizontal, showProgress,
        progress: node(Progress, { p, S, w, color: GOLD, label }),
        mark: node("div", { style: { position: "relative", width: M, height: M, flex: "none" } },
          node("svg", { width: M, height: M, viewBox: `${-M / 2} ${-M} ${M} ${M}`, style: { position: "absolute", inset: 0, overflow: "visible" } },
            drops,
            // The bobber, half under, until something takes it.
            bobber ? node("g", { transform: `translate(0 ${dip * S})`, opacity: clamp(1.6 - dip / 50) },
              node("circle", { cx: 0, cy: 0, r: 17 * S, fill: CREAM }),
              node("path", { d: `M${-17 * S},0 A${17 * S},${17 * S} 0 0 1 ${17 * S},0 Z`, fill: EMBER })) : null),
          since(p, BITE - 0.01, 0.09) >= 0 ? caption(M, 0.5, 130 * S, GOLD, "!", { fontFamily: PIX }) : null),
        word: node(Wordmark, {
          S, font, iColor: GOLD, showNext,
          letterStyle: (i) => ({ transform: `translateY(${0.045 * font * Math.sin(TAU * (p * 2 + i * 0.16))}px) rotate(${2.5 * Math.sin(TAU * (p * 2 + i * 0.16 + 0.2))}deg)` }),
          tag: { chip: said > 0 ? { background: GOLD } : {} },
        }),
      }));
  }

  // ---------- Roguelike: the mark is a dungeon in letters, and @ goes in for the core
  const FOE = [["r", "rat"], ["k", "kobold"], ["b", "bat"], ["g", "goblin"], ["s", "slime"]][Math.floor(rnd(5, 50) * 5)];
  const DUNGEON = (() => {
    const N = 23, C = 32 / N;
    const cells = [];
    for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
      const cx = (x + 0.5) * C, cy = (y + 0.5) * C;
      const dx = Math.abs(cx - 16), dy = cy - 16;
      const m = Math.max(dx, 0.5 * dx + 0.866 * Math.abs(dy));
      let glyph = null;
      // A door at the bottom of the outer wall, and one at the top of the inner.
      if (m > 10.5 && m <= 11.9) glyph = dx < 1 && dy > 0 ? "." : "#";
      else if (m > 5 && m <= 6.2) glyph = dx < 1 && dy < 0 ? "." : "#";
      else if (m <= 10.5 && (x + y) % 2 === 0) glyph = ".";
      if (glyph) cells.push({ cx, cy, glyph, inner: m <= 6.3 });
    }
    // In at the bottom, round one side or the other, in at the top.
    const way = rnd(6, 50) < 0.5 ? -1 : 1;
    const stops = [[0, 17.5], [0, 9.3], [8.3, 5], [8.3, -5], [0, -9], [0, -1.4]].map(([x, y]) => [16 + x * way, 16 + y]);
    const legs = stops.slice(1).map((b, i) => Math.hypot(b[0] - stops[i][0], b[1] - stops[i][1]));
    const total = legs.reduce((a, b) => a + b, 0);
    const at = (t) => {
      let d = clamp(t) * total;
      for (let i = 0; i < legs.length; i++) {
        if (d <= legs[i]) return [0, 1].map((c) => mix(stops[i][c], stops[i + 1][c], d / legs[i]));
        d -= legs[i];
      }
      return stops[stops.length - 1];
    };
    const seen = Array.from({ length: 61 }, (_, i) => at(i / 60));
    for (const cell of cells) {
      const first = seen.findIndex(([x, y]) => Math.hypot(x - cell.cx, y - cell.cy) < 5.4);
      cell.seen = first < 0 ? 2 : first / 60;
    }
    return { cells, at, C, foe: [16 + 8.3 * way, 15.2] };
  })();
  function Roguelike(P) {
    const { p, S, horizontal, showNext } = P;
    const { M, font } = sizes(S, horizontal);
    const { cells, at, C, foe } = DUNGEON;
    // It walks, fights where the way is barred, and walks on.
    const FIGHT = 0.26, WON = 0.38, TAKEN = 0.6;
    const halt = 0.5;
    const t = p < FIGHT ? (p / FIGHT) * halt : p < WON ? halt : mix(halt, 1, clamp((p - WON) / (TAKEN - WON)));
    // One step at a time, as such games move.
    const [px, py] = at(Math.round(t * 34) / 34);
    const blows = Math.floor((p - FIGHT) / 0.04);
    const lunge = p >= FIGHT && p < WON ? Math.sin(Math.PI * frac((p - FIGHT) / 0.04)) : 0;
    const win = smooth(p, TAKEN, TAKEN + 0.05);
    const dark = 1 - smooth(p, 0.9, 0.99);
    const text = (key, x, y, glyph, fill, opacity, size = 2) => node("text", {
      key, x, y: y + size * 0.34, textAnchor: "middle", fill, opacity, style: { fontFamily: MONO, fontWeight: 700, fontSize: size },
    }, glyph);
    const map = cells.map((cell, i) => {
      const known = win > 0 ? 1 : cell.seen <= t ? 1 : 0;
      if (!known) return null;
      const near = clamp(1.25 - Math.hypot(px - cell.cx, py - cell.cy) / 6.5);
      const wave = clamp(1 - Math.abs(Math.hypot(cell.cx - 16, cell.cy - 16) - (p - TAKEN) * 160) / 3) * (p > TAKEN ? 1 : 0);
      const wall = cell.glyph === "#";
      return text(i, cell.cx, cell.cy, cell.glyph, wave > 0.2 ? GOLD : wall ? CREAM : MUTED, dark * Math.max(wall ? 0.5 : 0.25, near * (wall ? 1 : 0.9), win * (wall ? 1 : 0.1), wave));
    });
    const said = p < 0.02 || p >= 0.94 ? "" : p < 0.13 ? "You enter the forge." : p < FIGHT ? `A ${FOE[1]} blocks the way!`
      : p < WON ? ["You miss.", `The ${FOE[1]} bites.`, `You slay the ${FOE[1]}!`][clamp(blows, 0, 2)] : p < TAKEN ? "Something glows ahead." : "You take the core!";
    return node(Base, {
      ...P,
      mark: markBox(M, [
        node("g", { key: "map" }, map),
        p < WON - 0.02 ? text("foe", foe[0], foe[1] - 1.7, FOE[0], blows >= 0 && lunge > 0.6 ? HOT : EMBER, clamp((p - 0.13) / 0.03), 2.4) : null,
        p < TAKEN ? text("core", 16, 16, "*", GOLD, (0.55 + 0.45 * Math.sin(TAU * p * 8)) * clamp(p / 0.05), 3.4)
          : node("polygon", { key: "core", points: CORE, fill: GOLD, opacity: dark, transform: `translate(16 16) scale(${1 + 0.8 * (1 - win)}) translate(-16 -16)` }),
        p < TAKEN ? text("you", px, py - lunge * 0.8, "@", HOT, clamp(p / 0.02), 2.6) : null,
      ], said ? caption(M, 1.0, 28 * S, CREAM, said, { fontWeight: 500 }) : null),
      word: node(Wordmark, {
        S, font, iColor: win > 0 && dark > 0.5 ? GOLD : MUTED, showNext,
        iGlow: `0 0 ${0.35 * font * win * dark}px ${GOLD}`,
        letterStyle: (i) => ({ opacity: mix(0.3, 1, smooth(p, TAKEN + 0.015 * i, TAKEN + 0.05 + 0.015 * i) * dark) }),
        tag: { fill: t * dark, chip: { opacity: mix(0.4, 1, win * dark) } },
      }),
    });
  }

  // ---------- Runner: the mark rolls along, hexagon that it is, and jumps what comes
  const STEPS = 12;
  const HURDLES = [3, 9].map((at, i) => ({ at, kind: ["spikes", "crate", "pit"][Math.floor(rnd(i, 60) * 3)] }));
  function Runner(P) {
    const { p, S, w, h, horizontal, showNext } = P;
    const { M, font } = sizes(S, horizontal);
    // One step is one side of the hexagon laid down, a sixth of a turn.
    const side = (13 / 32) * M;
    const s = p * STEPS;
    const jump = HURDLES.map(({ at }) => clamp((s - at + 1) / 2)).find((u) => u > 0 && u < 1) ?? 0;
    const rest = side * Math.cos(Math.PI / 6);
    const lift = jump > 0 ? 4 * jump * (1 - jump) * M * 0.52 : side * Math.cos(Math.PI / 6 - frac(s) * Math.PI / 3) - rest;
    const middle = horizontal ? h / 2 : h / 2 - (64 * S + 1.6 * font) / 2;
    const ground = middle + rest + 0.025 * M;
    // The mark's own place on the screen, as the row around it is centered.
    const wordW = 4.55 * font;
    const markX = horizontal ? w / 2 - (M + 76 * S + wordW) / 2 + M / 2 : w / 2;
    const reach = Math.ceil(w / (STEPS * side)) + 1;
    const copies = Array.from({ length: 2 * reach + 1 }, (_, i) => (i - reach) * STEPS);
    const px = Math.max(1, 3 * S);
    const things = copies.flatMap((lap) => HURDLES.map(({ at, kind }) => {
      const x = markX + (at + lap - s) * side;
      if (x < -200 * S || x > w + 200 * S) return null;
      const u = 44 * S;
      const key = `${lap}-${at}`;
      if (kind === "pit") return node("g", { key }, node("rect", { x: x - u * 1.5, y: ground - px, width: u * 3, height: h, fill: "#090c11" }),
        node("rect", { x: x - u * 1.5 - px, y: ground, width: px, height: u * 1.6, fill: MUTED }), node("rect", { x: x + u * 1.5, y: ground, width: px, height: u * 1.6, fill: MUTED }));
      if (kind === "crate") return node("g", { key }, node("rect", { x: x - u / 2, y: ground - u, width: u, height: u, fill: PANEL, stroke: EMBER, strokeWidth: px }),
        node("path", { d: `M${x - u / 2},${ground - u} l${u},${u} m0,${-u} l${-u},${u}`, stroke: EMBER, strokeWidth: px }));
      return node("polygon", { key, points: [-1.2, -0.8, -0.4, 0, 0.4, 0.8, 1.2].map((k, i) => `${x + k * u},${ground - (i % 2 ? u : 0)}`).join(" "), fill: EMBER });
    }));
    // Three coins over each jump, taken as it passes through them.
    const coins = copies.flatMap((lap) => HURDLES.flatMap(({ at }) => [-0.55, 0, 0.55].map((k) => {
      const away = at + k + lap - s;
      const u = clamp(-away / 0.5);
      const x = markX + Math.max(0, away) * side;
      if (u >= 1 || x > w + 60 * S || (away < 0 && away < -0.5)) return null;
      const arc = 4 * ((k + 1) / 2) * (1 - (k + 1) / 2) * M * 0.52;
      const r = 13 * S;
      return node("ellipse", { key: `${lap}-${at}-${k}`, cx: x, cy: ground - rest - arc - u * M * 0.45, rx: r * Math.max(0.15, Math.abs(Math.cos(TAU * (p * 4 + k)))), ry: r, fill: GOLD,
        // Beside the mark they appear once clear of the letters.
        opacity: (1 - u) * (horizontal ? clamp((markX + M / 2 + 76 * S - x) / (60 * S)) : 1) });
    })));
    const taken = HURDLES.flatMap(({ at }) => [-0.55, 0, 0.55].map((k) => at + k)).filter((at) => s >= at).length;
    // Hills behind, each layer a whole number of its own hills every loop.
    const hills = (width, rise, laps, fill) => {
      const shift = frac(p * laps) * width;
      const n = Math.ceil(w / width) + 2;
      return node("g", { key: laps }, Array.from({ length: n }, (_, i) => {
        const x = i * width - shift;
        return node("polygon", { key: i, points: `${x - width * 0.7},${ground} ${x - width * 0.18},${ground - rise} ${x + width * 0.18},${ground - rise} ${x + width * 0.7},${ground}`, fill });
      }));
    };
    const dashes = Array.from({ length: Math.ceil(w / side) + 2 }, (_, i) => {
      const x = i * side - frac(s) * side + ((markX % side) - side);
      return node("rect", { key: i, x, y: ground + 26 * S, width: side * 0.4, height: px, fill: LINE });
    });
    return node("div", { style: { position: "absolute", inset: 0, background: INK } },
      node("svg", { width: w, height: h, viewBox: `0 0 ${w} ${h}`, fill: "none", style: { position: "absolute", inset: 0 } },
        hills(620 * S, 300 * S, 1, "#10151c"), hills(400 * S, 150 * S, 2, PANEL),
        node("rect", { x: 0, y: ground, width: w, height: h, fill: "#0b0f14" }),
        dashes, node("rect", { x: 0, y: ground, width: w, height: px, fill: MUTED }), things, coins),
      node(Base, {
        ...P,
        layout: { bare: true },
        mark: markBox(M, null, node("div", { style: { position: "absolute", inset: 0, transform: `translateY(${-lift}px) rotate(${30 + s * 60}deg)` } }, node(Logo, { M }))),
        word: node("div", { style: { transform: horizontal ? `translateY(${-0.42 * font}px)` : `translateY(${0.3 * font}px)` } }, node(Wordmark, {
          S, font, iColor: GOLD, showNext,
          // Beside it, each letter hops as the hurdle comes by underneath.
          letterStyle: (i) => {
            if (!horizontal) return {};
            const x = markX + M / 2 + 76 * S + (i + 0.5) * (wordW / 6);
            const near = Math.max(0, ...copies.flatMap((lap) => HURDLES.map(({ at }) => 1 - Math.abs(markX + (at + lap - s) * side - x) / (110 * S))));
            return near > 0 ? { transform: `translateY(${-0.22 * font * Math.sin((Math.PI / 2) * near)}px)` } : {};
          },
          tag: { fill: taken / 6 },
        })),
      }));
  }

  const CONCEPTS = {
    forge: Forge,
    blueprint: Blueprint,
    pixel: Pixel,
    cube: Cube,
    arcade: Arcade,
    diorama: Diorama,
    boss: Boss,
    loot: Loot,
    puzzle: Puzzle,
    achievement: Achievement,
    levelup: LevelUp,
    fog: Fog,
    speedrun: Speedrun,
    torch: Torch,
    d20: D20,
    rhythm: Rhythm,
    snake: Snake,
    fishing: Fishing,
    roguelike: Roguelike,
    runner: Runner
  };
