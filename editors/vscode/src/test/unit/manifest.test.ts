import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";

const extensionRoot = join(__dirname, "..", "..", "..");

interface Manifest {
	version: string;
	engines: { vscode: string };
	main: string;
	scripts: Record<string, string>;
	activationEvents: string[];
	contributes: {
		configuration: {
			properties: Record<string, { default?: unknown }>;
		};
		commands: { command: string; title: string }[];
	};
}

const manifest = JSON.parse(
	readFileSync(join(extensionRoot, "package.json"), "utf8"),
) as Manifest;

test("the bundled extension is packaged without a second dependency tree", () => {
	assert.equal(manifest.main, "./dist/extension.js");
	assert.match(manifest.scripts.package, /(?:^|\s)--no-dependencies(?:\s|$)/u);
});

test("the extension carries its own semantic version", () => {
	assert.match(manifest.version, /^\d+\.\d+\.\d+$/u);
});

test("the manifest and the extension link to the same repository", () => {
	const linked = ["package.json", join("src", "extension.ts")].map((file) => [
		...new Set(
			readFileSync(join(extensionRoot, file), "utf8").match(
				/"https:\/\/github\.com\/[\w-]+\/[\w-]+/gu,
			),
		),
	]);
	assert.equal(linked[0].length, 1);
	assert.deepEqual(linked[1], linked[0]);
});

test("every language the extension attaches to also activates it", () => {
	const activated = manifest.activationEvents
		.filter((event) => event.startsWith("onLanguage:"))
		.map((event) => event.slice("onLanguage:".length));
	const configured = manifest.contributes.configuration.properties[
		"ocomment.languages"
	].default as string[];
	assert.deepEqual([...activated].sort(), [...configured].sort());
	assert.equal(configured.length, 154);
	assert.ok(
		manifest.activationEvents.includes("workspaceContains:**/.ocomment.toml"),
	);
});

test("every contributed command is titled for the palette", () => {
	const titles = new Map(
		manifest.contributes.commands.map((entry) => [entry.command, entry.title]),
	);
	assert.deepEqual(
		[...titles.keys()].sort(),
		[
			"ocomment.fixActiveDocument",
			"ocomment.fixWorkspace",
			"ocomment.restartServer",
			"ocomment.showOutput",
		],
	);
	assert.equal(
		titles.get("ocomment.fixActiveDocument"),
		"OComment: Remove comments in file",
	);
	for (const title of titles.values()) {
		assert.match(title, /^OComment: /u);
	}
});
