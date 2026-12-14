import { build, context } from "esbuild";

const production = process.argv.includes("--production");
const watch = process.argv.includes("--watch");

const options = {
	entryPoints: ["src/extension.ts"],
	outfile: "dist/extension.js",
	bundle: true,
	external: ["vscode"],
	format: "cjs",
	platform: "node",
	target: "node20",
	sourcemap: !production,
	minify: production,
	logLevel: "info",
};

if (watch) {
	const builder = await context(options);
	await builder.watch();
} else {
	await build(options);
}
