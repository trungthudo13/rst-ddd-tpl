import os
from pathlib import Path
import re
import sys


def release_metadata(repository, tag):
    version = tag[1:] if tag.startswith("v") else tag
    pattern = (
        r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)"
        r"(?:-((?:0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*)"
        r"(?:\.(?:0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*))*))?"
        r"(?:\+([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?"
    )
    if re.fullmatch(pattern, version, flags=re.ASCII) is None:
        raise ValueError(
            "Release tags must follow Semantic Versioning 2.0.0, "
            "with an optional lowercase v prefix (for example v1.10.1)."
        )
    image_tag = tag.replace("+", "_")
    if len(f"builder-{image_tag}") > 128:
        raise ValueError(
            "The release tag must fit Docker's 128-character image tag limit "
            "including the builder- prefix (120 characters before the prefix)."
        )
    if re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", repository) is None:
        raise ValueError("GITHUB_REPOSITORY must identify an owner/repository.")
    return {
        "image": f"ghcr.io/{repository.lower()}",
        "tag": image_tag,
        "version": version,
    }


def main():
    if os.environ.get("GITHUB_EVENT_NAME") != "push" or os.environ.get("GITHUB_REF_TYPE") != "tag":
        print("::error::Image publication requires a tag push.", file=sys.stderr)
        return 1
    try:
        metadata = release_metadata(os.environ["GITHUB_REPOSITORY"], os.environ["GITHUB_REF_NAME"])
    except ValueError as error:
        print(f"::error::{error}", file=sys.stderr)
        return 1
    with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as output:
        for name, value in metadata.items():
            output.write(f"{name}={value}\n")
    print(f"Validated release {os.environ['GITHUB_REF_NAME']}; image tag: {metadata['tag']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
