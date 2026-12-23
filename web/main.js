import init from "./pkg/viewwire_web.js";
init().catch((error) => {
  document.getElementById("viewwire-status").textContent = `Failed to start: ${error}`;
});
