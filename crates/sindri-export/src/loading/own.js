// What a project's own loading screen says to the page that shows it. Defined
// before the screen, so a script inside it can call this as it is parsed.
//
// `hold()` keeps the screen up once the game is ready, for a fire to catch or
// a key to be pressed, and `done()` lets it go. A screen that calls neither is
// gone the moment the game is on screen.
window.sindriLoading = {
  held: false,
  hold() { this.held = true; },
  done() {
    this.held = false;
    dispatchEvent(new Event("sindri:loading-done"));
  },
};
