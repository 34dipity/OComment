import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { accessSync, constants, statSync } from "node:fs";
import { delimiter, isAbsolute, join, resolve, sep } from "node:path";

export const DEFAULT_COMMAND = "ocomment";

export interface BinaryRequest {
	readonly configured: string;
	readonly workspaceRoot?: string | undefined;
	readonly env?: NodeJS.ProcessEnv | undefined;
	readonly platform?: NodeJS.Platform | undefined;
}

export interface BinaryReport {
	readonly command: string;
	readonly located?: string | undefined;
	readonly version?: string | undefined;
	readonly error?: string | undefined;
}

function environment(request: BinaryRequest): NodeJS.ProcessEnv {
	return request.env ?? process.env;
}

function platformOf(request: BinaryRequest): NodeJS.Platform {
	return request.platform ?? process.platform;
}

function home(request: BinaryRequest): string | undefined {
	const env = environment(request);
	return platformOf(request) === "win32"
		? (env.USERPROFILE ?? env.HOME)
		: env.HOME;
}

function looksLikePath(value: string): boolean {
	return value.includes("/") || value.includes(sep);
}

export function commandFor(request: BinaryRequest): string {
	const configured = request.configured.trim();
	if (configured.length === 0) {
		return DEFAULT_COMMAND;
	}
	let expanded = configured;
	if (expanded === "~" || expanded.startsWith("~/") || expanded.startsWith("~\\")) {
		const directory = home(request);
		if (directory !== undefined) {
			expanded = join(directory, expanded.slice(1));
		}
	}
	if (!looksLikePath(expanded) || isAbsolute(expanded)) {
		return expanded;
	}
	return request.workspaceRoot === undefined
		? expanded
		: resolve(request.workspaceRoot, expanded);
}

function isRunnable(candidate: string, windows: boolean): boolean {
	try {
		if (!statSync(candidate).isFile()) {
			return false;
		}
		accessSync(candidate, windows ? constants.R_OK : constants.X_OK);
		return true;
	} catch {
		return false;
	}
}

export function locate(
	command: string,
	request: BinaryRequest,
): string | undefined {
	const windows = platformOf(request) === "win32";
	const suffixes = windows
		? [
				...new Set(
					["", ...(environment(request).PATHEXT ?? ".COM;.EXE;.BAT;.CMD").split(";")]
						.filter((suffix, index) => index === 0 || suffix.length > 0)
						.flatMap((suffix) => [suffix, suffix.toLowerCase()]),
				),
			]
		: [""];
	const directories = looksLikePath(command)
		? [undefined]
		: (environment(request).PATH ?? "").split(delimiter).filter(
				(entry) => entry.length > 0,
			);
	for (const directory of directories) {
		for (const suffix of suffixes) {
			const candidate =
				directory === undefined
					? `${command}${suffix}`
					: join(directory, `${command}${suffix}`);
			if (isRunnable(candidate, windows)) {
				return candidate;
			}
		}
	}
	return undefined;
}

export async function probe(request: BinaryRequest): Promise<BinaryReport> {
	const command = commandFor(request);
	const located = locate(command, request);
	if (located === undefined) {
		return {
			command,
			error: looksLikePath(command)
				? `${command} is not an executable file`
				: `${command} was not found on PATH`,
		};
	}
	try {
		const { stdout } = await version(located, request.workspaceRoot);
		return { command, located, version: stdout.split("\n")[0]?.trim() ?? "" };
	} catch (error) {
		return {
			command,
			located,
			error: error instanceof Error ? error.message : String(error),
		};
	}
}

const run = promisify(execFile);

function version(
	located: string,
	cwd: string | undefined,
): Promise<{ stdout: string }> {
	return run(located, ["--version"], {
		cwd,
		encoding: "utf8",
		timeout: 10_000,
		windowsHide: true,
	});
}
