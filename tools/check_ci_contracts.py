from __future__ import annotations

import ast
import itertools
import json
import pathlib
import re
import subprocess
import sys
import textwrap
import tomllib
from collections.abc import Iterator

ROOT = pathlib.Path(__file__).resolve().parents[1]
AUTOMATION = [ROOT / "action.yml", *sorted((ROOT / ".github/workflows").glob("*.yml"))]
PINS = {
    "actions/attest": ("1e69f48acb82d1966a394da916b4c1698aa569d6", "v4.2.2"),
    "actions/attest-build-provenance": (
        "4d101475d8b20a2381f78447822ac1eab6504dd8",
        "v4.2.2",
    ),
    "actions/checkout": ("3d3c42e5aac5ba805825da76410c181273ba90b1", "v7.0.1"),
    "actions/deploy-pages": ("368f82528645a54fb793d4d04e342629a3f51346",
        "v5.0.1"),
    "actions/download-artifact": (
        "9000827ccba6bdab643e8b6fd33ac0654aef8333",
        "v8.0.2",
    ),
    "actions/setup-node": ("8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce", "v7.2.0"),
    "actions/upload-artifact": (
        "cf430e030ddbb5b0abf93d22962f4752f3646cd9",
        "v7.0.2",
    ),
    "actions/upload-pages-artifact": (
        "fc324d3547104276b827a68afc52ff2a11cc49c9",
        "v5.0.0",
    ),
    "anchore/sbom-action": ("dfcb83b97731532d72be422cbc51ee64adb6fd56",
        "v0.24.4"),
    "docker/build-push-action": (
        "c3c9e263c25d99ce0380d002d59b67737d91b0dc",
        "v7.4.0",
    ),
    "docker/login-action": ("8aa5831fb8d48d8f76594c7ddde61ae58019f550", "v4.8.0"),
    "docker/metadata-action": ("dc802804100637a589fabce1cb79ff13a1411302", "v6.2.0"),
    "docker/setup-buildx-action": (
        "f87e5991a6d7451dcb8d9637bfbc97413f497069",
        "v4.4.1",
    ),
    "docker/setup-qemu-action": (
        "99012661954931238ded8c8b007157a8430204e1",
        "v4.4.0",
    ),
    "dtolnay/rust-toolchain": ("4360b52568e2003a75bf9bc1d59f33a8e3fc893c", "stable"),
    "dorny/paths-filter": ("ceb8a2b8f2d89434be7ff52d3de7ec3738c5cc9d", "v4.0.3"),
    "jdx/mise-action": ("138657d3802327733c2c415677eb495ff96a46ca", "v5.6.0"),
    "github/codeql-action": ("819595899d1cfe1cc8699600736abce75d59edb3",
        "v4.39.6"),
    "ocaml/setup-ocaml": ("ff66428f72b64472e749b22e0ad4dded4b2ddca6",
        "v3.9.1"),
    "rust-lang/crates-io-auth-action": (
        "3268eb413133e2960fa4ae0e963ca76380c54cd9",
        "v1.0.6",
    ),
    "sigstore/cosign-installer": ("881c63bd87e38389154debd8331404ce7ca8a3ab", "v4.1.4"),
    "taiki-e/upload-rust-binary-action": (
        "f0d45ae91ee7b8ee928de7a9d04d893a08bcbec6",
        "v1.30.2",
    ),
}
USES = re.compile(r"^\s*-?\s*uses:\s*([^@\s]+)@([^\s#]+)(?:\s+#\s*(.*))?$", re.MULTILINE)


SHELL_KEPT = frozenset({"tools/publish-crates.sh"})


def refuse_shell_scripts(found: set[str]) -> list[str]:
    return [
        f"{shell} is a shell script; add a `cargo xtask` task instead"
        for shell in sorted(found - SHELL_KEPT)
    ]


def shell_scripts_here() -> set[str]:
    return {path.relative_to(ROOT).as_posix() for path in ROOT.glob("tools/*.sh")}


def self_test_shell_rule() -> int:
    if not refuse_shell_scripts({"tools/reintroduced.sh"}):
        print("the shell rule did not object to a new shell script", file=sys.stderr)
        return 1
    if refuse_shell_scripts(set(SHELL_KEPT)):
        print("the shell rule objects to the release script it exempts", file=sys.stderr)
        return 1
    return 0


