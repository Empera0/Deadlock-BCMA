import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { LiveProvider } from "./liveMatch";
import { LOCALE } from "./i18n";
import { applyLook } from "./settings";
import "@fontsource-variable/inter";
import "@fontsource/barlow-condensed/600.css";
import "@fontsource/barlow-condensed/700.css";
import "@fontsource/sofia-sans-condensed/cyrillic-600.css";
import "@fontsource/sofia-sans-condensed/cyrillic-700.css";
import "@fontsource/zilla-slab/700.css";
import "@fontsource/roboto-slab/cyrillic-700.css";
import "@fontsource/alfa-slab-one/400.css";
import "@fontsource/fraunces/800.css";
import "@fontsource/big-shoulders-stencil-display/800.css";
import "./styles.css";

document.documentElement.lang = LOCALE;
applyLook();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <LiveProvider>
      <App />
    </LiveProvider>
  </React.StrictMode>,
);
