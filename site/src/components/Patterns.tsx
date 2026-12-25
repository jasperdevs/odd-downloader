import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { LOGO } from "./shapes";
import { t } from "../i18n";

/** Pictures made from the logo. Each one shows what its place on the page is about, and moves while it can be seen. */
function Moving({ name, children }: { name: string; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null);
  const [seen, setSeen] = useState(false);
  useEffect(() => {
    const watcher = new IntersectionObserver(([entry]) => setSeen(entry.isIntersecting));
    watcher.observe(ref.current!);
    return () => watcher.disconnect();
  }, []);
  return <div ref={ref} className={`moving ${name} ${seen ? "" : "unseen"}`} aria-hidden="true">{children}</div>;
}

const MAIN = "#c81e78", DEEP = "#980058", MID = "#d63084", PALE = "#fbc2d6", WHITE = "#fff", RED = "#ff5a4f", BLACK = "#14171a";
const range = (n: number) => Array.from({ length: n }, (_, i) => i);
const wait = (seconds: number) => ({ animationDelay: `${seconds}s` }) as CSSProperties;

/** The logo around a point, this wide. What moves goes in the group, so it turns around that point. */
function Mark({ x, y, size, fill = WHITE, className, style, outline }: { x: number; y: number; size: number; fill?: string; className?: string; style?: CSSProperties; outline?: string }) {
  return (
    <g transform={`translate(${x} ${y})`}>
      <g className={className} style={style}>
        <g transform={`scale(${size / 480}) translate(-256 -256)`}>
          {outline && <path d={LOGO} fill={outline} stroke={outline} strokeWidth="90" strokeLinejoin="round" />}
          <path d={LOGO} fill={fill} fillRule="evenodd" />
        </g>
      </g>
    </g>
  );
}

const Panel = ({ children }: { children: ReactNode }) => (
  <svg viewBox="0 0 420 185" preserveAspectRatio="xMidYMid slice"><path fill={MAIN} d="M0 0h420v185H0z" />{children}</svg>
);

const Large = () => <i><svg viewBox="16 16 480 480"><path d={LOGO} fill="currentColor" fillRule="evenodd" /></svg></i>;

/** A large, faint logo that runs from one part of the home page into the next, behind everything. Now and then it snaps around. */
export const BigLogo = ({ at }: { at: "start" | "into-features" | "into-comparison" | "into-about" }) => <Moving name={`big-logo ${at}`}><Large /></Moving>;

/** The same on the other pages, cut off by an edge. */
export const Backdrop = ({ of }: { of: "low" | "left" | "peek" | "roll" }) => <Moving name={`backdrop ${of}`}><Large /></Moving>;

/** At the top: two large logos that light up when the download starts. */
export const HeroBursts = () => <div className="bursts" aria-hidden="true"><i /><i /></div>;

/** At the bottom: rings that go out from the download button. */
export const Rings = () => <Moving name="rings">{range(5).map((i) => <i key={i} style={wait(i * -1.8)} />)}</Moving>;

/**
 * Logos stop in the middle one at a time, and each fills up like a download. Only transforms, opacity and clipping
 * move, so that all of it starts over in the same frame, which cannot be seen.
 */
export function FillLine() {
  const middle = 17, mark = <svg viewBox="16 44 480 424"><path d={LOGO} fill="currentColor" fillRule="evenodd" /></svg>;
  return (
    <Moving name="fill-line">
      <div className="line">
        {range(middle * 2 + 2).map((i) => (
          <span key={i}>{mark}{i <= middle + 1 && <span className={i <= middle ? "done" : "done next"}>{mark}</span>}</span>
        ))}
      </div>
    </Moving>
  );
}

