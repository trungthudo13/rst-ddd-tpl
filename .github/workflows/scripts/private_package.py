import json
import os
import sys
from urllib.error import HTTPError, URLError
from urllib.parse import quote
from urllib.request import Request, urlopen


def read_api(path, api_url, token):
    request = Request(
        f"{api_url}/{path}",
        headers={
            "Accept": "application/vnd.github+json",
            "Authorization": f"Bearer {token}",
            "X-GitHub-Api-Version": "2022-11-28",
        },
    )
    with urlopen(request, timeout=30) as response:
        return json.load(response)


def require_private_package(repository, api_url, token):
    owner, package_name = repository.lower().split("/", 1)
    owner_type = read_api(f"users/{quote(owner, safe='')}", api_url, token)["type"]
    scope = {"Organization": "orgs", "User": "users"}.get(owner_type)
    if scope is None:
        raise ValueError("Unsupported package owner type; cannot verify private visibility.")
    package_path = (
        f"{scope}/{quote(owner, safe='')}/packages/container/"
        f"{quote(package_name, safe='')}"
    )
    try:
        package = read_api(package_path, api_url, token)
    except HTTPError as error:
        if error.code != 404:
            raise
        print(
            "Package is absent or inaccessible; a new GHCR package defaults to private. "
            "An inaccessible existing package will reject this token's push."
        )
    else:
        if package.get("visibility") != "private":
            raise ValueError(
                "The existing GHCR package must have Private visibility before publishing. "
                "Check its package settings and this repository's Actions access."
            )
        print("Existing GHCR package visibility is private.")


def main():
    try:
        require_private_package(
            os.environ["GITHUB_REPOSITORY"],
            os.environ["GITHUB_API_URL"],
            os.environ["GH_TOKEN"],
        )
    except HTTPError as error:
        print(
            f"::error::Cannot verify GHCR package visibility (HTTP {error.code}); "
            "check package Actions access and token permissions.",
            file=sys.stderr,
        )
        return 1
    except URLError:
        print(
            "::error::Cannot reach the GitHub API to verify GHCR package visibility.",
            file=sys.stderr,
        )
        return 1
    except ValueError as error:
        print(f"::error::{error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
