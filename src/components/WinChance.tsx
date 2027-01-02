import { KeyboardEvent, PointerEvent, useId, useState } from "react";
import { fmt, MatchPlayer, MatchReport, WinMoment } from "../api";
import { usePhone } from "../phone";
import { bracketed, COLON, COMMA, percent, t } from "../i18n";
import { clock, PAD, useTimes } from "./MatchCharts";

const TEAM_NAME = ["Hidden King", "Archmother"].map((x) => t(x));
const TEAM_COLOR = ["#f2b84b", "#4fc3f7"];
const H = 250;
/** Moments listed: the ones that moved the chance the most. */
const LISTED = 6;
/** The number of a moment is this far from the line. */
const AWAY = 17;

/** What one team got in a moment: the enemies that died, the buildings that fell and the mid boss. */
function Gains({ report, moment, team, players }: { report: MatchReport; moment: WinMoment; team: number; players: Map<number, MatchPlayer> }) {
  const dead = moment.deaths[1 - team].map((slot) => players.get(slot)).filter((p) => p !== undefined);
  const things = moment.objectives
    .map((i) => report.objectives[i])
    .filter((o) => o.team !== team)
    .map((o) => o.name + (o.lane ? bracketed(o.lane) : ""));
  if (moment.boss !== null && report.mid_boss[moment.boss].team_claimed === team) things.push(t("Mid boss"));
  if (!dead.length && !things.length) return null;
  return (
    <>
      <span className="chance-dead">
        {dead.map((p, i) => (
          <img key={i} src={p.hero_icon} alt={p.hero_name} title={t("{hero} died", { hero: p.hero_name })} loading="lazy" />
        ))}
      </span>
      {things.join(COMMA)}
    </>
  );
}