def members_missing_workspace_lints(manifests: dict[str, str]) -> list[str]:
    return [
        f"{name} does not inherit the workspace lints;"
        " add `[lints]\nworkspace = true` to its Cargo.toml"
        for name, text in sorted(manifests.items())
        if not re.search(r"^\[lints\]\s*\nworkspace\s*=\s*true", text, re.MULTILINE)
    ]


def member_manifests() -> dict[str, str]:
    workspace = tomllib.loads((ROOT / "rust/Cargo.toml").read_text(encoding="utf-8"))
    manifests = {}
    for member in workspace["workspace"]["members"]:
        path = ROOT / "rust" / member / "Cargo.toml"
        manifests[member] = path.read_text(encoding="utf-8")
    return manifests


def self_test_lint_rule() -> int:
    if not members_missing_workspace_lints({"forgetful": "[package]\nname = 'x'\n"}):
        print("the lint rule did not object to a member that opts out", file=sys.stderr)
        return 1
    if members_missing_workspace_lints({"careful": "[lints]\nworkspace = true\n"}):
        print("the lint rule objects to a member that opts in", file=sys.stderr)
        return 1
    return 0


def run_blocks(text: str) -> list[tuple[int, str]]:
    import yaml

    def fields(node: yaml.Node | None, key: str | None = None) -> list[yaml.Node]:
        if not isinstance(node, yaml.MappingNode):
            return []
        return [
            value for name, value in node.value
            if isinstance(name, yaml.ScalarNode) and (key is None or name.value == key)
        ]

    root = yaml.compose(text, Loader=yaml.SafeLoader)
    containers = [root, *fields(root, "runs")]
    for jobs in fields(root, "jobs"):
        containers.extend(fields(jobs))
    steps = [root]
    if isinstance(root, yaml.SequenceNode):
        steps.extend(root.value)
    for container in containers:
        for sequence in fields(container, "steps"):
            if isinstance(sequence, yaml.SequenceNode):
                steps.extend(sequence.value)

    blocks = []
    for step in steps:
        for script in fields(step, "run"):
            if isinstance(script, yaml.ScalarNode) and script.start_mark is not None:
                first = script.start_mark.line + 1 + int(script.style in ("|", ">"))
                blocks.append((first, script.value))
    return blocks


ACTIONS_EXPRESSION = re.compile(r"\$\{\{(?:[^'}]|'[^']*'|}(?!}))*}}")


def shell_source(body: str) -> str:
    def placeholder(match: re.Match[str]) -> str:
        return "EXPR\\\n" * match[0].count("\n") + "EXPR"

    return ACTIONS_EXPRESSION.sub(placeholder, body)


def shell_nodes(body: str) -> Iterator[dict[str, object]]:
    result = subprocess.run(
        ["shfmt", "--language-dialect", "bash", "--to-json"],
        input=body,
        capture_output=True,
        text=True,
        check=True,
    )
    pending: list[object] = [json.loads(result.stdout)]
    while pending:
        node = pending.pop()
        if isinstance(node, list):
            pending.extend(reversed(node))
        elif isinstance(node, dict):
            yield node
            pending.extend(reversed(node.values()))


def refuse_pipes_without_pipefail(blocks: list[tuple[int, str]], where: str) -> list[str]:
    failures = []
    for number, body in blocks:
        body = shell_source(body)
        if "|" not in body or "pipefail" in body:
            continue
        try:
            for node in shell_nodes(body):
                if node.get("Type") == "BinaryCmd" and node.get("Op") in ("|", "|&"):
                    failures.append(
                        f"{where}:{number}: a `run:` block pipes without `set -o pipefail`,"
                        " so a failure on the left of the pipe is lost"
                    )
                    break
        except subprocess.CalledProcessError as error:
            failures.append(f"{where}:{number}: {error.stderr.strip()}")
    return failures


def refuse_a_shell_that_is_not_bash(text: str, where: str) -> list[str]:
    failures = []
    for number, line in enumerate(text.splitlines(), start=1):
        match = re.match(r"\s*shell:\s*(\S+)\s*$", line)
        if match is None or match.group(1) in ("bash", "pwsh"):
            continue
        failures.append(
            f"{where}:{number}: `shell: {match.group(1)}` -- only `bash` and `pwsh`"
            " are reviewed here, and `sh` is dash on Ubuntu, where the line-break"
            " check in `action.yml` silently accepts what it exists to reject"
        )
    return failures


def self_test_shell_name_rule() -> int:
    if not refuse_a_shell_that_is_not_bash("      shell: sh\n", "made-up.yml"):
        print("the shell-name rule did not object to `shell: sh`", file=sys.stderr)
        return 1
    if refuse_a_shell_that_is_not_bash("      shell: bash\n", "made-up.yml"):
        print("the shell-name rule objects to `shell: bash`", file=sys.stderr)
        return 1
    return 0