/** About the name: rows of the same arrow, until one turns into the logo and the others make room. */
export function OddOneOut() {
  const odd = { x: 4, y: 1 };
  return (
    <Moving name="odd-one">
      <svg viewBox="0 0 616 352">
        <path fill={MAIN} d="M0 0h616v352H0z" />
        {range(7).flatMap((i) => range(4).map((j) => {
          const dx = i - odd.x, dy = j - odd.y, far = Math.hypot(dx, dy), push = 21 / far ** 1.4;
          const style = { "--x": `${(dx / far) * push}px`, "--y": `${(dy / far) * push}px`, "--turn": `${(dx * 9) / far ** 1.4}deg` } as CSSProperties;
          return far > 0 && <g key={`${i} ${j}`} transform={`translate(${i * 84 + 56} ${j * 84 + 50})`}><path className="pushed" style={style} d="M0-20V17M-16 2 0 18 16 2" fill="none" stroke="#ea4f97" strokeWidth="9" strokeLinecap="round" strokeLinejoin="round" /></g>;
        }))}
        <g transform={`translate(${odd.x * 84 + 56} ${odd.y * 84 + 50})`}><path className="was-plain" d="M0-20V17M-16 2 0 18 16 2" fill="none" stroke="#ea4f97" strokeWidth="9" strokeLinecap="round" strokeLinejoin="round" /></g>
        <Mark x={odd.x * 84 + 56} y={odd.y * 84 + 50} size={104} className="is-odd" />
      </svg>
    </Moving>
  );
}

/** Downloads: logos fill up like a progress bar. */
const Filling = () => (
  <Panel>
    {range(9).flatMap((i) => range(4).map((j) => (
      <Mark key={`${i} ${j}`} x={i * 46 + 26} y={j * 44 + 26} size={36} fill="currentColor" className="fill" style={wait(i * 0.28 + ((j * 5 + i * 3) % 4) * 0.07)} />
    )))}
  </Panel>
);

const HEART = [".xxx.xxx.", "xxxxxxxxx", "xxxxxxxxx", ".xxxxxxx.", "..xxxxx..", "...xxx...", "....x...."];

/** Donate: a heart that beats from its middle. */
const Heart = () => (
  <Panel>
    {range(17).flatMap((i) => HEART.map((row, j) => {
      const inside = row[i - 4] === "x", x = i * 25 + 10, y = j * 25 + 18;
      return inside
        ? <Mark key={`${i} ${j}`} x={x} y={y} size={23} className="beat" style={wait(Math.hypot(i - 8, j - 2.5) * 0.06)} />
        : <Mark key={`${i} ${j}`} x={x} y={y} size={11} fill={MID} />;
    }))}
  </Panel>
);

/** Privacy: lines of logos where some get blacked out. */
const Covering = () => (
  <Panel>
    {range(4).flatMap((j) => range(9).map((i) => i < [9, 7, 8, 5][j] && <Mark key={`${i} ${j}`} x={i * 44 + 34} y={j * 42 + 30} size={32} fill={i ? "#fd83b5" : WHITE} />))}
    {[[2, 0, 3], [1, 1, 5], [4, 2, 4], [1, 3, 3]].map(([i, j, long], n) => (
      <rect key={n} className="cover" style={wait(n * 0.55)} x={i * 44 + 14} y={j * 42 + 12} width={long * 44 - 2} height="36" rx="3" fill={BLACK} />
    ))}
  </Panel>
);

/** A page that is not there: a magnifier looks everywhere for the one that is missing. */
const Searching = () => (
  <Panel>
    {range(7).flatMap((i) => range(3).map((j) => !(i === 4 && j === 1) && <Mark key={`${i} ${j}`} x={i * 58 + 36} y={j * 56 + 37} size={42} fill={(i + j) % 2 ? MID : "#fd83b5"} />))}
    <g className="search"><circle r="27" fill="rgb(8 34 138 / 0.35)" stroke={WHITE} strokeWidth="5" /><path d="m20 20 19 19" {...stroke(WHITE, 8)} /></g>
  </Panel>
);