/** How likely a team was to win through the match, and the moments that moved it the most. */
export default function WinChance({ report, team, own, onWatch }: { report: MatchReport; team: number; own: boolean; onWatch: (time: number) => void }) {
  const [hover, setHover] = useState<number | null>(null);
  const [lit, setLit] = useState<number | null>(null);
  const clip = useId();
  const phone = usePhone();
  const { W, minutes } = useTimes(report.duration_s);
  const chance = report.chance;
  if (!chance) return null;
  const players = new Map(report.players.map((p) => [p.slot, p]));
  const of = (first: number) => (team === 0 ? first : 100 - first);
  const names = [own ? t("Your team") : TEAM_NAME[team], own ? t("Enemy team") : TEAM_NAME[1 - team]];
  const x = (time: number) => PAD.left + (time / Math.max(report.duration_s, 1)) * (W - PAD.left - PAD.right);
  const y = (v: number) => PAD.top + (1 - v / 100) * (H - PAD.top - PAD.bottom);
  const points = chance.points.map((p) => ({ time: p.time, chance: of(p.chance) }));
  const line = points.map((p, i) => `${i ? "L" : "M"}${x(p.time).toFixed(1)},${y(p.chance).toFixed(1)}`).join("");
  const area = `${line}L${x(report.duration_s).toFixed(1)},${y(50)}L${x(0)},${y(50)}Z`;
  const listed = chance.moments.slice(0, LISTED).sort((a, b) => a.start - b.start);
  const change = (m: WinMoment) => of(m.after) - of(m.before);

  // The numbers sit above a rise and below a fall. Where another number already is they move on, and to the left at
  // the chart's edge.
  const marks: { x: number; y: number }[] = [];
  for (const m of listed) {
    const up = change(m) > 0 ? -1 : 1;
    const [top, bottom] = [PAD.top + 9, H - PAD.bottom - 9];
    const at = { x: x(m.end), y: Math.max(top, Math.min(bottom, y(of(m.after)) + up * AWAY)) };
    while (marks.some((o) => Math.abs(o.x - at.x) < 20 && Math.abs(o.y - at.y) < 20)) {
      if (at.y + up * 20 < top || at.y + up * 20 > bottom) at.x -= 20;
      else at.y += up * 20;
    }
    marks.push(at);
  }

  const point = (e: PointerEvent<SVGSVGElement>) => {
    const box = e.currentTarget.getBoundingClientRect();
    const time = ((((e.clientX - box.left) / box.width) * W - PAD.left) / (W - PAD.left - PAD.right)) * report.duration_s;
    setHover(points.reduce((best, p, i) => (Math.abs(p.time - time) < Math.abs(points[best].time - time) ? i : best), 0));
  };
  const keys = (e: KeyboardEvent) => {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (!step) return;
    e.preventDefault();
    setHover((h) => Math.max(0, Math.min(points.length - 1, (h ?? 0) + step)));
  };
  const title = (m: WinMoment) => {
    const fight = m.fight !== null ? report.fights[m.fight] : null;
    if (fight) return t("Team fight, {a} v {b}", { a: fight.sides[team].present.length, b: fight.sides[1 - team].present.length });
    if (m.boss !== null) return t("Mid boss");
    return m.deaths[0].length + m.deaths[1].length > 0 ? t("Kills") : t("Objectives");
  };
  const now = hover !== null ? points[hover] : null;
  const during = now && chance.moments.find((m) => now.time >= m.start - 5 && now.time <= m.end + 5);

  return (
    <div className="group chance">
      <h3>{t("Chance to win")}</h3>
      <div className="muted">
        {t("How likely each team was to win at every moment, going by the souls, the buildings, who was dead and the rejuvenator. It comes from {n} other matches: of the teams it gives {p}, about {k} in 100 win. It doesn't know the heroes or the players.", { n: fmt(chance.matches, 0), p: percent(70), k: 70 })}
      </div>
      <div className="chart">
        <svg
          viewBox={`0 0 ${W} ${H}`}
          role="img"
          aria-label={t("Chance to win")}
          tabIndex={0}
          onKeyDown={keys}
          onPointerMove={point}
          onPointerDown={point}
          // A finger leaves as soon as it is lifted: what it pointed at stays.
          onPointerLeave={(e) => e.pointerType === "mouse" && setHover(null)}
          // Only the keyboard needs the frame around it.
          onMouseDown={(e) => e.preventDefault()}
        >
          <defs>
            <clipPath id={clip + "a"}>
              <rect x={0} y={0} width={W} height={y(50)} />
            </clipPath>
            <clipPath id={clip + "b"}>
              <rect x={0} y={y(50)} width={W} height={H - y(50)} />
            </clipPath>
          </defs>
          {[0, 25, 75, 100].map((v) => (
            <line key={v} className="chart-grid" x1={PAD.left} x2={W - PAD.right} y1={y(v)} y2={y(v)} />
          ))}
          <path d={area} fill={TEAM_COLOR[team]} opacity={0.28} clipPath={`url(#${clip}a)`} />
          <path d={area} fill={TEAM_COLOR[1 - team]} opacity={0.28} clipPath={`url(#${clip}b)`} />
          <line className="chart-zero" x1={PAD.left} x2={W - PAD.right} y1={y(50)} y2={y(50)} />
          {[0, 50, 100].map((v) => (
            <text key={v} className="chart-label" x={PAD.left - 8} y={y(v) + 4} textAnchor="end">
              {percent(v)}
            </text>
          ))}
          {minutes.map((m) => (
            <text key={m} className="chart-label" x={x(m)} y={H - 8} textAnchor="middle">
              {clock(m)}
            </text>
          ))}
          <text className="chart-label" x={PAD.left + 6} y={y(100) + 16}>
            {names[0]}
          </text>
          <text className="chart-label" x={PAD.left + 6} y={y(0) - 7}>
            {names[1]}
          </text>
          {lit !== null && <rect className="chance-lit" x={x(listed[lit].start)} width={Math.max(3, x(listed[lit].end) - x(listed[lit].start))} y={PAD.top} height={H - PAD.top - PAD.bottom} />}
          <path className="chance-line" d={line} />
          {listed.map((m, i) => (
            <g key={m.start} className={"chance-mark" + (lit === i ? " on" : "")} onPointerEnter={() => setLit(i)} onPointerLeave={() => setLit(null)}>
              <rect x={marks[i].x - 9} y={marks[i].y - 9} width={18} height={18} />
              <text x={marks[i].x} y={marks[i].y + 4} textAnchor="middle">
                {i + 1}
              </text>
            </g>
          ))}
          {now && (
            <>
              <line className="chart-cursor" x1={x(now.time)} x2={x(now.time)} y1={PAD.top} y2={H - PAD.bottom} />
              <circle cx={x(now.time)} cy={y(now.chance)} r={4.5} fill={TEAM_COLOR[now.chance >= 50 ? team : 1 - team]} stroke="var(--panel)" strokeWidth={2} />
            </>
          )}
        </svg>
        {now && (
          <div className={"chance-tip" + (x(now.time) > W * (phone ? 0.5 : 0.75) ? " left" : "") + (now.chance >= 50 ? " low" : "")} style={{ left: `${(x(now.time) / W) * 100}%` }}>
            <b>{percent(Math.round(now.chance))}</b> {names[0]}
            <small>
              {clock(now.time)}
              {during && ` · ${title(during)}`}
            </small>
          </div>
        )}
      </div>
      {listed.length > 0 && (
        <>
          <h4>{t("What moved it the most")}</h4>
          <div className="chance-moments">
            {listed.map((m, i) => {
              const [gained, lost] = [team, 1 - team].map((side) => ({ side, any: m.deaths[1 - side].length > 0 || m.objectives.some((o) => report.objectives[o].team !== side) || (m.boss !== null && report.mid_boss[m.boss].team_claimed === side) }));
              return (
                <button key={m.start} className={lit === i ? "on" : ""} title={t("Watch it in the replay")} onClick={() => onWatch(m.start)} onPointerEnter={() => setLit(i)} onPointerLeave={() => setLit(null)}>
                  <i>{i + 1}</i>
                  <span className="chance-time">{clock(m.start)}</span>
                  <span className="chance-what">
                    <strong>{title(m)}</strong>
                    {[gained, lost].map(
                      ({ side, any }) =>
                        any && (
                          <span key={side}>
                            <small>{(!own ? t("{team} got", { team: TEAM_NAME[side] }) : side === team ? t("You got") : t("They got")) + COLON}</small>
                            <Gains report={report} moment={m} team={side} players={players} />
                          </span>
                        ),
                    )}
                  </span>
                  <span className={"chance-change " + (change(m) > 0 ? "good" : "bad")}>
                    {percent(Math.round(of(m.before)))} → <b>{percent(Math.round(of(m.after)))}</b>
                  </span>
                </button>
              );
            })}
          </div>
        </>
      )}
    </div>
  );
}
