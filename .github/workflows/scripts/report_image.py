import os
from pathlib import Path


def write_summary(image, target, tag, latest_tag, digest, destination):
    with Path(destination).open("a", encoding="utf-8") as summary:
        summary.write(
            f"### Published {target} image\n\n"
            f"Image: `{image}`\n\n"
            f"Digest: `{digest}`\n\n"
            "Tags:\n```text\n"
            f"{image}:{latest_tag}\n"
            f"{image}:{tag}\n"
            "```\n\n"
            f"Pull exact image: `docker pull {image}@{digest}`\n"
        )


if __name__ == "__main__":
    write_summary(
        os.environ["IMAGE_NAME"],
        os.environ["IMAGE_TARGET"],
        os.environ["IMAGE_TAG"],
        os.environ["LATEST_TAG"],
        os.environ["IMAGE_DIGEST"],
        os.environ["GITHUB_STEP_SUMMARY"],
    )
