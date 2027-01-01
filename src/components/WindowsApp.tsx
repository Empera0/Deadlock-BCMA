import { t } from "../i18n";

const DOWNLOAD = "https://github.com/Empera0/Deadlock-BCMA/releases/latest";

/** In the browser version: what only the Windows app can do, and where to get it. */
export default function WindowsApp() {
  return (
    <section className="group">
      <h3>{t("The Windows app")}</h3>
      <p className="muted">{t("A web page can't see your game. The Windows app can, and it has everything you find here too.")}</p>
      <ul className="windows-app">
        <li>{t("When your match starts, it shows both teams player by player, your lane and what to watch for on your hero.")}</li>
        <li>{t("It makes your build for that match on its own.")}</li>
        <li>{t("When the match ends, it tells you how it went and what cost you the most.")}</li>
      </ul>
      <div className="fields">
        <button onClick={() => window.open(DOWNLOAD, "_blank", "noreferrer")}>{t("Get the Windows app")}</button>
      </div>
    </section>
  );
}