def refuse_run_comments(blocks: list[tuple[int, str]], where: str) -> list[str]:
    failures = []
    for start, body in blocks:
        body = shell_source(body)
        if "#" not in body:
            continue
        try:
            for node in shell_nodes(body):
                marker, text = node.get("Hash"), node.get("Text")
                if (
                    isinstance(marker, dict)
                    and isinstance(text, str)
                    and not re.fullmatch(
                        r" shellcheck disable=SC\d+(?:,SC\d+)*", text.rstrip()
                    )
                ):
                    number = start + marker["Line"] - 1
                    failures.append(f"{where}:{number}: optional shell comment")
        except subprocess.CalledProcessError as error:
            failures.append(f"{where}:{start}: {error.stderr.strip()}")
    return failures


def self_test_run_comments() -> int:
    expressions = (
        "steps:\n"
        "  - run: 'echo \"${{ github.sha }}\" \"# value\"'\n"
        "  - run: 'echo \"${{ runner.os }}\" # optional'\n"
    )
    comments = refuse_run_comments(run_blocks(expressions), "expressions.yml")
    if comments != ["expressions.yml:3: optional shell comment"]:
        print(f"the shell rule misread Actions expressions: {comments}", file=sys.stderr)
        return 1
    literal = "echo ${{ 'it''s }}#data' }} ${{ github.sha }} # actual"
    comments = refuse_run_comments([(9, literal)], "quoted.yml")
    if comments != ["quoted.yml:9: optional shell comment"]:
        print(f"the shell rule split an expression inside a quoted string: {comments}", file=sys.stderr)
        return 1
    multiline = (
        "run: |\n"
        "  echo ${{\n"
        "    github.sha\n"
        "  }}#suffix # actual\n"
        "  echo done # another\n"
    )
    comments = refuse_run_comments(run_blocks(multiline), "multi.yml")
    if comments != ["multi.yml:4: optional shell comment", "multi.yml:5: optional shell comment"]:
        print(f"the shell rule lost line numbers in a multiline expression: {comments}", file=sys.stderr)
        return 1
    step = "- run: 'echo ok # optional'\n  env:\n    run: 'echo data # value'\n"
    for prefix, indent in (("", ""), ("runs:\n  steps:\n", "    "), ("jobs:\n  test:\n    steps:\n", "      ")):
        document = prefix + textwrap.indent(step, indent)
        if run_blocks(document) != [(prefix.count("\n") + 1, "echo ok # optional")]:
            print("the shell rule must check step commands and ignore environment data", file=sys.stderr)
            return 1
    steps = (
        "steps:\n"
        "  - run: 'echo ok # NOTE: optional'\n"
        '  - run: "echo \\"# value\\" # optional"\n'
        "  - run: 'echo ''# value'''\n"
        "  - run: echo ${#array[@]}\n"
        "  - run: '# shellcheck disable=SC2206'\n"
    )
    if refuse_run_comments(run_blocks(steps), "steps.yml") != [
        "steps.yml:2: optional shell comment",
        "steps.yml:3: optional shell comment",
    ]:
        print("the shell rule must check quoted run commands on their own lines", file=sys.stderr)
        return 1
    sample = (
        "run: |\n"
        "  # NOTE: optional\n"
        "  # shellcheck disable=SC2206\n"
        "  cat <<'END'\n"
        "  # input\n"
        "  END\n"
        '  echo "${#array[@]}" "# value" # optional\n'
    )
    if refuse_run_comments(run_blocks(sample), "test.yml") != [
        "test.yml:2: optional shell comment",
        "test.yml:7: optional shell comment",
    ]:
        print("the shell rule must distinguish comments from script data and directives", file=sys.stderr)
        return 1
    return 0


def optional_docstrings(source: str) -> list[int]:
    tree = ast.parse(source)
    uses_help = any(
        isinstance(node, ast.Name) and node.id == "__doc__" and isinstance(node.ctx, ast.Load)
        for node in ast.walk(tree)
    )
    return [
        node.body[0].lineno
        for node in ast.walk(tree)
        if isinstance(node, (ast.Module, ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef))
        and (node is not tree or not uses_help)
        and ast.get_docstring(node) is not None
    ]