const headers = { downloads: Filling, donate: Heart, privacy: Covering, missing: Searching };
export type HeaderPattern = keyof typeof headers;
export function HeaderPicture({ of }: { of: HeaderPattern }) {
  const Picture = headers[of];
  return <Moving name="header-picture"><Picture /></Moving>;
}

const stroke = (color: string, width = 5) => ({ fill: "none", stroke: color, strokeWidth: width, strokeLinecap: "round", strokeLinejoin: "round" }) as const;
const words = { fontWeight: 700, textAnchor: "middle", dominantBaseline: "central" } as const;

/** What each question is about, in the same order: [background, picture]. */
const tiles: [string, ReactNode][] = [
  [MAIN, <>{["10", "11"].map((n, i) => <g key={n} className="hop" style={wait(i * 0.5)}><rect x={18 + i * 96} y="16" width="68" height="68" rx="15" fill={WHITE} /><text x={52 + i * 96} y="52" fontSize="34" fill={MAIN} {...words}>{n}</text></g>)}</>],
  [PALE, <><circle cx="50" cy="50" r="37" {...stroke(MAIN)} /><path d="M13 50h74M50 13c-24 20-24 54 0 74M50 13c24 20 24 54 0 74" {...stroke(MAIN)} /><Mark x={50} y={50} size={34} fill={MAIN} outline={PALE} className="stand-out" /></>],
  [DEEP, <>{[24, 50, 76].map((y, i) => <g key={y}><path d={`M16 ${y}h68`} {...stroke("#ea4f97", 11)} /><path className="loads" style={wait(i * 0.5)} pathLength={1} d={`M16 ${y}h68`} {...stroke(WHITE, 11)} /></g>)}</>],
  [WHITE, <><text className="swap" x="50" y="50" fontSize="66" fill={MAIN} {...words}>©</text><text className="swap" style={wait(-2.5)} x="50" y="52" fontSize="44" fill={MAIN} {...words}>CC</text></>],
  [MID, <><path d="M16 34v46h68V34H50l-7-9H16z" fill={DEEP} /><Mark x={50} y={44} size={42} className="drop-in" /><path d="M14 52h72l-5 32H19z" fill={PALE} /></>],
  [PALE, <><text className="swap" x="50" y="52" fontSize="32" fill={MAIN} {...words}>MP4</text><text className="swap" style={wait(-2.5)} x="50" y="52" fontSize="32" fill={MAIN} {...words}>MP3</text></>],
  [MAIN, <>{[24, 50, 76].map((y, i) => <g key={y}><Mark x={24} y={y} size={22} className="appear" style={wait(i * 0.35)} /><path d={`M44 ${y}h40`} {...stroke("#fd83b5", 8)} /></g>)}</>],
  [DEEP, <><Mark x={50} y={70} size={40} />{[14, 25, 36].map((r, i) => <path key={r} className="vanish" style={wait(-i * 0.15)} d={`M${50 - r} ${52 - r * 0.45}A${r * 1.25} ${r * 1.25} 0 0 1 ${50 + r} ${52 - r * 0.45}`} {...stroke(PALE)} />)}<path className="slash" pathLength={1} d="M22 14 78 86" {...stroke(RED, 6)} /></>],
  [WHITE, <><Mark x={50} y={50} size={84} fill={MAIN} /><circle className="pulse" cx="74" cy="26" r="12" fill={RED} /></>],
  [MID, <><circle cx="34" cy="50" r="19" {...stroke(WHITE, 9)} /><g className="turn-key"><path d="M54 50h34v14M74 50v11" {...stroke(WHITE, 9)} /></g></>],
  [BLACK, <><path d="M32 46V34a18 18 0 0 1 36 0v12" {...stroke("#fd83b5", 8)} /><rect x="20" y="44" width="60" height="44" rx="9" fill="#fd83b5" /><Mark x={50} y={67} size={30} fill={BLACK} className="stay-in" /></>],
  [PALE, <><path d="m16 34 16 16-16 16" {...stroke(MAIN, 7)} /><path className="blink" d="M42 68h18" {...stroke(MAIN, 7)} /><Mark x={72} y={42} size={34} fill={MAIN} className="appear" /></>],
  [WHITE, <><g className="around"><path d="M50 12a38 38 0 0 1 38 38M50 88a38 38 0 0 1-38-38" {...stroke(MAIN, 6)} /><path d="m78 42 10 10 9-11M22 58 12 48 3 59" {...stroke(MAIN, 6)} /></g><Mark x={50} y={50} size={40} fill={MAIN} /></>],
  [DEEP, <>{range(9).map((i) => i !== 4 && <path key={i} transform={`translate(${21 + (i % 3) * 29} ${21 + Math.floor(i / 3) * 29})`} d="M0-9V8M-7 1 0 8 7 1" {...stroke("#ea4f97", 4.5)} />)}<Mark x={50} y={50} size={34} className="stand-out" /></>],
  [MAIN, <><path d="M14 20h72v46H46L30 82V66H14z" fill={WHITE} stroke={WHITE} strokeWidth="6" strokeLinejoin="round" /><Mark x={50} y={43} size={34} fill={MAIN} className="appear" /></>],
];

