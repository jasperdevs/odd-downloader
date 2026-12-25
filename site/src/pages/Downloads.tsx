import { useEffect, useState } from "react";
import { PageHeader } from "../components/Page";
import { systemIcons } from "../components/Icons";
import ReleaseCard from "../components/ReleaseCard";
import { isProgram, systems } from "../data/systems";
import { useReleases } from "../hooks/useReleases";
import { t } from "../i18n";

const PAGE_SIZE = 5;

export default function Downloads() {
  const releases = useReleases();
  const [shown, setShown] = useState(1);
  // The release notes link to this part, which was not there yet when the page opened.
  useEffect(() => {
    if (releases && location.hash === "#open") document.getElementById("open")?.scrollIntoView();
  }, [releases]);
  const withPrograms = releases?.filter((release) => release.assets.some(isProgram));

  return (
    <div className="wrap">
      <PageHeader pattern="downloads" title={t("nav.downloads")}>{t("dl.intro")}</PageHeader>
      <img className="all-three" src={`${import.meta.env.BASE_URL}assets/site/all-three.webp`} alt={t("dl.three")} width={2400} height={1240} fetchPriority="high" decoding="async" />

      {!withPrograms ? (
        <div className="release waiting" aria-busy="true" />
      ) : withPrograms.length === 0 ? (
        <div className="release"><h2>{t("dl.soon")}</h2><p className="quiet">{t("dl.soon.d")}</p></div>
      ) : (
        withPrograms.slice(0, shown).map((release, i) => <ReleaseCard key={release.id} release={release} latest={i === 0} />)
      )}

      {withPrograms && withPrograms.length > shown && (
        <button type="button" className="button" onClick={() => setShown((n) => n + PAGE_SIZE)}>{t(shown === 1 ? "dl.older" : "dl.more")}</button>
      )}

      <section id="open" className="open-it">
        <h2>{t("open.t")}</h2>
        <p>{t("open.d")}</p>
        <dl>
          {systems.map((system) => (
            <div key={system}>
              <dt>{systemIcons[system]}{system}</dt>
              <dd>{t(`open.${system.toLowerCase() as "windows" | "mac" | "linux"}`)}</dd>
            </div>
          ))}
        </dl>
      </section>
    </div>
  );
}