def self_test_docstrings() -> int:
    sample = '"Help."\nprint(__doc__)\nvalue = "input"\nclass C:\n    "note"\n    def f(self):\n        "note"\n'
    if sorted(optional_docstrings(sample)) != [5, 7] or optional_docstrings('"note"') != [1]:
        print("the docstring policy must preserve help and reject optional prose", file=sys.stderr)
        return 1
    return 0


def self_test_pipefail_rule() -> int:
    expression = [(1, 'echo "${{ inputs.pipefail }}" | sort')]
    if not refuse_pipes_without_pipefail(expression, "step.yml"):
        print("an expression name hid a pipeline", file=sys.stderr)
        return 1
    quoted = run_blocks("run: 'echo \"# result | value\" || echo skipped'\n")
    if refuse_pipes_without_pipefail(quoted, "quoted.yml"):
        print("the pipefail rule must ignore quoted pipes and logical operators", file=sys.stderr)
        return 1
    bad = [(1, '          set -eu\n          cargo test | tee log\n')]
    if not refuse_pipes_without_pipefail(bad, "made-up.yml"):
        print("the pipefail rule did not object to an unguarded pipe", file=sys.stderr)
        return 1
    good = [(1, '          set -euo pipefail\n          cargo test | tee log\n')]
    if refuse_pipes_without_pipefail(good, "made-up.yml"):
        print("the pipefail rule objects to a guarded pipe", file=sys.stderr)
        return 1
    return 0


CI_CHECKS: dict[str, str] = {
    "rust": "runtime",
    "msrv": "runtime",
    "reference": "reference",
    "dogfood": "runtime",
    "action-smoke": "action",
    "vscode": "editor",
    "docker": "container",
}


def self_test_smoke_runner() -> int:
    runner = "    runs-on: ubuntu-26.04\n"
    if not single_smoke_runner(runner):
        print("the smoke test rejected the selected Ubuntu runner", file=sys.stderr)
        return 1
    for job in (
        "    runs-on: windows-latest\n",
        "    runs-on: ubuntu-latest\n",
        "    runs-on: ubuntu-26.04-arm\n",
        "    runs-on: macos-26\n    name: 'runs-on: ubuntu-26.04'\n",
        runner + "    strategy:\n      matrix: {}\n",
    ):
        if single_smoke_runner(job):
            print(f"the smoke test accepted {job!r}", file=sys.stderr)
            return 1
    return 0


def single_smoke_runner(job: str) -> bool:
    runners = re.findall(r"(?m)^    runs-on: (.+)$", job)
    return runners == ["ubuntu-26.04"] and "matrix:" not in job


def check_ci_selection(workflow: str) -> list[str]:
    match = re.search(
        r'''(?s)jq -e --argjson full "\$\{FULL\}" '(.*?)' <<< "\$\{RESULTS\}"''',
        workflow,
    )
    if match is None:
        return ["the CI summary must expose its checked jq predicate"]
    jobs = dict(re.findall(
        r"(?ms)^  ([a-z][a-z0-9-]+):\n(.*?)(?=^  [a-z][a-z0-9-]+:\n|\Z)",
        workflow.split("\njobs:\n", 1)[-1],
    ))
    expected_jobs = set(CI_CHECKS) | {"changes", "required"}
    if set(jobs) != expected_jobs:
        return ["the CI summary and job inventory must cover the same checks"]
    needs = re.search(r"needs: \[([^\]]+)\]", jobs["required"])
    if needs is None or set(needs.group(1).replace(" ", "").split(",")) != expected_jobs - {"required"}:
        return ["the required job must await every selected check and its selection"]
    for job, selector in CI_CHECKS.items():
        condition = f"if: github.event_name == 'workflow_dispatch' || needs.changes.outputs.{selector} == 'true'"
        if "needs: changes" not in jobs[job] or condition not in jobs[job]:
            return [f"{job} must use its {selector} selection and full manual dispatch"]
    if any("continue-on-error" in jobs[job] for job in CI_CHECKS):
        return ["selected check failures must block the required check"]
    if not single_smoke_runner(jobs["action-smoke"]):
        return ["pull request action tests must use one Linux runner"]
    if re.search(r"(?m)^  (push|schedule):", workflow):
        return ["CI must not repeat pull request checks on main or on a schedule"]

    selectors = sorted(set(CI_CHECKS.values()))
    states = ("success", "failure", "cancelled", "skipped")
    query = ". as $case | ($case.input | (" + match.group(1) + ")) == $case.expected"
    inputs: list[str] = []

    def add(needs: dict[str, object], expected: bool) -> None:
        inputs.append(json.dumps({"input": needs, "expected": expected}))

    for full in (False, True):
        inputs.clear()
        for flags in itertools.product((False, True), repeat=len(selectors)):
            selection = dict(zip(selectors, flags, strict=True))
            outputs = {key: str(value).lower() for key, value in selection.items()}
            baseline: dict[str, object] = {
                "changes": {"result": "success", "outputs": outputs},
                **{
                    job: {"result": "success" if full or selection[key] else "skipped"}
                    for job, key in CI_CHECKS.items()
                },
            }
            add(baseline, True)
            for job, selector in CI_CHECKS.items():
                required = "success" if full or selection[selector] else "skipped"
                for state in states:
                    if state != required:
                        add(baseline | {job: {"result": state}}, False)
                add({key: value for key, value in baseline.items() if key != job}, False)
            for state in states:
                if state != "success":
                    add(baseline | {"changes": {"result": state, "outputs": outputs}}, False)
            for selector in selectors:
                for invalid in (None, "", "yes"):
                    add(baseline | {"changes": {
                        "result": "success", "outputs": outputs | {selector: invalid},
                    }}, False)
        checked = subprocess.run(
            ["jq", "-e", "--argjson", "full", json.dumps(full), query],
            input="\n".join(inputs), text=True, capture_output=True, check=False,
        )
        verdicts = checked.stdout.splitlines()
        if checked.returncode != 0 or len(verdicts) != len(inputs) or any(value != "true" for value in verdicts):
            return [f"the CI summary failed its result table (full={full}): {checked.stderr}"]
    return []