/** What each fact is about, in the same order. */
const factPictures: [string, ReactNode][] = [
  [DEEP, <><path d="M14 74a40 40 0 1 1 72 0" {...stroke("#ea4f97", 9)} /><path className="loads" pathLength={1} d="M14 74a40 40 0 1 1 72 0" {...stroke(WHITE, 9)} /><Mark x={50} y={58} size={40} className="stand-out" /></>],
  [MID, <g className="heartbeat"><path d="M50 87C22 68 10 53 10 36a21 21 0 0 1 40-9 21 21 0 0 1 40 9c0 17-12 32-40 51z" fill={WHITE} /><Mark x={50} y={47} size={40} fill={MID} /></g>],
  [MAIN, <><path d="M34 26 12 50l22 24M66 26l22 24-22 24" {...stroke(WHITE, 9)} /><Mark x={50} y={50} size={32} className="stand-out" /></>],
  [PALE, <><path d="M50 18H20a8 8 0 0 0-8 8v48a8 8 0 0 0 8 8h30z" fill={WHITE} /><path d="M50 18h30a8 8 0 0 1 8 8v48a8 8 0 0 1-8 8H50z" fill={BLACK} /><Mark x={50} y={50} size={42} fill="#ea4f97" className="half-turn" /></>],
  [DEEP, <><rect x="10" y="17" width="80" height="54" rx="7" fill={WHITE} /><path d="M50 72v12m-17 0h34" {...stroke(WHITE, 6)} /><Mark x={50} y={44} size={42} fill={MAIN} className="stay-in" /></>],
  [PALE, <><circle cx="50" cy="36" r="17" fill={MAIN} /><path d="M18 86a32 27 0 0 1 64 0z" fill={MAIN} /><path className="slash" pathLength={1} d="M18 16 82 88" {...stroke(RED, 7)} /></>],
];

export const FactPicture = ({ of }: { of: number }) => {
  const [color, picture] = factPictures[of - 1];
  return <Moving name="fact-picture"><svg viewBox="0 0 100 100"><path fill={color} d="M0 0h100v100H0z" />{picture}</svg></Moving>;
};

/** Next to the questions: a tile for each, which opens it. The questions themselves do the same for a keyboard. */
export function QuestionTiles({ open, choose }: { open: number; choose: (question: number) => void }) {
  return (
    <Moving name="tiles">
      {tiles.map(([color, picture], i) => (
        <button key={i} type="button" tabIndex={-1} title={t(`q.${i + 1}.q` as Parameters<typeof t>[0])} className={open === i + 1 ? "current" : undefined} style={{ background: color }} onClick={() => choose(i + 1)}>
          <svg viewBox={i ? "0 0 100 100" : "0 0 200 100"}>{picture}</svg>
        </button>
      ))}
    </Moving>
  );
}
