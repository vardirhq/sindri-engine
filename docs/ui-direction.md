# UI direction: web-grade, and better than the engines people know

Sindri's UI should be the best game UI system available: better than
Unity's and better than Godot's, and designed the way a web page is designed.
Someone who has styled a website should sit down with Weave and already know
most of it. This page is the contract for getting there: what "better" means,
the principles that decide trade-offs, and the order of the work. It moves
with the implementation, a step at a time.

## Where the others are

| | Unity uGUI | Unity UI Toolkit | Godot | Sindri target |
| --- | --- | --- | --- | --- |
| Structure | GameObjects with RectTransforms | UXML documents | Control nodes | Scene entities (the DOM), markup later |
| Styling | Per object, in the inspector | USS, a subset of CSS | Theme resources, no stylesheets | Weave: CSS as people know it |
| Layout | Anchors and layout groups | Flexbox (Yoga) | Containers | Flexbox and grid, CSS semantics |
| States | Per-component transitions | Some pseudo-classes | Theme overrides per state | `:hover`, `:active`, `:focus`, `:disabled`, `:checked` |
| Animation | Animator or tweens | USS transitions | AnimationPlayer or tweens | `transition` and `@keyframes` |
| Inspecting a live UI | Hierarchy and inspector | UI Toolkit debugger | Remote scene tree | Devtools: box model, computed styles, which rule won |
| Responsive | Canvas scaler | Limited | Stretch modes | Media queries, viewport presets, safe areas |
| Data | Scripts write values | Recent binding system | Scripts write values | Bindings in the stylesheet or scene, no script needed |

Neither engine lets a web designer work the way they already work. UI Toolkit
comes closest and stops at a subset, with tooling that makes iteration slow.
Godot has no stylesheets at all. Sindri already has the right shape: Weave is
a stylesheet language over the scene. The work is to make it complete and to
build the tools around it.

## Principles

- **CSS semantics, not CSS-flavoured.** When Weave has a feature CSS has, it
  behaves as CSS does: the cascade, specificity, inheritance, `var()`, media
  queries, the box model, flexbox. A difference is a bug unless this page
  says why.
- **The scene is the DOM.** UI structure is scene entities, so the hierarchy,
  inspector, prefabs, Decay and the editor all work on UI without learning
  a second model. A markup file comes later as another way to write the same
  tree, not a replacement.
- **Presentation is resolved, not stored.** Weave never mutates the authored
  scene; it resolves a presentation for a viewport and a set of states. What
  is saved is what was authored.
- **Tools are part of the feature.** A property nobody can see the effect of
  is not finished. The editor shows which rule set a value, and lets a value
  be changed where it is shown.
- **Every step is proven.** A UI feature example grows with this plan: a
  settings screen, an inventory and dialogs, responsive and keyboard
  navigable. Nothing is marked done that the example does not use.

## The plan

Each step is its own pull request. A step is checked here when it has landed.

