"""Writes src/OddDownloader/Localization/en.json, the list of every text a person can see. A translation is a copy of it
with the right side changed. With --check it only says whether the list is complete, and fails when it is not."""
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
ENGINE = ROOT / "core"
SOURCES = [*(ROOT / "src/OddDownloader/UI").glob("*.cs"), *(ROOT / "src/OddDownloader.Desktop").glob("*.cs")]
LIST = ROOT / "src/OddDownloader/Localization/en.json"
# Names, keys and what is written for the log or the program itself.
NOT_TEXT = re.compile(r"^(OddDownloader|OddDownloader\.png|FFmpeg|Deno|MP3|M4A|INFO|WARN|ERROR|GNOME|P0|UTF-?8|Opus|Tab|Left|Segoe .*|[A-Z][A-Za-z]*(Brush|Key|Family|Radius|Tab|Button)|Setting[A-Z]\w*|Section[A-Z]\w*|Sub[A-Z]\w*|Ui[A-Z]\w*|XDG_\w+|Assets/.*|Theme\w+)$")
LITERAL = re.compile(r'(?<![@$\w])"((?:[^"\\\n]|\\.)*)"')
SKIP_LINE = re.compile(r"^\s*(///|//|using|Log\.Write)|Log\.Write\(|new Uri\(|Styled\(|SetResourceReference\(|Resources\[|OpenSubKey|GetValue\(")
# What the engine says in the middle of a sentence is a text too, though it starts small.
SMALL = re.compile(r'\bT\(\s*(?:\w+\s*\?\s*)?"((?:[^"\\\n]|\\.)*)"')


def texts():
    found = set()
    for source in SOURCES:
        for line in source.read_text(encoding="utf-8").splitlines():
            if SKIP_LINE.search(line):
                continue
            for raw in [*LITERAL.findall(line), *SMALL.findall(line)]:
                text = json.loads(f'"{raw}"') if "\\x" not in raw else raw
                if re.search(r"[A-Z{]", text[:1]) and re.search(r"[a-z]{2}", text) and not NOT_TEXT.match(text):
                    found.add(text)
                elif raw in SMALL.findall(line) and re.search(r"[a-z]", text):
                    found.add(text)
    # What the engine hands to the window to say.
    words = (ENGINE / "base/src/failure_words.rs").read_text(encoding="utf-8").split("pub fn say(", 1)[1]
    found.update(text for text in LITERAL.findall(words) if text)
    for source in (ENGINE / "queue/src/fetcher/download.rs", ENGINE / "base/src/name_pattern.rs"):
        for line in source.read_text(encoding="utf-8").splitlines():
            if ("note" in line or "Some(" in line or ".then(" in line) and "format!" not in line:
                found.update(text for text in LITERAL.findall(line) if re.match(r"[A-Z].*\.$", text) and " " in text)
    for name, text in re.findall(r'(Content|Text|ToolTip|AutomationProperties\.Name)="([^"{]*[a-z][^"]*)"', (ROOT / "src/OddDownloader/UI/MainWindow.xaml").read_text(encoding="utf-8")):
        found.add(text)
    return sorted({t for t in found if t != "OddDownloader" and not t.startswith("&#")}, key=str.lower)


if __name__ == "__main__":
    wanted = json.dumps({text: text for text in texts()}, ensure_ascii=False, indent=2) + "\n"
    if "--check" in sys.argv:
        if not LIST.exists() or LIST.read_text(encoding="utf-8") != wanted:
            sys.exit("Texts have changed. Run: python scripts/texts.py")
    else:
        LIST.write_text(wanted, encoding="utf-8", newline="\n")
        print(wanted.count("\n") - 2, "texts")
