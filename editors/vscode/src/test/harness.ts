
interface Case {
	readonly name: string;
	readonly body: () => void | Promise<void>;
}

const cases: Case[] = [];

export function test(name: string, body: () => void | Promise<void>): void {
	cases.push({ name, body });
}

export async function waitFor(
	condition: () => boolean | Promise<boolean>,
	message: string,
	timeoutMs = 60_000,
): Promise<void> {
	const deadline = Date.now() + timeoutMs;
	for (;;) {
		if (await condition()) {
			return;
		}
		if (Date.now() >= deadline) {
			throw new Error(`timed out after ${timeoutMs} ms: ${message}`);
		}
		await new Promise((resolve) => setTimeout(resolve, 100));
	}
}

export async function runRegistered(): Promise<void> {
	const failures: string[] = [];
	console.log(`1..${cases.length}`);
	for (const [index, entry] of cases.entries()) {
		try {
			await entry.body();
			console.log(`ok ${index + 1} - ${entry.name}`);
		} catch (error) {
			console.log(`not ok ${index + 1} - ${entry.name}`);
			const detail =
				error instanceof Error ? (error.stack ?? error.message) : String(error);
			console.log(detail.replace(/^/gmu, "  # "));
			failures.push(entry.name);
		}
	}
	if (failures.length > 0) {
		throw new Error(
			`${failures.length} of ${cases.length} failed: ${failures.join(", ")}`,
		);
	}
}
