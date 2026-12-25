import { useState } from "react";
import lines from "../data/commands.json";
import { t } from "../i18n";

/** Commands to copy. After OddSuite's. A test tries every option in the list. */
export default function Commands() {
  const [copied, setCopied] = useState("");
  const copy = (line: string) => navigator.clipboard.writeText(line).then(() => { setCopied(line); setTimeout(() => setCopied(""), 1400); }, () => {});
  return (
    <div className="commands on-color">
      <ul>
        {lines.map(({ what, line }) => (
          <li key={line}>
            <span>{what}</span>
            <code tabIndex={0}>{line}</code>
            <button type="button" className="button" onClick={() => copy(line)} aria-label={`${t("home.terminalCopy")} ${line}`}><span aria-live="polite">{t(copied === line ? "home.terminalCopied" : "home.terminalCopy")}</span></button>
          </li>
        ))}
      </ul>
      <a href="https://github.com/jasperdevs/odd-downloader/blob/main/docs/COMMANDS.md" target="_blank" rel="noopener noreferrer">{t("home.terminalAll")}</a>
    </div>
  );
}
