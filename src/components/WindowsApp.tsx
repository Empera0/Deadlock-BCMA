import { useEffect, useState } from "react";
import { t } from "../i18n";
import { marked } from "./marked";
import Overlay from "./Overlay";

const RELEASES = "https://github.com/Empera0/Deadlock-BCMA/releases/latest";

/** The setup file of a version, as GitHub has it. */
interface Setup {
  name: string;
  browser_download_url: string;
}

/** Whether the app runs on this computer. */
export const onWindows = () => navigator.userAgent.includes("Windows");

let asked: Promise<Setup | undefined> | undefined;

/** The newest version's setup file, asked once a visit. Nothing when GitHub doesn't answer. */
const newest = () =>
  (asked ??= fetch("https://api.github.com/repos/Empera0/Deadlock-BCMA/releases/latest")
    .then((answer) => answer.json())
    .then(({ assets }: { assets: Setup[] }) => assets.find(({ name }) => name.endsWith("-setup.exe")))
    .catch(() => undefined));

/** Downloads the setup of the newest version and says what to do with it. Where it can't run, or when GitHub didn't say
 *  where it is, this opens the page it is on. */
export function GetApp({ label }: { label: string }) {
  const [setup, setSetup] = useState<Setup>();
  const [started, setStarted] = useState(false);
  useEffect(() => {
    if (onWindows()) newest().then(setSetup);
  }, []);

  const openPage = () => window.open(RELEASES, "_blank", "noreferrer");
  const get = () => {
    if (!setup) return openPage();
    location.assign(setup.browser_download_url);
    setStarted(true);
  };
  return (
    <>
      <button className="primary get-app" onClick={get} title={t("Get the Windows app")}>
        <svg viewBox="0 0 24 24" width="14" height="14" aria-hidden="true">
          <path d="M12 3v12M6.5 10 12 15.5 17.5 10M4 20.5h16" fill="none" stroke="currentColor" strokeWidth="2" />
        </svg>
        <span>{label}</span>
      </button>
      {setup && started && (
        <Overlay onClose={() => setStarted(false)}>
          <div className="whats-new got-app" role="dialog" aria-label={t("Your download has started")}>
            <div className="whats-new-head">
              <b>{t("Your download has started")}</b>
              <button className="ghost small" onClick={() => setStarted(false)}>
                {t("Close")}
              </button>
            </div>
            <div className="whats-new-body">
              <ol>
                <li>{marked(t("When it's there, open `{file}`. If your browser warns you, keep the file.", { file: setup.name }))}</li>
                <li>
                  {marked(
                    t(
                      "If Windows says it protected your PC, click **More info**, then **Run anyway**. It only says that because the setup isn't signed with a paid certificate.",
                    ),
                  )}
                </li>
                <li>{t("Pick your language and finish. The app opens by itself, and keeps itself up to date from then on.")}</li>
              </ol>
              <button className="link" onClick={openPage}>
                {t("Nothing coming down? Open the download page.")}
              </button>
            </div>
          </div>
        </Overlay>
      )}
    </>
  );
}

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
        <GetApp label={t("Get the Windows app")} />
      </div>
    </section>
  );
}
