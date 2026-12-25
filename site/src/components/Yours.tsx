import FeaturePicture from "./FeaturePicture";
import { featureText, features } from "../data/features";
import { language, t, type Key } from "../i18n";

// Counted in the app, and the sites with "yt-dlp --list-extractors", where the kinds of links of one site are one: December 2026.
const amounts: [number, Key][] = [
  [1401, "yours.sites"], [10, "yours.atOnce"], [3, "yours.sounds"], [5, "yours.limits"], [6, "yours.scales"], [14, "yours.options"],
];

/** What you can change about it. */
export default function Yours() {
  return (
    <section className="wrap section yours">
      <h2>{t("g.yours")}</h2>
      <p className="lead">{t("yours.d")}</p>
      <dl className="amounts">
        {amounts.map(([amount, name]) => <div key={name}><dt>{t(name)}</dt><dd>{amount.toLocaleString(language)}</dd></div>)}
      </dl>
      <div className="cards">
        {["files", "sites", "general", "commands"].map((id) => (
          <article key={id}>
            <FeaturePicture feature={features[id]} />
            <div>
              <h3>{featureText(features[id], "t")}</h3>
              <p>{featureText(features[id], "d")}</p>
            </div>
          </article>
        ))}
      </div>
    </section>
  );
}