def check_action_pins(text: str, where: str, seen: set[str]) -> list[str]:
    failures = []
    lines = text.splitlines()
    for line_number, line in enumerate(lines, start=1):
        if "uses:" not in line or line.lstrip().startswith("#"):
            continue
        if re.search(r"\buses:\s*\./", line):
            continue
        match = USES.match(line)
        if match is None:
            failures.append(f"{where}:{line_number}: remote action is not SHA-pinned")
            continue
        action, revision, comment = match.groups()
        pin_name = next(
            (name for name in PINS if action == name or action.startswith(f"{name}/")),
            None,
        )
        if pin_name is None:
            failures.append(f"{where}:{line_number}: unreviewed action {action}")
            continue
        seen.add(pin_name)
        expected = PINS[pin_name]
        if revision != expected[0]:
            failures.append(
                f"{where}:{line_number}: {action} is {revision}, expected {expected[0]}"
            )
        if comment != expected[1]:
            failures.append(
                f"{where}:{line_number}: {action} needs inline pin annotation {expected[1]!r}"
            )
    return failures


def self_test_pin_label() -> int:
    for action in ("actions/checkout", "dtolnay/rust-toolchain"):
        revision, label = PINS[action]
        use = f"- uses: {action}@{revision}"
        pinned = f"{use} # {label}"
        if check_action_pins(pinned, "test.yml", set()):
            print("the pin rule rejected the reviewed label", file=sys.stderr)
            return 1
        for changed in (pinned + " optional", f"# {label}\n{use}", use):
            if not check_action_pins(changed, "test.yml", set()):
                print(f"the pin rule accepted {changed!r}", file=sys.stderr)
                return 1
    return 0


def check_python_types(workflow: str, preflight: str) -> list[str]:
    command = (
        "uv run --with-requirements tools/requirements-ci.txt "
        "python -m mypy --strict --explicit-package-bases tools"
    )
    failures = []
    if not any(script.strip() == f"mise x -- {command}" for _, script in run_blocks(workflow)):
        failures.append("CI must run strict mypy on all Python tools")
    step = preflight.partition('"Python types"')[2].partition("]")[0]
    if re.findall(r'"([^"]+)"', step) != command.split():
        failures.append("preflight must run strict mypy on all Python tools")
    return failures


def self_test_python_types() -> int:
    workflow = (
        "- run: mise x -- uv run --with-requirements tools/requirements-ci.txt "
        "python -m mypy --strict --explicit-package-bases tools\n"
    )
    step = (
        '"Python types", "uv", ["run", "--with-requirements", "tools/requirements-ci.txt", '
        '"python", "-m", "mypy", "--strict", "--explicit-package-bases", "tools"]'
    )
    if check_python_types(workflow, step):
        return 1
    partial_ci = workflow.replace(" tools\n", " tools/check_ci_contracts.py\n")
    partial_step = step.replace('"tools"', '"tools/check_ci_contracts.py"')
    return int(
        not check_python_types(partial_ci, step)
        or not check_python_types(workflow, partial_step)
        or not check_python_types(workflow.replace("--strict ", ""), step)
        or not check_python_types(workflow, step.replace('"--strict", ', ""))
    )


