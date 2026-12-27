#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# What crate_universe's program is given to resolve the crates of MODULE.bazel:
#
#     python3 tools/bazel/crate_universe_inputs.py <MODULE.bazel> <directory>
#
# writes config.json and splicing_manifest.json into the directory, for
# scripts/regen_bazel_crates.sh to run `cargo-bazel` on without a Bazel.
#
# rules_rust writes the two files from the settings of `crate.from_cargo` when Bazel
# evaluates the module (crate_universe/extensions.bzl, `_generate_hub_and_spokes`), and
# keeps a digest of them in the lock file it writes. This writes the same content from
# the same settings, so Bazel takes the file as its own. The gate `bazel-trees` holds
# the two writers to each other: the digest differs where the content does, and Bazel
# then refuses the file.
#
# WHAT IT DOES NOT READ IT REFUSES. Each other setting of `from_cargo`, and each other
# tag of the extension (`annotation`, `spec`, `render_config`), is part of the content.
# One passed over here would give a file Bazel calls stale however often it is written.

import ast
import json
import sys
from pathlib import Path

EXTENSION = ["@rules_rust//crate_universe:extensions.bzl", "crate"]

# The settings of `from_cargo` MODULE.bazel states, all of them and no other.
# `host_tools` and `lockfile` say which cargo resolves and where the file goes: the
# digest holds the version of the one, and neither is in the content.
SETTINGS = {
    "name", "cargo_lockfile", "host_tools", "lockfile", "manifests",
    "skip_cargo_lockfile_overwrite", "supported_platform_triples",
}


class Refused(Exception):
    """What MODULE.bazel says that this does not read."""


def literal(call: ast.Call, what: str) -> dict:
    """The arguments of `call` by name, each a literal."""
    values = {}
    for keyword in call.keywords:
        try:
            values[keyword.arg] = ast.literal_eval(keyword.value)
        except ValueError as error:
            raise Refused(f"{what} is given a `{keyword.arg}` that is no literal") from error
    if call.args or None in values:
        raise Refused(f"{what} is given an argument without its name")
    return values


def settings(module: str) -> tuple[str, dict]:
    """The name of the module, and what it gives `from_cargo`."""
    # A MODULE.bazel is Starlark, whose syntax Python's holds.
    tree = ast.parse(module)
    calls = [node for node in ast.walk(tree) if isinstance(node, ast.Call)]
    named = [literal(call, "module()") for call in calls
             if isinstance(call.func, ast.Name) and call.func.id == "module"]
    if len(named) != 1 or not named[0].get("name"):
        raise Refused("it does not say its module's name once")

    proxies = set()
    for node in ast.walk(tree):
        if isinstance(node, ast.Assign) and isinstance(node.value, ast.Call) \
                and isinstance(node.value.func, ast.Name) \
                and node.value.func.id == "use_extension" \
                and [getattr(arg, "value", None) for arg in node.value.args] == EXTENSION:
            proxies |= {target.id for target in node.targets if isinstance(target, ast.Name)}
    tags = [call for call in calls
            if isinstance(call.func, ast.Attribute)
            and isinstance(call.func.value, ast.Name) and call.func.value.id in proxies]
    if [call.func.attr for call in tags] != ["from_cargo"]:
        raise Refused(f"its tags of crate_universe are {[call.func.attr for call in tags]}, "
                      f"and this writes what one `from_cargo` comes to")
    given = literal(tags[0], "crate.from_cargo()")
    if set(given) != SETTINGS:
        raise Refused(f"crate.from_cargo() leaves out {sorted(SETTINGS - set(given))} and "
                      f"gives {sorted(set(given) - SETTINGS)} besides what this writes")
    if given["skip_cargo_lockfile_overwrite"] is not True:
        raise Refused("crate.from_cargo() has Cargo.lock written back, which is cargo's")
    return named[0]["name"], given


def config(module: str, given: dict) -> dict:
    """The configuration, `generate_config_file` of
    crate_universe/private/crates_vendor.bzl over the defaults of `render_config`
    (crate_universe/private/generate_utils.bzl)."""
    hub = given["name"]
    return {
        "annotations": {},
        "cargo_config": None,
        "generate_binaries": False,
        "generate_build_scripts": True,
        "rendering": {
            "build_file_template": f"@{hub}//{hub}:BUILD.{{name}}-{{version}}.bazel",
            "crate_alias_template": "@{repository}//{name}-{version}",
            "crate_label_template": "@{repository}__{name}-{version}//:{target}",
            "crate_repository_template": "{repository}__{name}-{version}",
            "crates_module_template": f"@{hub}//{hub}:{{file}}",
            "default_alias_rule": "alias",
            "default_package_name": None,
            "generate_cargo_toml_env_vars": True,
            "generate_rules_license_metadata": False,
            "generate_target_compatible_with": True,
            "incompatible_no_root_alias_targets": False,
            "platforms_template": "@rules_rust//rust/platform:{triple}",
            "regen_command": f"bazel mod show_repo '{module}'",
            "repository_name": hub,
            "vendor_mode": "remote",
        },
        "supported_platform_triples": given["supported_platform_triples"],
    }


def splicing_manifest(root: Path, given: dict) -> dict:
    """The manifests by their paths, each with its label as Bazel writes one of the
    root module (`compile_splicing_manifest` of
    crate_universe/private/splicing_utils.bzl)."""
    manifests = {}
    for label in given["manifests"]:
        package, colon, file = label.removeprefix("//").partition(":")
        if not label.startswith("//") or not colon:
            raise Refused(f"the manifest {label} is no label `//<package>:<file>`")
        manifests[str(root / package / file)] = f"@@{label}"
    return {
        "cargo_config": None,
        "direct_packages": {},
        "manifests": manifests,
        "resolver_version": "2",
    }


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print("usage: crate_universe_inputs.py <MODULE.bazel> <directory>", file=sys.stderr)
        return 2
    module_file = Path(argv[1]).resolve()
    directory = Path(argv[2])
    try:
        module, given = settings(module_file.read_text(encoding="utf-8"))
        written = {
            "config.json": config(module, given),
            "splicing_manifest.json": splicing_manifest(module_file.parent, given),
        }
    except Refused as refused:
        print(f"crate_universe_inputs.py: {module_file}: {refused}", file=sys.stderr)
        return 1
    for name, content in written.items():
        (directory / name).write_text(json.dumps(content, indent=4) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
