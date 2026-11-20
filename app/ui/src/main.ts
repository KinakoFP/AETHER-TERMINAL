import "@xterm/xterm/css/xterm.css";
import "./styles.css";
import { App } from "./app";

const app = new App();
app.init().catch((e) => {
  const msg = document.createElement("pre");
  msg.className = "fatal";
  msg.textContent = `Aether n'a pas pu démarrer :\n${e instanceof Error ? e.stack ?? e.message : String(e)}`;
  document.body.append(msg);
});
