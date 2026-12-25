import { useEffect, useRef, useState } from "react";
import page from "../../../docs-internal/SPEED.md?raw";
import { language, t } from "../i18n";

const PANES = 24;
const source = "https://github.com/jasperdevs/odd-downloader/blob/main/docs-internal/SPEED.md";
const units = { ms: 1, s: 1000, min: 60_000 };

/** The first table of docs-internal/SPEED.md, so that a number is written down in one place. */
function measured() {
  const part = /<!-- speed -->([\s\S]*?)<!-- \/speed -->/.exec(page)![1];
  const [head, , ...rows] = part.split("\n").filter((line) => line.startsWith("|")).map((line) => line.split("|").slice(1, -1).map((cell) => cell.trim()));
  const runs = rows.map(([name, time]) => {
    const [count, unit] = time.split(" ");
    return { name, ms: Number(count) * units[unit as keyof typeof units] };
  });
  return { what: head[0], runs, how: part.split("\n").filter((line) => line.trim() && !line.startsWith("|")).join(" ").trim() };
}

const speed = measured();
/** What the app itself takes, in seconds. */
export const ours = speed.runs[0].ms / 1000;

const number = (count: number, digits: number) => count.toLocaleString(language, { minimumFractionDigits: digits, maximumFractionDigits: digits });
const say = (ms: number) => (ms < 100 ? `${number(ms, 0)} ms` : `${number(ms / 1000, 2)} s`);

/** Plays measured times against each other, as long as they really took. */
export default function Race() {
  const place = useRef<HTMLElement>(null);
  const [still] = useState(() => matchMedia("(prefers-reduced-motion: reduce)").matches);
  const [round, setRound] = useState(0);
  const [now, setNow] = useState(Infinity);
  const longest = Math.max(...speed.runs.map((run) => run.ms));
  // Nobody sees 20 ms, and nobody waits for 3 minutes. Then it runs at another speed, and says so.
  const factor = longest > 10_000 ? 10 ** Math.ceil(Math.log10(longest / 10_000)) : longest < 500 ? 1 / 10 ** Math.ceil(Math.log10(500 / longest)) : 1;

  useEffect(() => {
    if (still) return;
    let frame = 0, start = 0;
    const step = (time: number) => {
      start ||= time;
      const at = (time - start) * factor;
      setNow(at < longest ? at : Infinity);
      if (at < longest) frame = requestAnimationFrame(step);
    };
    const watch = new IntersectionObserver(([entry]) => {
      if (!entry.isIntersecting) return;
      watch.disconnect();
      frame = requestAnimationFrame(step);
    }, { threshold: 0.4 });
    watch.observe(place.current!);
    return () => { watch.disconnect(); cancelAnimationFrame(frame); };
  }, [still, round, factor, longest]);

  return (
    <figure className="race on-color" ref={place}>
      <figcaption>{speed.what}</figcaption>
      <dl>
        {speed.runs.map((run, lane) => {
          const at = Math.min(now, run.ms), lit = Math.floor((at / run.ms) * PANES);
          return (
            <div key={run.name} className={lane ? undefined : "ours"}>
              <dt>{run.name}</dt>
              <dd>
                <span className="lane" aria-hidden="true">{Array.from({ length: PANES }, (_, i) => <i key={i} className={i < lit ? "lit" : undefined} />)}</span>
                <b><span className="only-heard">{say(run.ms)}</span><span aria-hidden="true">{say(at)}</span></b>
              </dd>
            </div>
          );
        })}
      </dl>
      <p>
        {speed.how}
        {factor !== 1 && ` ${factor > 1 ? t("race.faster", { n: factor }) : t("race.slower", { n: Math.round(1 / factor) })}`}
        {" "}<a href={source} target="_blank" rel="noopener noreferrer">{t("race.how")}</a>
      </p>
      {!still && <button type="button" className="button" disabled={now < longest} onClick={() => setRound(round + 1)}>{t("race.again")}</button>}
    </figure>
  );
}