def checked_yaml_install(workflow: str, requirements: str) -> bool:
    command = (
        "python3 -m pip install --disable-pip-version-check "
        "--constraint tools/requirements-ci.txt PyYAML"
    )
    pins = re.findall(r"^PyYAML==[0-9]+(?:\.[0-9]+)+$", requirements, re.MULTILINE)
    return len(pins) == 1 and any(block.strip() == command for _, block in run_blocks(workflow))


def self_test_yaml_install() -> int:
    workflow = (
        "- run: python3 -m pip install --disable-pip-version-check "
        "--constraint tools/requirements-ci.txt PyYAML\n"
    )
    requirements = "PyYAML==1.2.3\n"
    unpinned = workflow.replace("--constraint tools/requirements-ci.txt ", "")
    return int(
        not checked_yaml_install(workflow, requirements)
        or checked_yaml_install(workflow, "PyYAML\n")
        or checked_yaml_install(unpinned, requirements)
    )


def main() -> int:
    lint = subprocess.run(
        [sys.executable, "-I", "-m", "ruff", "check", "--isolated", "tools"],
        cwd=ROOT,
        check=False,
    )
    if lint.returncode:
        return 1

    self_tests = (
        self_test_shell_rule,
        self_test_lint_rule,
        self_test_pipefail_rule,
        self_test_run_comments,
        self_test_pin_label,
        self_test_smoke_runner,
        self_test_docstrings,
        self_test_shell_name_rule,
        self_test_python_types,
        self_test_yaml_install,
    )
    if any(self_test() != 0 for self_test in self_tests):
        return 1
    failures = check_ci_selection((ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8"))
    seen: set[str] = set()
    for path in AUTOMATION:
        failures.extend(check_action_pins(path.read_text(encoding="utf-8"), str(path.relative_to(ROOT)), seen))
    unused = sorted(set(PINS) - seen)
    if unused:
        failures.append(f"reviewed action pin table has unused entries: {', '.join(unused)}")

    summary = (ROOT / "docs/SUMMARY.md").read_text(encoding="utf-8")
    tracked = set(
        subprocess.run(
            ["git", "ls-files", "docs"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=True,
        ).stdout.split()
    )
    for chapter in sorted(set(re.findall(r"\]\(([^)#]+\.md)\)", summary))):
        chapter_path = f"docs/{chapter}"
        if chapter_path not in tracked:
            failures.append(
                f"docs/SUMMARY.md lists {chapter}, which Git does not track"
                f" ({'it is not on disk either' if not (ROOT / chapter_path).is_file() else 'it is ignored or unstaged'})"
            )

    LOCALLY_UNREACHABLE = frozenset({"tools/package_artifacts.py"})
    workflow = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
    preflight = (ROOT / "rust/xtask/src/main.rs").read_text(encoding="utf-8")
    failures.extend(check_python_types(workflow, preflight))
    requirements = (ROOT / "tools/requirements-ci.txt").read_text(encoding="utf-8")
    if not checked_yaml_install(workflow, requirements):
        failures.append("CI must install PyYAML from the shared requirements constraint")
    expected = {
        test.relative_to(ROOT).as_posix()
        for test in (ROOT / "tools").glob("test_*.py")
        if test.name != "test_drivers.py"
    }
    for job, command in (
        ("CI", workflow.partition("python -m unittest ")[2].partition("\n")[0]),
        ("preflight", preflight.partition('"Tool tests"')[2].partition("]")[0]),
    ):
        selected = set(re.findall(r"tools/test_\w+\.py", command))
        for script in sorted(expected ^ selected):
            failures.append(f"{job} tool tests disagree with the test inventory for {script}")
    for tool in sorted(set(re.findall(r"tools/[a-z_]+\.py", workflow))):
        if tool in LOCALLY_UNREACHABLE:
            continue
        if tool not in preflight:
            failures.append(
                f"{tool} runs in CI and not in `cargo xtask preflight`, so a push"
                " cannot be trusted to pass"
            )

    failures.extend(refuse_shell_scripts(shell_scripts_here()))
    for script in sorted((ROOT / "tools").rglob("*.py")):
        for line_number in optional_docstrings(script.read_text(encoding="utf-8")):
            failures.append(f"{script.relative_to(ROOT)}:{line_number}: optional docstring")
    failures.extend(members_missing_workspace_lints(member_manifests()))
    for workflow_path in sorted(ROOT.glob(".github/workflows/*.yml")) + [ROOT / "action.yml"]:
        body = workflow_path.read_text(encoding="utf-8")
        where = str(workflow_path.relative_to(ROOT))
        blocks = run_blocks(body)
        failures.extend(refuse_pipes_without_pipefail(blocks, where))
        failures.extend(refuse_run_comments(blocks, where))
        failures.extend(refuse_a_shell_that_is_not_bash(body, where))

    dockerfile = (ROOT / "Dockerfile").read_text(encoding="utf-8")
    if not re.search(r"^FROM rust:1\.88-alpine@sha256:[0-9a-f]{64} AS builder$", dockerfile, re.MULTILINE):
        failures.append("Dockerfile builder image is not pinned by a full index digest")

    benchmark = (ROOT / ".github/workflows/benchmark.yml").read_text(encoding="utf-8")
    for forbidden in ("pull_request:",):
        if forbidden in benchmark:
            failures.append("benchmark workflow must be manual-only")
    for required in (
        "^[0-9a-fA-F]{40}$",
        "environment: benchmark",
        "ocomment-benchmark, ephemeral",
        "runs-on: ubuntu-latest",
        "DISPATCH_SHA: ${{ github.sha }}",
    ):
        if required not in benchmark:
            failures.append(f"benchmark workflow is missing {required!r}")
    if benchmark.count("ref: ${{ github.sha }}") != 2:
        failures.append("both benchmark checkouts must use the immutable workflow dispatch SHA")
    if "needs.verify-commit.outputs.commit_sha" in benchmark:
        failures.append("benchmark must not execute a user-derived job output on a self-hosted runner")

    codeql = (ROOT / ".github/workflows/codeql.yml").read_text(encoding="utf-8")
    if "language: javascript-typescript" not in codeql:
        failures.append("CodeQL does not analyze JavaScript/TypeScript")

    ci = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
    if "chmod 0755 release/binaries/out/amd64/ocomment" not in ci:
        failures.append("Docker CI does not reproduce the released archive's executable mode")
    if '"rust/ocomment/src/runtime/**"' not in ci:
        failures.append("strip CI does not protect the upstream-derived internal runtime")
    for required in (
        "  vscode:",
        "npm run lint",
        "npm run compile",
        "npm run unit",
        "xvfb-run -a npm test",
        "npm run package -- --out ocomment.vsix",
        "name: ocomment-vsix",
    ):
        if required not in ci:
            failures.append(f"VS Code CI is missing {required!r}")

    release = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
    native_tests = (
        "      - name: Test native release targets\n"
        "        if: ${{ !matrix.cross }}\n"
        '        run: cargo test --manifest-path rust/Cargo.toml --workspace --all-targets --release --locked --target "${{ matrix.target }}"'
    )
    if native_tests not in release:
        failures.append("every native release target must pass the workspace suite before publication")
    if "binary-path: rust/target/${{ matrix.target }}/release/ocomment" not in release:
        failures.append("native release targets must exercise the composite action")
    for required in (
        "metadata:",
        "draft-release:",
        "publish-container:",
        "publish-crates:",
        "finalize:",
        "environment: release",
        "--draft --generate-notes --verify-tag",
        "python3 tools/release_metadata.py",
    ):
        if required not in release:
            failures.append(f"release workflow is missing {required!r}")
    for forbidden in (
        "build-vscode:",
        "publish-vscode-marketplace:",
        "publish-open-vsx:",
        "vscode-marketplace",
        "editors/vscode",
        ".vsix",
        "VSCE_PAT",
        "OVSX_PAT",
    ):
        if forbidden in release:
            failures.append(f"CLI release workflow still contains {forbidden!r}")
    finalize = re.search(
        r"(?ms)^  finalize:\n(?P<body>.*?)(?=^  [A-Za-z0-9_-]+:\n|\Z)", release
    )
    if finalize is not None:
        needs = re.search(
            r"(?m)^    needs:\n(?P<items>(?:^      - [^\n]+\n)+)",
            finalize.group("body"),
        )
        actual_needs = (
            re.findall(r"(?m)^      - ([^\n]+)$", needs.group("items"))
            if needs is not None
            else []
        )
        if actual_needs != ["publish-container", "publish-crates"]:
            failures.append(
                "release finalize must depend only on publish-container and publish-crates"
            )
    if "  draft-release:\n    needs: build\n" not in release:
        failures.append("draft release must depend only on the CLI archive build")
    if 'chmod 0755 "release/binaries/out/$2/ocomment"' not in release:
        failures.append("release workflow does not preserve archive executable mode")
    publish_crates = re.search(
        r"(?ms)^  publish-crates:\n(?P<body>.*?)(?=^  finalize:\n)", release
    )
    if publish_crates is None:
        failures.append("release workflow has no publish-crates job")
    else:
        for required in (
            "contents: read",
            "id-token: write",
            "id: crates-io-auth",
            "rust-lang/crates-io-auth-action@3268eb413133e2960fa4ae0e963ca76380c54cd9 # v1.0.6",
            "CARGO_REGISTRY_TOKEN: ${{ steps.crates-io-auth.outputs.token }}",
        ):
            if required not in publish_crates.group("body"):
                failures.append(
                    f"crates.io Trusted Publishing is missing {required!r}"
                )
    if "secrets.CARGO_REGISTRY_TOKEN" in release:
        failures.append("release workflow must not use a static crates.io token")

    release_pr = (ROOT / ".github/workflows/release-pr.yml").read_text(encoding="utf-8")
    for required in (
        "release-plz release-pr",
        "--config release-plz.toml",
        "--manifest-path rust/Cargo.toml",
        "release-plz-v0.3.160",
        "2263c4f95eac1513da96a114a77fde20ea038742a8c8050f7514b8f93b828646",
        "pr_count=\"$(jq -er '.prs | length'",
        "pr_number=\"$(jq -er '.prs[0].number'",
        "branch=\"$(jq -er '.prs[0].head_branch'",
        "Expected one version-grouped Release PR",
        "python3 tools/sync_release_docs.py",
        "gh workflow run ci.yml",
        "gh workflow run docs.yml",
        "gh workflow run codeql.yml",
        "dispatch-checks:",
        "actions: write",
    ):
        if required not in release_pr:
            failures.append(f"Release PR automation is missing {required!r}")
    for forbidden in ("release-plz release ", "CARGO_REGISTRY_TOKEN", "cargo publish"):
        if forbidden in release_pr:
            failures.append(f"Release PR automation must not contain {forbidden!r}")
    prepare_job = re.search(
        r"(?ms)^  prepare:\n(?P<body>.*?)(?=^  dispatch-checks:\n)", release_pr
    )
    if prepare_job is None or "actions: write" in prepare_job.group("body"):
        failures.append("the Release PR preparation job must not receive actions: write")

    with (ROOT / "release-plz.toml").open("rb") as stream:
        release_plz = tomllib.load(stream)
    release_workspace = release_plz.get("workspace", {})
    for field in ("publish", "git_tag_enable", "git_release_enable"):
        if release_workspace.get(field) is not False:
            failures.append(f"release-plz must set workspace.{field} = false")
    if release_workspace.get("git_tag_name") != "v{{ version }}":
        failures.append("release-plz must recognize the repository's single vVERSION tag")
    configured_packages = release_plz.get("package", [])
    package_names = [package.get("name") for package in configured_packages]
    expected_packages = ["ocomment-core", "ocomment-plugin-sdk", "ocomment"]
    if package_names != expected_packages:
        failures.append(
            "release-plz must manage exactly the three product crates in dependency order"
        )
    if any(package.get("version_group") != "ocomment" for package in configured_packages):
        failures.append("all release-plz packages must share the ocomment version group")
    cli_release: dict[str, object] = next(
        (package for package in configured_packages if package.get("name") == "ocomment"),
        {},
    )
    if cli_release.get("changelog_path") != "../CHANGELOG.md":
        failures.append("release-plz must update only the root CLI CHANGELOG.md")
    if cli_release.get("changelog_include") != ["ocomment-core", "ocomment-plugin-sdk"]:
        failures.append("the CLI changelog must include core and plugin SDK changes")

    action = (ROOT / "action.yml").read_text(encoding="utf-8")
    for required in (
        "verify-attestation is true but the gh CLI is unavailable",
        "Validate the OComment result",
        "not a SARIF 2.1.0 document",
        "must not contain a line break",
        "printf '%s<<%s",
    ):
        if required not in action:
            failures.append(f"composite action is missing {required!r}")

    if failures:
        print("\n".join(failures), file=sys.stderr)
        return 1
    print(
        f"{len(PINS)} reviewed action pins and CI/release contracts match"
        f" ({len(member_manifests())} workspace members inherit the lints, and"
        f" all {len(self_tests)} self-checking rules were watched refusing one)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
