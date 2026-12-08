// The Weave showcase: a Chrome/Sindri comparison per benchmark screen, from
// assets/weave/benchmark.json (written by scripts/browser/html-benchmark.mjs).
const FIXTURES = 'https://github.com/vardirhq/sindri-engine/blob/main/crates/sindri-cli/tests/fixtures/html';

function element(tag, attributes = {}, children = []) {
  const made = document.createElement(tag);
  for (const [name, value] of Object.entries(attributes)) {
    if (name === 'text') made.textContent = value;
    else made.setAttribute(name, value);
  }
  for (const child of children) made.append(child);
  return made;
}

function comparison(name, title) {
  const frame = element('div', { class: 'compare' });
  const range = element('input', {
    type: 'range', min: '0', max: '100', value: '50', step: '0.1',
    'aria-label': `${title}: Chrome on the left, Sindri on the right`,
  });
  frame.append(
    element('img', { src: `../assets/weave/${name}-chrome.png`, alt: `${title} drawn by Chrome`, width: '1280', height: '720', loading: 'lazy' }),
    element('img', { class: 'over', src: `../assets/weave/${name}-sindri.png`, alt: `${title} drawn by Sindri`, width: '1280', height: '720', loading: 'lazy' }),
    element('span', { class: 'tag left', text: 'Chrome' }),
    element('span', { class: 'tag right', text: 'Sindri' }),
    range,
    element('span', { class: 'handle', 'aria-hidden': 'true' }),
  );
  const cut = () => frame.style.setProperty('--cut', `${range.value}%`);
  range.addEventListener('input', cut);
  cut();
  return frame;
}

function score(label, value, full) {
  return element('span', full ? { class: 'full' } : {}, [`${label} `, element('b', { text: value })]);
}

async function show() {
  const holder = document.getElementById('screens');
  let results;
  try {
    const response = await fetch('../assets/weave/benchmark.json');
    results = await response.json();
  } catch {
    holder.append(element('p', { text: 'The benchmark results could not be loaded.' }));
    return;
  }
  // Best first: the closest match leads, the screen with the most gaps last.
  const screens = Object.entries(results).sort(([, a], [, b]) =>
    b.boxes[0] / b.boxes[1] - a.boxes[0] / a.boxes[1] || b.detail - a.detail);
  let landed = 0, boxes = 0, pixels = 0;
  for (const [name, result] of screens) {
    landed += result.boxes[0];
    boxes += result.boxes[1];
    pixels += result.pixels;
    const article = element('article', { class: 'weave-screen' }, [
      element('header', {}, [
        element('h3', { text: result.title }),
        element('a', { href: `${FIXTURES}/${name}/page.html`, text: 'The page as written ↗' }),
      ]),
      comparison(name, result.title),
      element('p', { class: 'scores' }, [
        score('Layout', `${result.boxes[0]}/${result.boxes[1]} within 1px`, result.boxes[0] === result.boxes[1]),
        score('Pixels', `${result.pixels.toFixed(1)}%`),
        score('Detail', `${result.detail.toFixed(1)}%`),
      ]),
    ]);
    if (result.gaps && result.gaps.length) {
      article.append(element('ul', { class: 'screen-gaps' },
        result.gaps.map((gap) => element('li', { text: `Gap: ${gap}` }))));
    }
    holder.append(article);
  }
  const set = (key, value) => { document.querySelector(`[data-total="${key}"]`).textContent = value; };
  set('screens', String(screens.length));
  set('boxes', `${landed}/${boxes}`);
  set('pixels', `${(pixels / Math.max(screens.length, 1)).toFixed(1)}%`);
}

show();
