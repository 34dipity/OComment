import { resolve } from "node:path";

import { runTests } from "@vscode/test-electron";

async function main(): Promise<void> {
	const extensionDevelopmentPath = resolve(__dirname, "..", "..");
	const extensionTestsPath = resolve(__dirname, "suite", "index");
	const workspace = resolve(
		extensionDevelopmentPath,
		"test-fixtures",
		"workspace",
	);
	await runTests({
		extensionDevelopmentPath,
		extensionTestsPath,
		launchArgs: [
			workspace,
			"--disable-extensions",
			"--disable-workspace-trust",
			"--disable-gpu",
			"--no-sandbox",
		],
	});
}

main().catch((error: unknown) => {
	console.error(error);
	process.exitCode = 1;
});
