# The HTML import benchmark

How closely Weave reproduces a browser, measured on whole game screens written
as ordinary HTML and CSS. Each screen is imported with `sindri import html`
exactly as written (its stylesheet is never edited to suit the engine), laid
out and drawn by Sindri, and compared with Chromium. A difference is fixed in
the engine, or noted as a gap until it is.

The results are published at `https://sindri.vardir.no/weave/`, with a
Chrome/Sindri comparison per screen.

## The screens

Each lives in `crates/sindri-cli/tests/fixtures/html/<screen>/`:

- `page.html`: the screen, with its CSS. Fonts load from `fonts/`, which the
  test, the recorder and the benchmark fill from `fixtures/causeway/assets/fonts`.
- `chromium-boxes.json`: where Chromium lays out every element with an id at
  1280×720, recorded by `fixtures/html/record.js`.
- `known-gaps.txt` (optional): what does not match yet, one per line with the
  reason after it: an element's id, or `line:N` for an import problem the
  importer reports at line N of the page.

Today: `inventory` (an RPG inventory with a grid, tabs and a detail panel),
`settings` (a settings menu with a sidebar grid, sliders, toggles and a
segmented choice) and `hud` (an action HUD placed with `position: absolute`,
gradient bars, a hotbar and a toast).

To add a screen, write `page.html` as you would for a browser, then record it:

```sh
cd crates/sindri-cli/tests/fixtures/html
NODE_PATH=$(npm root -g) node record.js <screen>
```

## The scores

- **Layout**: elements with an id within 1px of Chromium's box.
  `cargo test -p sindri-cli --test html_import` holds every screen to this.
  `known-gaps.txt` is a ratchet: anything off that it does not list fails,
  and so does anything it lists that now lands, so it only shrinks.
- **Pixels**: pixels whose every channel is within 24 of Chromium's.
- **Detail**: the same, counting only edge and text pixels (where either
  picture differs from its neighbours, widened by two pixels), so flat
  panels cannot pad it. For scale: Chromium against itself with one
  font-hinting setting changed scores 94.2%.

Pixels and detail need a GPU capture, so they are not part of the test
suite. To update them and the site's pictures:

```sh
cargo build --release -p sindri-cli
node scripts/browser/html-benchmark.mjs [target/release/sindri] [screen...]
```

It writes `site/weave/<screen>-chrome.png`, `<screen>-sindri.png` and
`benchmark.json`, which the Pages build publishes under `assets/weave/`.

## Known gaps

Found by the screens, or known, and each to be fixed in the engine:

- **Inline layout.** Text does not flow around an element inside it: a
  `<span>` in a line of text is laid out as a block of its own (the HUD's
  level badge).
- **Clipping.** `overflow: hidden` does not clip children yet.
- **Font-relative units.** `em` and `rem` are not read.
- **Images and form controls.** `<img>`, `<input>`, `<select>`,
  `<textarea>`, `<svg>` and `<canvas>` are reported and left out.
- **Containing blocks.** An `absolute` element is placed in its parent's
  padding box whether or not the parent is positioned.
- **Re-applied sizes.** Under `box-sizing: content-box`, a padding or border
  that changes on its own later (a hover state, say) does not re-grow a width
  set earlier.
- **Glyph edges.** Text is drawn from signed distance fields, not FreeType
  outlines, which leaves a faint difference along letter edges.
