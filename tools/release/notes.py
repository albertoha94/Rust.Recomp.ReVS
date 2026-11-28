"""Prints a release's GitHub notes: tools/release/notes/header.md, then
tools/release/notes/v<version>.md (what's new in it).

    py tools/release/notes.py v0.2.2 > notes.md

The release workflow uses it when a tag is pushed. To change a published
release's notes after editing the files:

    py tools/release/notes.py v0.2.2 > notes.md
    gh release edit v0.2.2 --notes-file notes.md

A release needs its notes file: without one this fails, so the workflow does
too (write tools/release/notes/v<version>.md before tagging).
"""
import os
import sys

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "notes")


def main():
    if len(sys.argv) != 2:
        sys.exit("usage: notes.py v<version>")
    tag = "v" + sys.argv[1].lstrip("v")
    path = os.path.join(HERE, f"{tag}.md")
    if not os.path.isfile(path):
        sys.exit(f"{path} missing: write what's new in {tag} first")
    parts = [open(os.path.join(HERE, f), encoding="utf-8").read().strip() for f in ("header.md", f"{tag}.md")]
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    print("\n\n".join(parts))


if __name__ == "__main__":
    main()
