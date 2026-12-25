import { DownloadIcon } from "./Icons";
import { here } from "../data/systems";
import { t } from "../i18n";

const control = here === "Mac" ? "⌘" : "Ctrl";

const Keys = ({ keys }: { keys: string[] }) => <span className="keys" dir="ltr">{keys.map((key) => <kbd key={key}>{key}</kbd>)}</span>;

/** How the app works, in three steps. */
export default function HowTo() {
  return (
    <ol className="how-to">
      <li><Keys keys={[control, "C"]} />{t("h.1")}</li>
      <li><Keys keys={[control, "V"]} />{t("h.2")}</li>
      <li><span className="keys"><kbd><DownloadIcon /></kbd></span>{t("h.3")}</li>
    </ol>
  );
}
