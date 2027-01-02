import { useState } from "react";
import { WEB } from "#platform";
import { api, MatchReport } from "../api";
import { t } from "../i18n";
import { matchCard } from "../matchCard";
import { matchLink } from "../share";

interface Props {
  report: MatchReport;
  /** The player the link opens the match on. */
  slot?: number;
  /** The player the picture is of. A Street Brawl match has no picture. */
  picture?: number;
}

/** Copies a link that opens the match's analysis in any browser, or a picture of a player's match to paste in a chat.
 *  The picture is saved when the clipboard is not allowed. */
export default function MatchShare({ report, slot, picture }: Props) {
  const [note, setNote] = useState("");
  /** The link to copy by hand, where the app may not copy it. */
  const [link, setLink] = useState("");
  const share = async () => {
    setLink("");
    const text = matchLink(report.match_id, slot);
    try {
      await navigator.clipboard.writeText(text);
      setNote(t("Link copied. Send it to anyone"));
    } catch {
      setLink(text);
      setNote(t("Copy the link from the field"));
    }
    // The browser version has the match from the statistics service. The app may have it from this computer alone.
    if (WEB) return;
    const open = await api.openToOthers(report.match_id).catch(() => true);
    if (!open) setNote(t("The link won't open for others yet. The statistics service doesn't have this match."));
  };
  const hero = report.players.find((p) => p.slot === picture)?.hero_name ?? "";
  const draw = async () => {
    if (picture === undefined) return;
    setLink("");
    setNote(t("Working…"));
    try {
      const blob = await matchCard(report, picture, matchLink(report.match_id, picture));
      try {
        await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
        setNote(t("Match picture copied. Paste it into any chat"));
      } catch {
        const a = document.createElement("a");
        a.href = URL.createObjectURL(blob);
        a.download = `${report.match_id} ${hero}.png`;
        a.click();
        setNote(t("Match picture saved"));
      }
    } catch (e) {
      setNote(e instanceof Error ? e.message : String(e));
    }
  };
  return (
    <span className="match-share">
      <button className="ghost small" onClick={share} title={t("Copy a link to this analysis. It opens in any browser, with nothing to install.")}>
        {t("Share")}
      </button>
      {picture !== undefined && (
        <button className="ghost small" onClick={draw} title={t("Copy {hero}'s match as a picture: the result, numbers, items and lessons", { hero })}>
          {t("Picture")}
        </button>
      )}
      {link && <input className="share-code" value={link} readOnly onFocus={(e) => e.target.select()} autoFocus />}
      {note && <small className="muted">{note}</small>}
    </span>
  );
}
