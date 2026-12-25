import "@fontsource-variable/geist";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { applyLook, readLook } from "./look";
import "./style.css";

applyLook(readLook()); // before the first paint, so a dark window never flashes white
createRoot(document.getElementById("root")!).render(<App />);