1. **CSS core.**
   - [x] Selectors as in CSS: element names (`text`, `button`), IDs, classes,
     `*`, compounds (`button.primary:hover`), descendant and child
     combinators, lists, and CSS specificity.
   - [x] Inheritance of text properties; `inherit`, `initial`, `unset`.
   - [x] Custom properties and `var()` with fallbacks.
   - [x] Media queries with `and`, commas, nesting, and height conditions.
   - [x] State pseudo-classes: `:disabled` and `:checked` from the entity's
     own data everywhere, and `:hover`, `:active`, `:focus` wherever a host
     passes input state in.
   - [x] A live presentation layer in every host (editor Play, native,
     browser) that resolves each frame with pointer state and hit-tests the
     presented geometry, so `:hover` and `:active` work in the running game.
   - [x] `transition`.
   - [ ] `@keyframes`.
   - [x] The box model's spacing: margin and padding per side, as a
     `sindri.ui.box` component the layout engine itself honours.
   - [x] `box-shadow`: offset, blur, spread and colour.
   - [x] Borders as CSS has them: `border`, `border-top` and the rest,
     per-side widths, colours and styles, drawn inside the edge and taking
     room in the box model, in pixels that a layout does not scale.
   - [ ] Negative margins, and more than one shadow.
   - [x] CSS's initial values where they differ from the components' own:
     `display: flex` makes a row that stretches with no gap, a text's
     `line-height` is `normal` (the font's own metrics), and a scene's
     `auto` size gives way to a size the stylesheet sets.
   - [x] Percentage sizes resolved by the layout against the parent's final
     content box, and left alone by `stretch`, as CSS's definite sizes are.
   - [x] Every CSS colour spelling (`rgb()`, `hsl()`, named colours), and
     `linear-gradient()` and `radial-gradient()` backgrounds of up to three
     stops, interpolated in sRGB as browsers do.
   - [x] `@font-face` and `font-family`, any numeric `font-weight`, and type
     selectors for the markup element an entity was written as
     (`weave.style` `element`).
   - [x] A shorthand written with `var()` takes part in the cascade
     longhand by longhand, so a stronger rule's `border-color` still wins
     over a weaker rule's `border`.
   - [x] Flexbox: wrap, grow, shrink, basis, order, `align-self`, stretch,
     `space-around` and `space-evenly`, min/max limits, and layouts that
     size to their content with `width: auto`. Layout decides sizes as well
     as places, and what is drawn and clicked uses them.
   - [x] Intrinsic sizing from text: a label measured by its font, so text
     can size a button and be the minimum a flex item shrinks to.
   - [x] Text wrapping to the width a layout gave it, and as tall as the
     lines it wraps into.
   - [ ] Wrapped text's smallest width (its longest word) as a flex item's
     minimum.
   - [x] Grid layout: fixed, `auto` and `fr` tracks with `repeat()`,
     explicit and automatic placement with spans, implicit tracks, gaps, and
     item alignment in the cell.
   - [x] `grid-auto-rows` and `grid-auto-columns`.
   - [ ] Grid's `minmax()`, named lines and areas, `auto-fill`, dense
     packing, and spanning items sizing the tracks they cross.
   - [x] The interface composited in sRGB, as a browser composites a page:
     each host hands the frame its target without the encode
     (`FrameTarget::overlay`), and translucent panels, shadows and glyph
     edges blend as they do in the design they were copied from. Box edges
     on whole pixels, text baselines placed and snapped as Blink places
     them, line heights from whole-pixel font metrics, and shapes and
     glyphs antialiased over one pixel rather than two. The mobile host
     still composites in linear.
   - [ ] `overflow: hidden` clipping to a rounded box, `opacity` and
     `filter`.
   - [x] `calc()`, `:not()`, `:is()`, `:where()`, `:root`, `:first-child`,
     `:nth-child()` and the other structural pseudo-classes, and the `+` and
     `~` sibling combinators.
   - [x] `min()`, `max()` and `clamp()`.
   - [ ] Attribute selectors and `-of-type`.
2. **Devtools in the editor.** Pick any UI element to see its box model,
   computed style, and every rule that matched with the overridden ones
   struck through; edit a value in place and write it to the stylesheet;
   preview at phone, tablet and desktop sizes with safe areas; hot reload
   into the running game.
   - [x] The inspector's Styles section: the box model as drawn, every
     matched rule strongest first with its `file:line`, overridden
     declarations struck through, and the computed values and variables, at
     the size the scene is presented at.
   - [x] Hot reload of a saved stylesheet, and named device sizes for the
     Game view (both already there).
   - [x] Edit a value in the Styles section and write it to the stylesheet:
     only the value changes in the file, comments and spacing kept, and the
     styles reload from it (`weave::set_declaration`).
   - [x] Pick an element by clicking it in the running game: the Game view's
     Pick toggle selects the frontmost element under the next click.
3. **Widgets.** Toggle and checkbox, radio, dropdown, text input, scroll view,
   tabs, dialog, tooltip, progress, all styled by Weave and scriptable from
   Decay. Focus navigation by keyboard and gamepad.
   - [x] Toggle and checkbox (`sindri.ui.toggle`), with `:checked`.
   - [x] Single-line text input (`sindri.ui.text_input`): Unicode, a caret
     and selection, clipboard, Enter to submit, Escape to let go, keys held
     back from gameplay while editing; IME, paste and a phone's keyboard in a
     browser through a hidden textarea. Multi-line and word-wise movement
     remain.
   - [x] Vertical scroll region (`sindri.ui.scroll`): wheel, drag and finger,
     clamped to its laid-out content, clipping drawing and hit-testing.
     Horizontal scrolling, scrollbars and momentum remain.
   - [x] Radio groups (toggles with a `group`) and dropdowns
     (`sindri.ui.dropdown` with `sindri.ui.option` rows), with `:open`.
   - [x] Focus by Tab in document order, by the arrows and a pad's d-pad
     toward the nearest control, scrolled into view. The stick and
     per-player focus remain.
   - [ ] Tabs, dialog, tooltip, progress.
   `examples/ui` exercises each shipped widget on its own; Orbital Last
   Stand's callsign, compact-HUD switch and pause manual prove them in a
   game.
4. **Data binding.** A label, a fill or a list bound to game data in the
   scene or stylesheet, so Decay is for behaviour rather than for copying
   numbers into labels.
5. **Text.** Rich text inside a string (colour, weight, inline icons) and
   world-space text for damage numbers and name plates.
6. **Components.** A styled piece of UI defined once and reused, with slots,
   like a web component or a prefab.
7. **Markup.** Real HTML for UI structure, loading into the same entities,
   for people and tools that would rather write the tree as text.
   - [x] `sindri import html`: a page's markup as a scene, its CSS as written
     as the stylesheet, with the browser's defaults beside it, and every
     element within a pixel of Chromium's layout for the fixture page.
   - [ ] Re-importing that keeps what the scene added, form controls and
     images, and text that flows around inline elements.

## Where this lives

- `weave/`: the language. Selectors, the cascade, media queries, variables.
  Independent of Sindri; it decides which declarations win for an element.
- `crates/sindri-weave`: the bridge. Builds the element tree from the scene,
  runs the cascade, and turns declarations into Sindri UI data.
- `crates/sindri-scene/src/screen_ui`: layout, hit-testing and widgets.
- [`weave.md`](weave.md) and [`weave-reference.md`](weave-reference.md): the
  language as it is today.
