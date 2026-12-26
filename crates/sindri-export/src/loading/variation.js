
  // ---- What is different this time. ----
  //
  // Chosen once, when the page opens, so a concept seen again is not the same
  // four seconds again: the metal it is made of, a seed behind everything it
  // scatters, and what the bar says it is busy with. A loop is still a pure
  // function of its time -- none of this changes while the page is open,
  // except the words, which move on when a loop starts over.

  // Each is ember, orange, gold and white-gold, or what stands in for them.
  // The forge's own is the brand's, and is used half the time.
  const TINTS = {
    forge: [[74, 28, 14], [212, 84, 30], [240, 192, 80], [255, 244, 214]],
    frost: [[16, 36, 74], [44, 112, 214], [116, 204, 242], [228, 247, 255]],
    verdant: [[12, 56, 40], [32, 148, 92], [132, 222, 122], [234, 255, 224]],
    arcane: [[48, 20, 84], [138, 70, 214], [204, 152, 250], [246, 234, 255]],
    rose: [[84, 18, 44], [214, 48, 96], [250, 144, 162], [255, 234, 234]],
  };
  const oneOf = (list) => list[Math.floor(Math.random() * list.length)];
  const TINT = TINTS[Math.random() < 0.5 ? "forge" : oneOf(Object.keys(TINTS).slice(1))];
  const SEED = Math.floor(Math.random() * 1000);

  // Short enough for the bar's width beside its percentage.
  const PHRASES = [
    "Stoking the forge", "Quenching the steel", "Sharpening pixels", "Waking the monsters",
    "Hiding the treasure", "Polishing the hexes", "Bribing the goblins", "Rolling initiative",
    "Untangling the wires", "Feeding the slimes", "Greasing the gears", "Lighting the torches",
    "Counting polygons", "Placing the traps", "Tuning the lute", "Inflating the clouds",
    "Teaching bats to fly", "Filling the oceans", "Hammering out bugs", "Sweeping the dungeon",
  ];
  const labelAt = (elapsed) => PHRASES[(SEED + Math.floor(elapsed / LOOP_MS)) % PHRASES.length];
